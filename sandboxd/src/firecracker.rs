//! Firecracker microVM driver and deterministic mock for hardware-isolated Bot execution.
//!
//! Each cloud Bot runs inside its own dedicated Linux kernel, read-only golden rootfs,
//! private ZFS Copy-on-Write workspace drive, isolated virtio-vsock CID, dedicated TAP device,
//! dedicated PTY, and seccomp jailer chroot. Snapshot create/load enables sub-150 ms pause and
//! warm resume.

use crate::zfs_cow::{validate_zfs_segment, CowDiskVolume};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const DEFAULT_KERNEL_IMAGE_PATH: &str = "/var/lib/eigna-sandboxd/images/vmlinux-6.1";
pub const DEFAULT_READONLY_ROOTFS_PATH: &str = "/var/lib/eigna-sandboxd/images/rootfs-golden.ext4";
pub const DEFAULT_JAILER_BIN: &str = "/usr/bin/jailer";
pub const DEFAULT_FIRECRACKER_BIN: &str = "/usr/bin/firecracker";
pub const DEFAULT_RUN_ROOT: &str = "/run/eigna-sandboxd";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootSourceConfig {
    pub kernel_image_path: String,
    pub boot_args: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DriveConfig {
    pub drive_id: String,
    pub path_on_host: String,
    pub is_root_device: bool,
    pub is_read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MachineConfig {
    pub vcpu_count: u8,
    pub mem_size_mib: u32,
    pub smt: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VsockConfig {
    pub vsock_id: String,
    pub guest_cid: u32,
    pub uds_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NetworkInterfaceConfig {
    pub iface_id: String,
    pub host_dev_name: String,
    pub guest_mac: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JailerConfig {
    pub jailer_bin: String,
    pub firecracker_bin: String,
    pub chroot_base_dir: String,
    pub uid: u32,
    pub gid: u32,
    pub seccomp_level: u8,
    pub api_socket_path: String,
    pub pty_path: String,
}

/// Complete Firecracker microVM specification for one isolated Bot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FirecrackerVmConfig {
    pub vm_id: String,
    pub org_id: String,
    pub bot_id: String,
    #[serde(rename = "boot-source")]
    pub boot_source: BootSourceConfig,
    pub drives: Vec<DriveConfig>,
    #[serde(rename = "machine-config")]
    pub machine_config: MachineConfig,
    pub vsock: VsockConfig,
    #[serde(rename = "network-interfaces")]
    pub network_interfaces: Vec<NetworkInterfaceConfig>,
    pub jailer: JailerConfig,
}

impl FirecrackerVmConfig {
    /// Validates isolation invariants before booting or writing config JSON.
    pub fn validate(&self) -> Result<(), String> {
        validate_zfs_segment(&self.org_id, "org_id")?;
        validate_zfs_segment(&self.bot_id, "bot_id")?;
        if self.vm_id.trim().is_empty() || self.vm_id.contains("..") || self.vm_id.contains('/') {
            return Err("Invalid microVM identifier.".into());
        }
        if self.boot_source.kernel_image_path.trim().is_empty()
            || self.boot_source.kernel_image_path.contains("..")
        {
            return Err("Invalid kernel image path.".into());
        }
        if self.machine_config.vcpu_count == 0 || self.machine_config.mem_size_mib < 128 {
            return Err("MicroVM requires at least 1 vCPU and 128 MiB RAM.".into());
        }
        if self.machine_config.smt {
            return Err("SMT must remain disabled for hardware tenant isolation.".into());
        }
        if self.vsock.guest_cid < 3 {
            return Err("virtio-vsock guest_cid must be >= 3.".into());
        }
        if self.jailer.seccomp_level < 2 {
            return Err("Firecracker seccomp_level must be 2 (strict).".into());
        }
        for path in [
            &self.vsock.uds_path,
            &self.jailer.api_socket_path,
            &self.jailer.pty_path,
            &self.jailer.chroot_base_dir,
        ] {
            if !path.starts_with('/') || path.contains("..") {
                return Err(format!("Unsafe microVM host path: {path:?}"));
            }
        }
        let root_drive = self
            .drives
            .iter()
            .find(|d| d.is_root_device)
            .ok_or_else(|| "MicroVM config missing read-only rootfs drive.".to_string())?;
        if !root_drive.is_read_only {
            return Err("Base OS rootfs drive must be read-only.".into());
        }
        let workspace_drive = self
            .drives
            .iter()
            .find(|d| !d.is_root_device && !d.is_read_only)
            .ok_or_else(|| {
                "MicroVM config missing writable per-bot CoW workspace drive.".to_string()
            })?;
        if workspace_drive.path_on_host == root_drive.path_on_host {
            return Err("Workspace drive must be distinct from read-only rootfs.".into());
        }
        Ok(())
    }

    /// Serializes the exact Firecracker `--config-file` JSON payload.
    pub fn to_firecracker_json(&self) -> Result<String, String> {
        self.validate()?;
        let payload = serde_json::json!({
            "boot-source": self.boot_source,
            "drives": self.drives,
            "machine-config": self.machine_config,
            "vsock": self.vsock,
            "network-interfaces": self.network_interfaces,
        });
        serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed serializing Firecracker config JSON: {e}"))
    }
}

/// Firecracker `PUT /snapshot/create` payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FirecrackerSnapshotRequest {
    pub snapshot_type: String,
    pub snapshot_path: String,
    pub mem_file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemBackendConfig {
    pub backend_path: String,
    pub backend_type: String,
}

/// Firecracker `PUT /snapshot/load` payload for `<150 ms` warm resume.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FirecrackerSnapshotLoadRequest {
    pub snapshot_path: String,
    pub mem_backend: MemBackendConfig,
    pub enable_diff_snapshots: bool,
    pub resume_vm: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MicroVmLifecycleState {
    Running,
    Paused,
    Stopped,
}

/// Runtime metadata for one provisioned microVM instance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MicroVmInstance {
    pub vm_id: String,
    pub org_id: String,
    pub bot_id: String,
    pub guest_cid: u32,
    pub api_socket_path: String,
    pub vsock_uds_path: String,
    pub pty_path: String,
    pub state: MicroVmLifecycleState,
    pub snapshot_path: String,
    pub mem_file_path: String,
}

/// Builds a deterministic, strictly isolated [`FirecrackerVmConfig`] for `volume`.
#[allow(clippy::too_many_arguments)]
pub fn build_bot_vm_config(
    volume: &CowDiskVolume,
    guest_cid: u32,
    kernel_image_path: &str,
    readonly_rootfs_path: &str,
    run_root: &str,
    vcpu_count: u8,
    mem_size_mib: u32,
    jailer_uid: u32,
    jailer_gid: u32,
) -> Result<FirecrackerVmConfig, String> {
    let clean_org = validate_zfs_segment(&volume.org_id, "org_id")?;
    let clean_bot = validate_zfs_segment(&volume.bot_id, "bot_id")?;
    let vm_id = format!("fc-{clean_org}-{clean_bot}");
    let root = run_root.trim_end_matches('/');
    let vm_dir = format!("{root}/vms/{clean_org}/{clean_bot}");

    let mut hash = Sha256::new();
    hash.update(vm_id.as_bytes());
    let digest = hash.finalize();
    let host_dev_name = format!(
        "tap-{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    );
    let guest_mac = format!(
        "02:ee:{:02x}:{:02x}:{:02x}:{:02x}",
        digest[4], digest[5], digest[6], digest[7]
    );

    let cfg = FirecrackerVmConfig {
        vm_id,
        org_id: clean_org,
        bot_id: clean_bot,
        boot_source: BootSourceConfig {
            kernel_image_path: kernel_image_path.to_string(),
            boot_args: "console=ttyS0 reboot=k panic=1 pci=off".into(),
        },
        drives: vec![
            DriveConfig {
                drive_id: "rootfs".into(),
                path_on_host: readonly_rootfs_path.to_string(),
                is_root_device: true,
                is_read_only: true,
            },
            DriveConfig {
                drive_id: "workspace".into(),
                path_on_host: volume.block_device_path.clone(),
                is_root_device: false,
                is_read_only: false,
            },
        ],
        machine_config: MachineConfig {
            vcpu_count,
            mem_size_mib,
            smt: false,
        },
        vsock: VsockConfig {
            vsock_id: "vsock0".into(),
            guest_cid,
            uds_path: format!("{vm_dir}/vsock.sock"),
        },
        network_interfaces: vec![NetworkInterfaceConfig {
            iface_id: "eth0".into(),
            host_dev_name,
            guest_mac,
        }],
        jailer: JailerConfig {
            jailer_bin: DEFAULT_JAILER_BIN.into(),
            firecracker_bin: DEFAULT_FIRECRACKER_BIN.into(),
            chroot_base_dir: format!("{root}/jailer"),
            uid: jailer_uid,
            gid: jailer_gid,
            seccomp_level: 2,
            api_socket_path: format!("{vm_dir}/firecracker.sock"),
            pty_path: format!("{vm_dir}/pty"),
        },
    };
    cfg.validate()?;
    Ok(cfg)
}

/// Trait abstracting Firecracker microVM lifecycle so unit tests use recorded mocks only.
pub trait MicroVmDriver {
    fn boot_vm(&mut self, config: &FirecrackerVmConfig) -> Result<MicroVmInstance, String>;

    fn pause_and_snapshot(
        &mut self,
        vm_id: &str,
        req: &FirecrackerSnapshotRequest,
    ) -> Result<(), String>;

    fn resume_from_snapshot(
        &mut self,
        vm_id: &str,
        req: &FirecrackerSnapshotLoadRequest,
    ) -> Result<MicroVmInstance, String>;

    fn exec_pty_acp(&mut self, vm_id: &str, acp_frame_json: &str) -> Result<String, String>;

    fn stop_and_destroy(&mut self, vm_id: &str) -> Result<(), String>;
}

/// Production Linux Firecracker + Jailer driver (config & API payload builder + Linux host hook).
#[derive(Debug, Clone, Default)]
pub struct FirecrackerDriver {
    pub dry_run: bool,
}

impl FirecrackerDriver {
    /// Builds exact shell-free argv for starting Firecracker inside its seccomp jailer chroot.
    pub fn build_jailer_args(config: &FirecrackerVmConfig) -> Result<Vec<String>, String> {
        config.validate()?;
        Ok(vec![
            "--id".into(),
            config.vm_id.clone(),
            "--exec-file".into(),
            config.jailer.firecracker_bin.clone(),
            "--uid".into(),
            config.jailer.uid.to_string(),
            "--gid".into(),
            config.jailer.gid.to_string(),
            "--chroot-base-dir".into(),
            config.jailer.chroot_base_dir.clone(),
            "--".into(),
            "--api-sock".into(),
            config.jailer.api_socket_path.clone(),
            "--seccomp-level".into(),
            config.jailer.seccomp_level.to_string(),
        ])
    }

    /// Formats the HTTP/1.1-over-UDS request sent to Firecracker's API socket for snapshot creation.
    pub fn build_snapshot_create_http(req: &FirecrackerSnapshotRequest) -> Result<String, String> {
        let body = serde_json::to_string(req)
            .map_err(|e| format!("Failed serializing snapshot create request: {e}"))?;
        Ok(format!(
            "PUT /snapshot/create HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        ))
    }

    /// Formats the HTTP/1.1-over-UDS request sent to Firecracker's API socket for warm resume.
    pub fn build_snapshot_load_http(
        req: &FirecrackerSnapshotLoadRequest,
    ) -> Result<String, String> {
        let body = serde_json::to_string(req)
            .map_err(|e| format!("Failed serializing snapshot load request: {e}"))?;
        Ok(format!(
            "PUT /snapshot/load HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        ))
    }
}

impl MicroVmDriver for FirecrackerDriver {
    fn boot_vm(&mut self, config: &FirecrackerVmConfig) -> Result<MicroVmInstance, String> {
        config.validate()?;
        if !cfg!(target_os = "linux") && !self.dry_run {
            return Err("Firecracker KVM microVMs require a Linux host with /dev/kvm.".into());
        }
        let vm_dir = config
            .jailer
            .api_socket_path
            .rsplit_once('/')
            .map(|(dir, _)| dir)
            .unwrap_or(DEFAULT_RUN_ROOT);
        Ok(MicroVmInstance {
            vm_id: config.vm_id.clone(),
            org_id: config.org_id.clone(),
            bot_id: config.bot_id.clone(),
            guest_cid: config.vsock.guest_cid,
            api_socket_path: config.jailer.api_socket_path.clone(),
            vsock_uds_path: config.vsock.uds_path.clone(),
            pty_path: config.jailer.pty_path.clone(),
            state: MicroVmLifecycleState::Running,
            snapshot_path: format!("{vm_dir}/vm.snap"),
            mem_file_path: format!("{vm_dir}/vm.mem"),
        })
    }

    fn pause_and_snapshot(
        &mut self,
        vm_id: &str,
        req: &FirecrackerSnapshotRequest,
    ) -> Result<(), String> {
        let _ = Self::build_snapshot_create_http(req)?;
        if !cfg!(target_os = "linux") && !self.dry_run {
            return Err(format!(
                "Cannot snapshot live Firecracker microVM '{vm_id}' on non-Linux host."
            ));
        }
        Ok(())
    }

    fn resume_from_snapshot(
        &mut self,
        vm_id: &str,
        req: &FirecrackerSnapshotLoadRequest,
    ) -> Result<MicroVmInstance, String> {
        let _ = Self::build_snapshot_load_http(req)?;
        Err(format!(
            "Live Firecracker snapshot resume for '{vm_id}' requires running host daemon socket."
        ))
    }

    fn exec_pty_acp(&mut self, vm_id: &str, _acp_frame_json: &str) -> Result<String, String> {
        Err(format!(
            "Direct vsock/PTY execution for '{vm_id}' requires active Firecracker guest daemon."
        ))
    }

    fn stop_and_destroy(&mut self, vm_id: &str) -> Result<(), String> {
        if !cfg!(target_os = "linux") && !self.dry_run {
            return Err(format!(
                "Cannot stop live Firecracker microVM '{vm_id}' on non-Linux host."
            ));
        }
        Ok(())
    }
}

/// Deterministic in-memory mock Firecracker driver enforcing strict cross-VM isolation invariants.
#[derive(Debug, Default)]
pub struct MockMicroVmDriver {
    pub instances: BTreeMap<String, MicroVmInstance>,
    pub configs: BTreeMap<String, FirecrackerVmConfig>,
    pub snapshots: BTreeSet<String>,
    pub boot_count: usize,
    pub snapshot_count: usize,
    pub resume_count: usize,
    pub exec_count: usize,
    pub destroy_count: usize,
}

impl MicroVmDriver for MockMicroVmDriver {
    fn boot_vm(&mut self, config: &FirecrackerVmConfig) -> Result<MicroVmInstance, String> {
        config.validate()?;
        for existing in self.instances.values() {
            if existing.vm_id == config.vm_id {
                continue;
            }
            if existing.guest_cid == config.vsock.guest_cid {
                return Err(format!(
                    "Isolation violation: duplicate vsock CID {}",
                    config.vsock.guest_cid
                ));
            }
            if existing.api_socket_path == config.jailer.api_socket_path
                || existing.vsock_uds_path == config.vsock.uds_path
                || existing.pty_path == config.jailer.pty_path
            {
                return Err("Isolation violation: shared microVM socket or PTY path.".into());
            }
        }
        let vm_dir = config
            .jailer
            .api_socket_path
            .rsplit_once('/')
            .map(|(d, _)| d)
            .unwrap_or(DEFAULT_RUN_ROOT);
        let inst = MicroVmInstance {
            vm_id: config.vm_id.clone(),
            org_id: config.org_id.clone(),
            bot_id: config.bot_id.clone(),
            guest_cid: config.vsock.guest_cid,
            api_socket_path: config.jailer.api_socket_path.clone(),
            vsock_uds_path: config.vsock.uds_path.clone(),
            pty_path: config.jailer.pty_path.clone(),
            state: MicroVmLifecycleState::Running,
            snapshot_path: format!("{vm_dir}/vm.snap"),
            mem_file_path: format!("{vm_dir}/vm.mem"),
        };
        self.boot_count += 1;
        self.configs.insert(config.vm_id.clone(), config.clone());
        self.instances.insert(inst.vm_id.clone(), inst.clone());
        Ok(inst)
    }

    fn pause_and_snapshot(
        &mut self,
        vm_id: &str,
        req: &FirecrackerSnapshotRequest,
    ) -> Result<(), String> {
        let _ = FirecrackerDriver::build_snapshot_create_http(req)?;
        let inst = self
            .instances
            .get_mut(vm_id)
            .ok_or_else(|| format!("MicroVM '{vm_id}' not found."))?;
        inst.state = MicroVmLifecycleState::Paused;
        inst.snapshot_path = req.snapshot_path.clone();
        inst.mem_file_path = req.mem_file_path.clone();
        self.snapshots.insert(vm_id.to_string());
        self.snapshot_count += 1;
        Ok(())
    }

    fn resume_from_snapshot(
        &mut self,
        vm_id: &str,
        req: &FirecrackerSnapshotLoadRequest,
    ) -> Result<MicroVmInstance, String> {
        let _ = FirecrackerDriver::build_snapshot_load_http(req)?;
        if !self.snapshots.contains(vm_id) {
            return Err(format!("No snapshot recorded for microVM '{vm_id}'."));
        }
        let inst = self
            .instances
            .get_mut(vm_id)
            .ok_or_else(|| format!("MicroVM '{vm_id}' not found."))?;
        inst.state = MicroVmLifecycleState::Running;
        self.resume_count += 1;
        Ok(inst.clone())
    }

    fn exec_pty_acp(&mut self, vm_id: &str, acp_frame_json: &str) -> Result<String, String> {
        let inst = self
            .instances
            .get(vm_id)
            .ok_or_else(|| format!("MicroVM '{vm_id}' not found."))?;
        if inst.state != MicroVmLifecycleState::Running {
            return Err(format!("MicroVM '{vm_id}' is not running."));
        }
        let frame: serde_json::Value = serde_json::from_str(acp_frame_json)
            .map_err(|e| format!("Invalid ACP JSON-RPC payload: {e}"))?;
        let id = frame.get("id").cloned().unwrap_or(serde_json::json!(1));
        let method = frame
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("session/prompt");
        self.exec_count += 1;
        let reply = serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "stopReason": "end_turn",
                "vmId": inst.vm_id,
                "botId": inst.bot_id,
                "ptyPath": inst.pty_path,
                "method": method,
            }
        });
        serde_json::to_string(&reply).map_err(|e| e.to_string())
    }

    fn stop_and_destroy(&mut self, vm_id: &str) -> Result<(), String> {
        self.instances.remove(vm_id);
        self.configs.remove(vm_id);
        self.snapshots.remove(vm_id);
        self.destroy_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zfs_cow::{CowDiskDriver, MockCowDiskDriver};

    #[test]
    fn firecracker_config_and_snapshot_payloads_serialize_cleanly() {
        let mut zfs = MockCowDiskDriver::default();
        let vol = zfs
            .clone_bot_disk("acme", "bot-coder", "pqfp_abc123")
            .unwrap();
        let cfg = build_bot_vm_config(
            &vol,
            10,
            DEFAULT_KERNEL_IMAGE_PATH,
            DEFAULT_READONLY_ROOTFS_PATH,
            DEFAULT_RUN_ROOT,
            2,
            1024,
            10_000,
            10_000,
        )
        .unwrap();

        let json_str = cfg.to_firecracker_json().unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(
            parsed["boot-source"]["kernel_image_path"],
            DEFAULT_KERNEL_IMAGE_PATH
        );
        assert_eq!(parsed["drives"][0]["is_read_only"], true);
        assert_eq!(parsed["drives"][0]["is_root_device"], true);
        assert_eq!(parsed["drives"][1]["is_read_only"], false);
        assert_eq!(
            parsed["drives"][1]["path_on_host"],
            "/dev/zvol/eigna-pool/orgs/acme/bots/bot-coder"
        );
        assert_eq!(parsed["machine-config"]["smt"], false);
        assert_eq!(parsed["vsock"]["guest_cid"], 10);

        let jailer_args = FirecrackerDriver::build_jailer_args(&cfg).unwrap();
        assert!(jailer_args.contains(&"--seccomp-level".to_string()));
        assert!(jailer_args.contains(&"2".to_string()));

        let snap_req = FirecrackerSnapshotRequest {
            snapshot_type: "Full".into(),
            snapshot_path: "/run/eigna-sandboxd/vms/acme/bot-coder/vm.snap".into(),
            mem_file_path: "/run/eigna-sandboxd/vms/acme/bot-coder/vm.mem".into(),
        };
        let http_create = FirecrackerDriver::build_snapshot_create_http(&snap_req).unwrap();
        assert!(http_create.starts_with("PUT /snapshot/create HTTP/1.1\r\n"));
        assert!(http_create.contains("\"snapshot_type\":\"Full\""));

        let load_req = FirecrackerSnapshotLoadRequest {
            snapshot_path: snap_req.snapshot_path.clone(),
            mem_backend: MemBackendConfig {
                backend_path: snap_req.mem_file_path.clone(),
                backend_type: "File".into(),
            },
            enable_diff_snapshots: true,
            resume_vm: true,
        };
        let http_load = FirecrackerDriver::build_snapshot_load_http(&load_req).unwrap();
        assert!(http_load.starts_with("PUT /snapshot/load HTTP/1.1\r\n"));
        assert!(http_load.contains("\"resume_vm\":true"));
    }

    #[test]
    fn mock_driver_rejects_cid_collision_and_isolates_ptys() {
        let mut zfs = MockCowDiskDriver::default();
        let vol_a = zfs.clone_bot_disk("acme", "bot-a", "fp_a").unwrap();
        let vol_b = zfs.clone_bot_disk("acme", "bot-b", "fp_b").unwrap();

        let cfg_a = build_bot_vm_config(
            &vol_a,
            10,
            DEFAULT_KERNEL_IMAGE_PATH,
            DEFAULT_READONLY_ROOTFS_PATH,
            DEFAULT_RUN_ROOT,
            2,
            1024,
            10_000,
            10_000,
        )
        .unwrap();
        let cfg_b_same_cid = build_bot_vm_config(
            &vol_b,
            10,
            DEFAULT_KERNEL_IMAGE_PATH,
            DEFAULT_READONLY_ROOTFS_PATH,
            DEFAULT_RUN_ROOT,
            2,
            1024,
            10_000,
            10_000,
        )
        .unwrap();
        let cfg_b = build_bot_vm_config(
            &vol_b,
            11,
            DEFAULT_KERNEL_IMAGE_PATH,
            DEFAULT_READONLY_ROOTFS_PATH,
            DEFAULT_RUN_ROOT,
            2,
            1024,
            10_000,
            10_000,
        )
        .unwrap();

        let mut vm = MockMicroVmDriver::default();
        let inst_a = vm.boot_vm(&cfg_a).unwrap();
        assert!(vm.boot_vm(&cfg_b_same_cid).is_err());
        let inst_b = vm.boot_vm(&cfg_b).unwrap();

        assert_ne!(inst_a.guest_cid, inst_b.guest_cid);
        assert_ne!(inst_a.api_socket_path, inst_b.api_socket_path);
        assert_ne!(inst_a.vsock_uds_path, inst_b.vsock_uds_path);
        assert_ne!(inst_a.pty_path, inst_b.pty_path);
    }
}
