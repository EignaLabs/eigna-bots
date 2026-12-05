//! `eigna-sandboxd`: isolated microVM, ZFS Copy-on-Write encrypted volume, outbound `eigna://`
//! post-quantum ACP transport, and strict zero-loss subscription/quota enforcement crate.

pub mod firecracker;
pub mod orchestrator;
pub mod quota;
pub mod transport;
pub mod zfs_cow;

pub use firecracker::{
    build_bot_vm_config, BootSourceConfig, DriveConfig, FirecrackerDriver,
    FirecrackerSnapshotLoadRequest, FirecrackerSnapshotRequest, FirecrackerVmConfig, JailerConfig,
    MachineConfig, MemBackendConfig, MicroVmDriver, MicroVmInstance, MicroVmLifecycleState,
    MockMicroVmDriver, NetworkInterfaceConfig, VsockConfig, DEFAULT_KERNEL_IMAGE_PATH,
    DEFAULT_READONLY_ROOTFS_PATH, DEFAULT_RUN_ROOT,
};
pub use orchestrator::{
    BotSandboxRecord, IdlePauseEvent, ProvisionBotRequest, SandboxError, SandboxHostConfig,
    SandboxOrchestrator, SandboxProvider, SandboxTurnOutput,
};
pub use quota::{
    CloudPlanTier, CloudVmPowerState, EnterpriseQuotaOverrides, PlanLimits, QuotaDecision,
    QuotaError, QuotaState, SandboxRuntimeMode, DEFAULT_IDLE_AUTO_PAUSE_SECS,
};
pub use transport::{
    derive_iroh_node_id, open_sandbox_acp_frame, seal_sandbox_acp_frame, validate_eigna_uri_str,
    validate_iroh_node_id, validate_relay_url, SandboxAcpEnvelope, SandboxEndpoint,
    DEFAULT_EIGNA_RELAY_URL, SANDBOX_ACP_ENVELOPE_SCHEMA_V1, SANDBOX_DIR_CLIENT_TO_VM,
    SANDBOX_DIR_VM_TO_CLIENT,
};
pub use zfs_cow::{
    build_cow_volume_descriptor, validate_bot_dataset, validate_pq_key_fingerprint,
    validate_zfs_pool, validate_zfs_segment, validate_zfs_snapshot_name, CowDiskDriver,
    CowDiskVolume, MockCowDiskDriver, RecordedZfsOp, ZfsCowDriver, ZfsVolumeEncryption,
    DEFAULT_ZFS_BASE_SNAPSHOT, DEFAULT_ZFS_KEY_ROOT, DEFAULT_ZFS_POOL, DEFAULT_ZFS_VOLS_ROOT,
};
