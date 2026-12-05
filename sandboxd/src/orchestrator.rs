//! End-to-end sandbox lifecycle orchestrator binding ZFS CoW disks, Firecracker microVMs,
//! zero-VPN PQ transport endpoints, and strict fail-closed quota/auto-pause enforcement.

use crate::firecracker::{
    build_bot_vm_config, FirecrackerSnapshotLoadRequest, FirecrackerSnapshotRequest,
    MemBackendConfig, MicroVmDriver, MicroVmInstance, MicroVmLifecycleState,
    DEFAULT_KERNEL_IMAGE_PATH, DEFAULT_READONLY_ROOTFS_PATH, DEFAULT_RUN_ROOT,
};
use crate::quota::{CloudVmPowerState, QuotaDecision, QuotaError, QuotaState, SandboxRuntimeMode};
use crate::transport::{derive_iroh_node_id, SandboxEndpoint, DEFAULT_EIGNA_RELAY_URL};
use crate::zfs_cow::{
    validate_zfs_pool, validate_zfs_segment, validate_zfs_snapshot_name, CowDiskDriver,
    CowDiskVolume, DEFAULT_ZFS_BASE_SNAPSHOT, DEFAULT_ZFS_KEY_ROOT, DEFAULT_ZFS_POOL,
    DEFAULT_ZFS_VOLS_ROOT,
};
use eigna_protocol::EignaUri;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;

/// Host configuration for `eigna-sandboxd` running on Linux bare-metal or private pool hosts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SandboxHostConfig {
    pub pool_name: String,
    pub base_snapshot: String,
    pub vols_root: String,
    pub key_root: String,
    pub run_root: String,
    pub kernel_image_path: String,
    pub readonly_rootfs_path: String,
    pub relay_url: String,
    pub bind_addr: String,
    pub default_vcpu_count: u8,
    pub default_mem_size_mib: u32,
    pub jailer_uid: u32,
    pub jailer_gid: u32,
}

impl Default for SandboxHostConfig {
    fn default() -> Self {
        Self {
            pool_name: DEFAULT_ZFS_POOL.into(),
            base_snapshot: DEFAULT_ZFS_BASE_SNAPSHOT.into(),
            vols_root: DEFAULT_ZFS_VOLS_ROOT.into(),
            key_root: DEFAULT_ZFS_KEY_ROOT.into(),
            run_root: DEFAULT_RUN_ROOT.into(),
            kernel_image_path: DEFAULT_KERNEL_IMAGE_PATH.into(),
            readonly_rootfs_path: DEFAULT_READONLY_ROOTFS_PATH.into(),
            relay_url: DEFAULT_EIGNA_RELAY_URL.into(),
            bind_addr: "127.0.0.1:7443".into(),
            default_vcpu_count: 2,
            default_mem_size_mib: 1024,
            jailer_uid: 10_000,
            jailer_gid: 10_000,
        }
    }
}

impl SandboxHostConfig {
    /// Offline configuration validation executed by `eigna-sandboxd --config ... --check`.
    pub fn validate(&self) -> Result<(), String> {
        validate_zfs_pool(&self.pool_name)?;
        let (ds, snap) = self.base_snapshot.split_once('@').ok_or_else(|| {
            "baseSnapshot must be formatted as '<dataset>@<snapshot>'.".to_string()
        })?;
        validate_zfs_segment(ds, "base_dataset")?;
        validate_zfs_snapshot_name(snap)?;

        for (name, path) in [
            ("volsRoot", &self.vols_root),
            ("keyRoot", &self.key_root),
            ("runRoot", &self.run_root),
            ("kernelImagePath", &self.kernel_image_path),
            ("readonlyRootfsPath", &self.readonly_rootfs_path),
        ] {
            if !path.starts_with('/') || path.contains("..") || path.trim() != path {
                return Err(format!(
                    "{name} must be a clean absolute path without traversal."
                ));
            }
        }
        crate::transport::validate_relay_url(&self.relay_url)?;
        self.bind_addr
            .parse::<SocketAddr>()
            .map_err(|_| format!("Invalid bindAddr '{}'.", self.bind_addr))?;
        if self.default_vcpu_count == 0 || self.default_mem_size_mib < 128 {
            return Err("defaultVcpuCount must be >= 1 and defaultMemSizeMib >= 128.".into());
        }
        Ok(())
    }
}

/// Request to provision a local or isolated cloud bot sandbox.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProvisionBotRequest {
    pub org_id: String,
    pub bot_id: String,
    pub mode: SandboxRuntimeMode,
    pub pq_key_fingerprint: String,
    #[serde(default)]
    pub always_on: bool,
    #[serde(default)]
    pub local_workspace_root: Option<String>,
}

/// Provisioned bot state tracked by [`SandboxOrchestrator`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotSandboxRecord {
    pub org_id: String,
    pub bot_id: String,
    pub mode: SandboxRuntimeMode,
    pub power_state: CloudVmPowerState,
    pub always_on: bool,
    pub endpoint: SandboxEndpoint,
    pub volume: Option<CowDiskVolume>,
    pub vm: Option<MicroVmInstance>,
    pub guest_cid: Option<u32>,
    pub has_snapshot: bool,
    pub last_active_epoch_secs: u64,
}

/// Record emitted when [`SandboxOrchestrator::sweep_idle`] auto-pauses an idle or over-budget VM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IdlePauseEvent {
    pub bot_id: String,
    pub vm_id: String,
    pub zfs_snapshot: String,
    pub reason: String,
    pub paused_at_epoch_secs: u64,
}

/// Output from dispatching one ACP JSON-RPC 2.0 turn inside a bot's isolated runtime.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SandboxTurnOutput {
    pub bot_id: String,
    pub mode: SandboxRuntimeMode,
    pub endpoint: SandboxEndpoint,
    pub acp_response: Value,
}

/// Unified fail-closed error type for sandbox lifecycle operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxError {
    Quota(QuotaError),
    NotFound(String),
    AlreadyExists(String),
    InvalidInput(String),
    Disk(String),
    Vm(String),
    Transport(String),
}

impl fmt::Display for SandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Quota(err) => write!(f, "{err}"),
            Self::NotFound(msg)
            | Self::AlreadyExists(msg)
            | Self::InvalidInput(msg)
            | Self::Disk(msg)
            | Self::Vm(msg)
            | Self::Transport(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for SandboxError {}

/// Shared sandbox provider trait imported directly by `desktop-gpui` and `eigna-sandboxd`.
pub trait SandboxProvider {
    fn provision_bot(
        &mut self,
        req: ProvisionBotRequest,
        now_secs: u64,
    ) -> Result<BotSandboxRecord, SandboxError>;

    fn wake_bot(&mut self, bot_id: &str, now_secs: u64) -> Result<BotSandboxRecord, SandboxError>;

    fn pause_bot(
        &mut self,
        bot_id: &str,
        reason: &str,
        now_secs: u64,
    ) -> Result<BotSandboxRecord, SandboxError>;

    fn exec_acp_turn(
        &mut self,
        bot_id: &str,
        acp_frame: &Value,
        now_secs: u64,
    ) -> Result<SandboxTurnOutput, SandboxError>;

    fn sweep_idle(&mut self, now_secs: u64) -> Result<Vec<IdlePauseEvent>, SandboxError>;

    fn destroy_bot(&mut self, bot_id: &str) -> Result<(), SandboxError>;

    fn quota_snapshot(&self) -> QuotaState;
}

/// Orchestrates isolated ZFS CoW volumes, Firecracker microVMs, PQ endpoints, and quotas.
pub struct SandboxOrchestrator<D: CowDiskDriver, V: MicroVmDriver> {
    pub host_config: SandboxHostConfig,
    pub disk_driver: D,
    pub vm_driver: V,
    quota: QuotaState,
    bots: BTreeMap<String, BotSandboxRecord>,
    next_cid: u32,
}

impl<D: CowDiskDriver, V: MicroVmDriver> SandboxOrchestrator<D, V> {
    pub fn new(
        host_config: SandboxHostConfig,
        disk_driver: D,
        vm_driver: V,
        quota: QuotaState,
    ) -> Result<Self, SandboxError> {
        host_config.validate().map_err(SandboxError::InvalidInput)?;
        Ok(Self {
            host_config,
            disk_driver,
            vm_driver,
            quota,
            bots: BTreeMap::new(),
            next_cid: 10,
        })
    }

    pub fn bot_record(&self, bot_id: &str) -> Option<&BotSandboxRecord> {
        self.bots.get(bot_id)
    }

    pub fn all_bots(&self) -> Vec<BotSandboxRecord> {
        self.bots.values().cloned().collect()
    }

    pub fn set_quota_state(&mut self, quota: QuotaState) {
        self.quota = quota;
    }

    pub fn set_credit_balance_cents(&mut self, balance_cents: i64) {
        self.quota.credit_balance_cents = balance_cents;
    }

    pub fn record_vm_minutes(&mut self, minutes: u32) {
        self.quota.vm_minutes_used_this_month = self
            .quota
            .vm_minutes_used_this_month
            .saturating_add(minutes);
    }

    fn allocate_cid(&mut self) -> Result<u32, SandboxError> {
        let cid = self.next_cid;
        self.next_cid = self
            .next_cid
            .checked_add(1)
            .ok_or_else(|| SandboxError::Vm("Exhausted guest CID range.".into()))?;
        Ok(cid)
    }
}

impl<D: CowDiskDriver, V: MicroVmDriver> SandboxProvider for SandboxOrchestrator<D, V> {
    fn provision_bot(
        &mut self,
        req: ProvisionBotRequest,
        now_secs: u64,
    ) -> Result<BotSandboxRecord, SandboxError> {
        let clean_org =
            validate_zfs_segment(&req.org_id, "org_id").map_err(SandboxError::InvalidInput)?;
        let clean_bot =
            validate_zfs_segment(&req.bot_id, "bot_id").map_err(SandboxError::InvalidInput)?;
        if self.bots.contains_key(&clean_bot) {
            return Err(SandboxError::AlreadyExists(format!(
                "Bot '{clean_bot}' is already provisioned."
            )));
        }

        if let QuotaDecision::Deny(err) = self.quota.admit_create_bot(req.mode, req.always_on, 0) {
            return Err(SandboxError::Quota(err));
        }

        if req.mode == SandboxRuntimeMode::LocalFree {
            let workspace_root = req
                .local_workspace_root
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("./workspaces/{clean_bot}"));
            let endpoint = SandboxEndpoint::LocalNative { workspace_root };
            endpoint.validate().map_err(SandboxError::Transport)?;
            let record = BotSandboxRecord {
                org_id: clean_org,
                bot_id: clean_bot.clone(),
                mode: SandboxRuntimeMode::LocalFree,
                power_state: CloudVmPowerState::LocalOnly,
                always_on: false,
                endpoint,
                volume: None,
                vm: None,
                guest_cid: None,
                has_snapshot: false,
                last_active_epoch_secs: now_secs,
            };
            self.bots.insert(clean_bot, record.clone());
            return Ok(record);
        }

        let volume = self
            .disk_driver
            .clone_bot_disk(&clean_org, &clean_bot, &req.pq_key_fingerprint)
            .map_err(SandboxError::Disk)?;
        let cid = self.allocate_cid()?;
        let pq_uri = EignaUri::Bot {
            coworker_id: clean_bot.clone(),
        };
        pq_uri
            .validate()
            .map_err(|e| SandboxError::Transport(format!("Invalid bot URI: {e}")))?;

        let node_id = derive_iroh_node_id(&clean_org, &clean_bot, &req.pq_key_fingerprint);
        let endpoint = SandboxEndpoint::CloudIrohP2p {
            node_id,
            relay_url: self.host_config.relay_url.clone(),
            pq_uri: pq_uri.canonical(),
        };
        endpoint.validate().map_err(SandboxError::Transport)?;

        self.quota.saved_cloud_bots = self.quota.saved_cloud_bots.saturating_add(1);
        if req.always_on {
            self.quota.always_on_vms = self.quota.always_on_vms.saturating_add(1);
        }

        let record = BotSandboxRecord {
            org_id: clean_org,
            bot_id: clean_bot.clone(),
            mode: SandboxRuntimeMode::EignaCloud,
            power_state: CloudVmPowerState::Sleeping,
            always_on: req.always_on,
            endpoint,
            volume: Some(volume),
            vm: None,
            guest_cid: Some(cid),
            has_snapshot: false,
            last_active_epoch_secs: now_secs,
        };
        self.bots.insert(clean_bot, record.clone());
        Ok(record)
    }

    fn wake_bot(&mut self, bot_id: &str, now_secs: u64) -> Result<BotSandboxRecord, SandboxError> {
        let existing = self
            .bots
            .get(bot_id)
            .cloned()
            .ok_or_else(|| SandboxError::NotFound(format!("Bot '{bot_id}' not found.")))?;

        if existing.mode == SandboxRuntimeMode::LocalFree {
            let rec = self.bots.get_mut(bot_id).expect("checked");
            rec.last_active_epoch_secs = now_secs;
            return Ok(rec.clone());
        }

        if existing.power_state == CloudVmPowerState::Awake {
            if let QuotaDecision::PauseRequired { .. } =
                self.quota.evaluate_keep_alive(0, existing.always_on)
            {
                let _ = self.pause_bot(bot_id, "Hard budget cutoff reached.", now_secs);
                return Err(SandboxError::Quota(
                    match self.quota.admit_wake_bot(existing.mode, existing.always_on) {
                        QuotaDecision::Deny(err) => err,
                        _ => QuotaError::CreditsExhausted {
                            balance_cents: self.quota.credit_balance_cents,
                        },
                    },
                ));
            }
            let rec = self.bots.get_mut(bot_id).expect("checked");
            rec.last_active_epoch_secs = now_secs;
            return Ok(rec.clone());
        }

        if let QuotaDecision::Deny(err) = self
            .quota
            .admit_wake_bot(SandboxRuntimeMode::EignaCloud, existing.always_on)
        {
            return Err(SandboxError::Quota(err));
        }

        let volume = existing
            .volume
            .as_ref()
            .ok_or_else(|| SandboxError::Disk(format!("Cloud bot '{bot_id}' missing CoW disk.")))?;
        let cid = existing
            .guest_cid
            .ok_or_else(|| SandboxError::Vm(format!("Cloud bot '{bot_id}' missing guest CID.")))?;

        let vm_instance = if existing.has_snapshot {
            let prev_vm = existing.vm.as_ref().ok_or_else(|| {
                SandboxError::Vm(format!("Cloud bot '{bot_id}' snapshot metadata missing."))
            })?;
            let load_req = FirecrackerSnapshotLoadRequest {
                snapshot_path: prev_vm.snapshot_path.clone(),
                mem_backend: MemBackendConfig {
                    backend_path: prev_vm.mem_file_path.clone(),
                    backend_type: "File".into(),
                },
                enable_diff_snapshots: true,
                resume_vm: true,
            };
            self.vm_driver
                .resume_from_snapshot(&prev_vm.vm_id, &load_req)
                .map_err(SandboxError::Vm)?
        } else {
            let vm_cfg = build_bot_vm_config(
                volume,
                cid,
                &self.host_config.kernel_image_path,
                &self.host_config.readonly_rootfs_path,
                &self.host_config.run_root,
                self.host_config.default_vcpu_count,
                self.host_config.default_mem_size_mib,
                self.host_config.jailer_uid,
                self.host_config.jailer_gid,
            )
            .map_err(SandboxError::Vm)?;
            self.vm_driver.boot_vm(&vm_cfg).map_err(SandboxError::Vm)?
        };

        self.quota.active_cloud_vms = self.quota.active_cloud_vms.saturating_add(1);
        let rec = self.bots.get_mut(bot_id).expect("checked");
        rec.vm = Some(vm_instance);
        rec.power_state = CloudVmPowerState::Awake;
        rec.last_active_epoch_secs = now_secs;
        Ok(rec.clone())
    }

    fn pause_bot(
        &mut self,
        bot_id: &str,
        _reason: &str,
        now_secs: u64,
    ) -> Result<BotSandboxRecord, SandboxError> {
        let existing = self
            .bots
            .get(bot_id)
            .cloned()
            .ok_or_else(|| SandboxError::NotFound(format!("Bot '{bot_id}' not found.")))?;
        if existing.mode == SandboxRuntimeMode::LocalFree
            || existing.power_state != CloudVmPowerState::Awake
        {
            return Ok(existing);
        }

        let vm = existing.vm.as_ref().ok_or_else(|| {
            SandboxError::Vm(format!("Awake bot '{bot_id}' missing microVM instance."))
        })?;
        let volume = existing.volume.as_ref().ok_or_else(|| {
            SandboxError::Disk(format!("Awake bot '{bot_id}' missing ZFS volume."))
        })?;

        let snap_req = FirecrackerSnapshotRequest {
            snapshot_type: "Full".into(),
            snapshot_path: vm.snapshot_path.clone(),
            mem_file_path: vm.mem_file_path.clone(),
        };
        self.vm_driver
            .pause_and_snapshot(&vm.vm_id, &snap_req)
            .map_err(SandboxError::Vm)?;

        let snap_label = format!("auto-pause-{now_secs}");
        let full_snap = self
            .disk_driver
            .snapshot_bot_disk(&volume.dataset, &snap_label)
            .map_err(SandboxError::Disk)?;

        self.quota.active_cloud_vms = self.quota.active_cloud_vms.saturating_sub(1);
        let rec = self.bots.get_mut(bot_id).expect("checked");
        rec.power_state = CloudVmPowerState::Sleeping;
        rec.has_snapshot = true;
        if let Some(ref mut vm_inst) = rec.vm {
            vm_inst.state = MicroVmLifecycleState::Paused;
        }
        if let Some(ref mut vol) = rec.volume {
            vol.snapshots.push(full_snap);
        }
        Ok(rec.clone())
    }

    fn exec_acp_turn(
        &mut self,
        bot_id: &str,
        acp_frame: &Value,
        now_secs: u64,
    ) -> Result<SandboxTurnOutput, SandboxError> {
        let awake = self.wake_bot(bot_id, now_secs)?;
        if awake.mode == SandboxRuntimeMode::LocalFree {
            let id = acp_frame.get("id").cloned().unwrap_or(serde_json::json!(1));
            return Ok(SandboxTurnOutput {
                bot_id: awake.bot_id,
                mode: awake.mode,
                endpoint: awake.endpoint,
                acp_response: serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "stopReason": "end_turn",
                        "runtime": "local_free",
                    }
                }),
            });
        }

        let vm = awake.vm.as_ref().ok_or_else(|| {
            SandboxError::Vm(format!("Cloud bot '{bot_id}' has no running microVM."))
        })?;
        let raw_in = serde_json::to_string(acp_frame)
            .map_err(|e| SandboxError::InvalidInput(format!("Invalid ACP JSON: {e}")))?;
        let raw_out = self
            .vm_driver
            .exec_pty_acp(&vm.vm_id, &raw_in)
            .map_err(SandboxError::Vm)?;
        let acp_response: Value = serde_json::from_str(&raw_out)
            .map_err(|e| SandboxError::Vm(format!("Malformed ACP reply from microVM: {e}")))?;

        if let Some(rec) = self.bots.get_mut(bot_id) {
            rec.last_active_epoch_secs = now_secs;
        }

        Ok(SandboxTurnOutput {
            bot_id: awake.bot_id,
            mode: awake.mode,
            endpoint: awake.endpoint,
            acp_response,
        })
    }

    fn sweep_idle(&mut self, now_secs: u64) -> Result<Vec<IdlePauseEvent>, SandboxError> {
        let candidates: Vec<(String, u64, bool)> = self
            .bots
            .values()
            .filter(|b| {
                b.mode == SandboxRuntimeMode::EignaCloud
                    && b.power_state == CloudVmPowerState::Awake
            })
            .map(|b| (b.bot_id.clone(), b.last_active_epoch_secs, b.always_on))
            .collect();

        let mut paused = Vec::new();
        for (bot_id, last_active, always_on) in candidates {
            let idle_secs = now_secs.saturating_sub(last_active);
            if let QuotaDecision::PauseRequired { reason } =
                self.quota.evaluate_keep_alive(idle_secs, always_on)
            {
                let updated = self.pause_bot(&bot_id, &reason, now_secs)?;
                let vm_id = updated
                    .vm
                    .as_ref()
                    .map(|v| v.vm_id.clone())
                    .unwrap_or_default();
                let zfs_snapshot = updated
                    .volume
                    .as_ref()
                    .and_then(|v| v.snapshots.last().cloned())
                    .unwrap_or_default();
                paused.push(IdlePauseEvent {
                    bot_id,
                    vm_id,
                    zfs_snapshot,
                    reason,
                    paused_at_epoch_secs: now_secs,
                });
            }
        }
        Ok(paused)
    }

    fn destroy_bot(&mut self, bot_id: &str) -> Result<(), SandboxError> {
        let existing = self
            .bots
            .remove(bot_id)
            .ok_or_else(|| SandboxError::NotFound(format!("Bot '{bot_id}' not found.")))?;
        if existing.mode == SandboxRuntimeMode::LocalFree {
            return Ok(());
        }
        if let Some(vm) = existing.vm {
            self.vm_driver
                .stop_and_destroy(&vm.vm_id)
                .map_err(SandboxError::Vm)?;
        }
        if existing.power_state == CloudVmPowerState::Awake {
            self.quota.active_cloud_vms = self.quota.active_cloud_vms.saturating_sub(1);
        }
        if let Some(vol) = existing.volume {
            self.disk_driver
                .destroy_bot_disk(&vol.dataset)
                .map_err(SandboxError::Disk)?;
        }
        self.quota.saved_cloud_bots = self.quota.saved_cloud_bots.saturating_sub(1);
        if existing.always_on {
            self.quota.always_on_vms = self.quota.always_on_vms.saturating_sub(1);
        }
        Ok(())
    }

    fn quota_snapshot(&self) -> QuotaState {
        self.quota.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firecracker::MockMicroVmDriver;
    use crate::quota::CloudPlanTier;
    use crate::zfs_cow::MockCowDiskDriver;
    use serde_json::json;

    fn test_orchestrator(
        plan: CloudPlanTier,
    ) -> SandboxOrchestrator<MockCowDiskDriver, MockMicroVmDriver> {
        SandboxOrchestrator::new(
            SandboxHostConfig::default(),
            MockCowDiskDriver::default(),
            MockMicroVmDriver::default(),
            QuotaState::for_plan(plan),
        )
        .unwrap()
    }

    fn cloud_req(bot_id: &str) -> ProvisionBotRequest {
        ProvisionBotRequest {
            org_id: "acme".into(),
            bot_id: bot_id.into(),
            mode: SandboxRuntimeMode::EignaCloud,
            pq_key_fingerprint: format!("pqfp_{bot_id}"),
            always_on: false,
            local_workspace_root: None,
        }
    }

    #[test]
    fn free_user_blocked_from_cloud_while_unlimited_local_bots_succeed() {
        let mut orch = test_orchestrator(CloudPlanTier::FreeLocal);

        for idx in 1..=20 {
            let rec = orch
                .provision_bot(
                    ProvisionBotRequest {
                        org_id: "acme".into(),
                        bot_id: format!("local-bot-{idx}"),
                        mode: SandboxRuntimeMode::LocalFree,
                        pq_key_fingerprint: "pqfp_local".into(),
                        always_on: false,
                        local_workspace_root: Some(format!("/Users/dev/ws-{idx}")),
                    },
                    1_000,
                )
                .unwrap();
            assert_eq!(rec.mode, SandboxRuntimeMode::LocalFree);
            assert_eq!(rec.power_state, CloudVmPowerState::LocalOnly);
        }
        assert_eq!(orch.quota_snapshot().saved_cloud_bots, 0);

        let err = orch
            .provision_bot(cloud_req("cloud-bot-1"), 1_000)
            .unwrap_err();
        assert!(matches!(
            err,
            SandboxError::Quota(QuotaError::CloudRequiresSubscription { .. })
        ));
    }

    #[test]
    fn pro_user_hits_15_saved_cap_2_active_cap_and_idle_sweep_releases_slot_for_3rd_bot() {
        let mut orch = test_orchestrator(CloudPlanTier::ProCloud);

        for idx in 1..=15 {
            orch.provision_bot(cloud_req(&format!("bot-{idx}")), 1_000)
                .unwrap();
        }
        assert_eq!(orch.quota_snapshot().saved_cloud_bots, 15);

        // 16th cloud bot rejected fail-closed.
        let err16 = orch.provision_bot(cloud_req("bot-16"), 1_000).unwrap_err();
        assert!(matches!(
            err16,
            SandboxError::Quota(QuotaError::SavedBotLimitReached {
                used: 15,
                limit: 15,
                ..
            })
        ));

        // Wake 2 simultaneous bots: succeeds.
        orch.wake_bot("bot-1", 1_000).unwrap();
        orch.wake_bot("bot-2", 1_100).unwrap();
        assert_eq!(orch.quota_snapshot().active_cloud_vms, 2);
        assert_eq!(orch.vm_driver.boot_count, 2);

        // 3rd simultaneous wake rejected until one pauses.
        let err3 = orch.wake_bot("bot-3", 1_150).unwrap_err();
        assert!(matches!(
            err3,
            SandboxError::Quota(QuotaError::ActiveConcurrencyLimitReached {
                active: 2,
                limit: 2,
                ..
            })
        ));

        // At t = 1_300: bot-1 has been idle 300s (5 min), bot-2 idle 200s (< 5 min).
        let paused = orch.sweep_idle(1_300).unwrap();
        assert_eq!(paused.len(), 1);
        assert_eq!(paused[0].bot_id, "bot-1");
        assert!(paused[0].zfs_snapshot.ends_with("@auto-pause-1300"));
        assert_eq!(orch.quota_snapshot().active_cloud_vms, 1);
        assert_eq!(orch.vm_driver.snapshot_count, 1);

        // Now bot-3 wakes immediately using the released RAM slot!
        let woke3 = orch.wake_bot("bot-3", 1_305).unwrap();
        assert_eq!(woke3.power_state, CloudVmPowerState::Awake);
        assert_eq!(orch.quota_snapshot().active_cloud_vms, 2);

        // Pause bot-2 and wake bot-1: bot-1 resumes from Firecracker snapshot instead of cold boot!
        orch.pause_bot("bot-2", "manual", 1_310).unwrap();
        let resumed1 = orch.wake_bot("bot-1", 1_320).unwrap();
        assert_eq!(resumed1.power_state, CloudVmPowerState::Awake);
        assert_eq!(orch.vm_driver.resume_count, 1);
    }

    #[test]
    fn zero_credits_and_exhausted_hours_trigger_immediate_fail_closed_pause_and_reject() {
        let mut orch = test_orchestrator(CloudPlanTier::ProCloud);
        orch.provision_bot(cloud_req("bot-a"), 1_000).unwrap();
        orch.wake_bot("bot-a", 1_000).unwrap();
        assert_eq!(orch.quota_snapshot().active_cloud_vms, 1);

        // Balance drops to $0 -> immediate sweep_idle pauses even at 1 second idle!
        orch.set_credit_balance_cents(0);
        let paused = orch.sweep_idle(1_001).unwrap();
        assert_eq!(paused.len(), 1);
        assert_eq!(paused[0].bot_id, "bot-a");
        assert_eq!(orch.quota_snapshot().active_cloud_vms, 0);

        // Attempting to wake or exec at $0 credits fails closed.
        let wake_err = orch.wake_bot("bot-a", 1_002).unwrap_err();
        assert!(matches!(
            wake_err,
            SandboxError::Quota(QuotaError::CreditsExhausted { balance_cents: 0 })
        ));

        // Restore credits, exhaust monthly 120 h compute -> fails closed.
        orch.set_credit_balance_cents(500);
        orch.record_vm_minutes(120 * 60);
        let turn_err = orch
            .exec_acp_turn(
                "bot-a",
                &json!({"jsonrpc": "2.0", "id": 1, "method": "session/prompt"}),
                1_005,
            )
            .unwrap_err();
        assert!(matches!(
            turn_err,
            SandboxError::Quota(QuotaError::VmHoursExhausted { .. })
        ));
    }

    #[test]
    fn proves_cross_bot_isolation_across_disks_sockets_cids_ptys_and_endpoints() {
        let mut orch = test_orchestrator(CloudPlanTier::ProCloud);
        let rec_a = orch.provision_bot(cloud_req("bot-alpha"), 1_000).unwrap();
        let rec_b = orch.provision_bot(cloud_req("bot-bravo"), 1_000).unwrap();

        let out_a = orch
            .exec_acp_turn(
                "bot-alpha",
                &json!({"jsonrpc": "2.0", "id": 1, "method": "session/prompt"}),
                1_010,
            )
            .unwrap();
        let out_b = orch
            .exec_acp_turn(
                "bot-bravo",
                &json!({"jsonrpc": "2.0", "id": 2, "method": "session/prompt"}),
                1_010,
            )
            .unwrap();

        let woke_a = orch.bot_record("bot-alpha").unwrap();
        let woke_b = orch.bot_record("bot-bravo").unwrap();
        let vol_a = woke_a.volume.as_ref().unwrap();
        let vol_b = woke_b.volume.as_ref().unwrap();
        let vm_a = woke_a.vm.as_ref().unwrap();
        let vm_b = woke_b.vm.as_ref().unwrap();

        assert_ne!(vol_a.dataset, vol_b.dataset);
        assert_ne!(vol_a.mount_path, vol_b.mount_path);
        assert_ne!(vol_a.block_device_path, vol_b.block_device_path);
        assert_ne!(vm_a.guest_cid, vm_b.guest_cid);
        assert_ne!(vm_a.api_socket_path, vm_b.api_socket_path);
        assert_ne!(vm_a.vsock_uds_path, vm_b.vsock_uds_path);
        assert_ne!(vm_a.pty_path, vm_b.pty_path);
        assert_ne!(rec_a.endpoint, rec_b.endpoint);

        assert_eq!(out_a.acp_response["result"]["ptyPath"], vm_a.pty_path);
        assert_eq!(out_b.acp_response["result"]["ptyPath"], vm_b.pty_path);

        // Dataset / path injection rejected fail-closed.
        let bad = orch
            .provision_bot(cloud_req("../escape;rm -rf /"), 1_020)
            .unwrap_err();
        assert!(matches!(bad, SandboxError::InvalidInput(_)));

        // Destroy cleans up both VM and ZFS dataset and frees saved quota.
        orch.destroy_bot("bot-alpha").unwrap();
        assert_eq!(orch.quota_snapshot().saved_cloud_bots, 1);
        assert_eq!(orch.quota_snapshot().active_cloud_vms, 1);
        assert!(orch
            .disk_driver
            .inspect_bot_disk("acme", "bot-alpha")
            .unwrap()
            .is_none());
    }
}
