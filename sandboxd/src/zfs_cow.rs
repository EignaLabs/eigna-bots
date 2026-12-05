//! ZFS Copy-on-Write per-bot encrypted volume management (`0 GB` duplicated base OS image).
//!
//! Each Bot gets its own differential ZFS clone off `<pool>/base@golden` mounted at a
//! strictly disjoint host path and encrypted with a per-bot key wrapped under the client's
//! post-quantum identity (`X25519+ML-KEM-1024`).

use eigna_protocol::EignaUri;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::process::Command;

pub const DEFAULT_ZFS_POOL: &str = "eigna-pool";
pub const DEFAULT_ZFS_BASE_SNAPSHOT: &str = "base@golden";
pub const DEFAULT_ZFS_VOLS_ROOT: &str = "/var/lib/eigna-sandboxd/vols";
pub const DEFAULT_ZFS_KEY_ROOT: &str = "/run/eigna-sandboxd/keys";

/// Strictly validates an org or bot identifier used in ZFS dataset paths and mount roots.
/// Prevents path traversal, ZFS dataset escape, option injection, and shell metacharacters.
pub fn validate_zfs_segment(raw: &str, label: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 63 {
        return Err(format!("{label} must be 1 to 63 characters."));
    }
    if raw.trim() != raw {
        return Err(format!(
            "{label} must not contain leading or trailing whitespace."
        ));
    }
    if raw.contains("..")
        || raw.contains('/')
        || raw.contains('\\')
        || raw.contains('@')
        || raw.starts_with('-')
        || raw.starts_with('.')
    {
        return Err(format!(
            "{label} contains unsafe path or dataset characters."
        ));
    }
    let bytes = raw.as_bytes();
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return Err(format!(
            "{label} must start with a lowercase letter or digit."
        ));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
    {
        return Err(format!(
            "{label} may only contain lowercase letters, digits, hyphens, and underscores."
        ));
    }
    Ok(raw.to_string())
}

/// Validates a ZFS pool name (`eigna-pool`, `tank0`).
pub fn validate_zfs_pool(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 63 || raw.trim() != raw {
        return Err("ZFS pool name must be 1 to 63 non-whitespace characters.".into());
    }
    let bytes = raw.as_bytes();
    if !bytes[0].is_ascii_alphabetic() {
        return Err("ZFS pool name must start with an ASCII letter.".into());
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
    {
        return Err("ZFS pool name contains disallowed characters.".into());
    }
    Ok(raw.to_string())
}

/// Validates a ZFS snapshot label (`golden`, `auto-pause-1733330000`).
pub fn validate_zfs_snapshot_name(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 63 || raw.trim() != raw {
        return Err("ZFS snapshot name must be 1 to 63 non-whitespace characters.".into());
    }
    if raw.contains("..") || raw.contains('/') || raw.contains('@') || raw.starts_with('-') {
        return Err("ZFS snapshot name contains disallowed characters.".into());
    }
    let bytes = raw.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err("ZFS snapshot name must start with an ASCII letter or digit.".into());
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.'))
    {
        return Err("ZFS snapshot name contains invalid characters.".into());
    }
    Ok(raw.to_string())
}

/// Validates a full bot dataset path (`<pool>/orgs/<org>/bots/<bot>`).
pub fn validate_bot_dataset(dataset: &str) -> Result<(String, String, String), String> {
    let parts: Vec<&str> = dataset.split('/').collect();
    if parts.len() != 5 || parts[1] != "orgs" || parts[3] != "bots" {
        return Err("ZFS bot dataset must match '<pool>/orgs/<org_id>/bots/<bot_id>'.".into());
    }
    let pool = validate_zfs_pool(parts[0])?;
    let org_id = validate_zfs_segment(parts[2], "org_id")?;
    let bot_id = validate_zfs_segment(parts[4], "bot_id")?;
    Ok((pool, org_id, bot_id))
}

/// Validates a client PQ key fingerprint attached to volume encryption metadata.
pub fn validate_pq_key_fingerprint(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 128 || raw.trim() != raw {
        return Err("PQ key fingerprint must be 1 to 128 non-whitespace characters.".into());
    }
    if !raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
    {
        return Err("PQ key fingerprint contains disallowed characters.".into());
    }
    Ok(raw.to_string())
}

/// Per-bot volume encryption binding derived from the client's PQ identity.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ZfsVolumeEncryption {
    pub cipher: String,
    pub pq_wrap_suite: String,
    pub key_uri: String,
    pub pq_key_fingerprint: String,
    pub keylocation_path: String,
    pub volume_key_digest_sha256: String,
}

/// Materialized ZFS Copy-on-Write volume for a single Bot microVM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CowDiskVolume {
    pub org_id: String,
    pub bot_id: String,
    pub dataset: String,
    pub origin_snapshot: String,
    pub mount_path: String,
    pub block_device_path: String,
    pub encryption: ZfsVolumeEncryption,
    /// Differential blocks written by this bot (`0` MiB right after CoW clone).
    pub differential_used_mib: u64,
    pub snapshots: Vec<String>,
}

/// Trait abstracting ZFS Copy-on-Write storage operations so unit tests never spawn `zfs`.
pub trait CowDiskDriver {
    fn clone_bot_disk(
        &mut self,
        org_id: &str,
        bot_id: &str,
        pq_key_fingerprint: &str,
    ) -> Result<CowDiskVolume, String>;

    fn snapshot_bot_disk(&mut self, dataset: &str, snapshot_name: &str) -> Result<String, String>;

    fn destroy_bot_disk(&mut self, dataset: &str) -> Result<(), String>;

    fn inspect_bot_disk(&self, org_id: &str, bot_id: &str)
        -> Result<Option<CowDiskVolume>, String>;
}

/// Builds a validated [`CowDiskVolume`] descriptor with strictly disjoint host paths.
pub fn build_cow_volume_descriptor(
    pool: &str,
    base_snapshot: &str,
    vols_root: &str,
    key_root: &str,
    org_id: &str,
    bot_id: &str,
    pq_key_fingerprint: &str,
) -> Result<CowDiskVolume, String> {
    let clean_pool = validate_zfs_pool(pool)?;
    let (base_ds, base_snap) = base_snapshot
        .split_once('@')
        .ok_or_else(|| "Base snapshot must be formatted as '<dataset>@<snapshot>'.".to_string())?;
    let clean_base_ds = validate_zfs_segment(base_ds, "base_dataset")?;
    let clean_base_snap = validate_zfs_snapshot_name(base_snap)?;
    let clean_org = validate_zfs_segment(org_id, "org_id")?;
    let clean_bot = validate_zfs_segment(bot_id, "bot_id")?;
    let clean_fp = validate_pq_key_fingerprint(pq_key_fingerprint)?;

    if vols_root.is_empty() || vols_root.contains("..") || !vols_root.starts_with('/') {
        return Err("Volumes root must be an absolute path without traversal.".into());
    }
    if key_root.is_empty() || key_root.contains("..") || !key_root.starts_with('/') {
        return Err("Key root must be an absolute path without traversal.".into());
    }

    let origin_snapshot = format!("{clean_pool}/{clean_base_ds}@{clean_base_snap}");
    let dataset = format!("{clean_pool}/orgs/{clean_org}/bots/{clean_bot}");
    let mount_path = format!(
        "{}/{clean_org}/{clean_bot}",
        vols_root.trim_end_matches('/')
    );
    let block_device_path = format!("/dev/zvol/{dataset}");
    let keylocation_path = format!(
        "{}/{clean_org}/{clean_bot}.key",
        key_root.trim_end_matches('/')
    );

    let key_uri_obj = EignaUri::Vault {
        vault_id: format!("{clean_org}-{clean_bot}"),
    };
    key_uri_obj
        .validate()
        .map_err(|e| format!("Invalid volume key URI: {e}"))?;

    let mut hasher = Sha256::new();
    hasher.update(b"eigna-zfs-vol-key-v1|");
    hasher.update(dataset.as_bytes());
    hasher.update(b"|");
    hasher.update(clean_fp.as_bytes());
    let digest = format!("{:x}", hasher.finalize());

    Ok(CowDiskVolume {
        org_id: clean_org,
        bot_id: clean_bot,
        dataset,
        origin_snapshot,
        mount_path,
        block_device_path,
        encryption: ZfsVolumeEncryption {
            cipher: "aes-256-gcm".into(),
            pq_wrap_suite: eigna_protocol::KEM_ALGORITHM_V1.into(),
            key_uri: key_uri_obj.canonical(),
            pq_key_fingerprint: clean_fp,
            keylocation_path,
            volume_key_digest_sha256: digest,
        },
        differential_used_mib: 0,
        snapshots: Vec::new(),
    })
}

/// Real Linux ZFS Copy-on-Write driver (`zfs clone`, `zfs snapshot`, `zfs destroy`).
#[derive(Debug, Clone)]
pub struct ZfsCowDriver {
    pub zfs_bin: String,
    pub pool: String,
    pub base_snapshot: String,
    pub vols_root: String,
    pub key_root: String,
}

impl Default for ZfsCowDriver {
    fn default() -> Self {
        Self {
            zfs_bin: "zfs".into(),
            pool: DEFAULT_ZFS_POOL.into(),
            base_snapshot: DEFAULT_ZFS_BASE_SNAPSHOT.into(),
            vols_root: DEFAULT_ZFS_VOLS_ROOT.into(),
            key_root: DEFAULT_ZFS_KEY_ROOT.into(),
        }
    }
}

impl ZfsCowDriver {
    pub fn new(
        pool: impl Into<String>,
        base_snapshot: impl Into<String>,
        vols_root: impl Into<String>,
        key_root: impl Into<String>,
    ) -> Result<Self, String> {
        let driver = Self {
            zfs_bin: "zfs".into(),
            pool: pool.into(),
            base_snapshot: base_snapshot.into(),
            vols_root: vols_root.into(),
            key_root: key_root.into(),
        };
        validate_zfs_pool(&driver.pool)?;
        let (ds, snap) = driver
            .base_snapshot
            .split_once('@')
            .ok_or_else(|| "Base snapshot must be '<dataset>@<snapshot>'.".to_string())?;
        validate_zfs_segment(ds, "base_dataset")?;
        validate_zfs_snapshot_name(snap)?;
        Ok(driver)
    }

    /// Builds exact shell-free argv for `zfs clone` with per-bot PQ-bound encryption properties.
    pub fn build_clone_args(&self, volume: &CowDiskVolume) -> Vec<String> {
        vec![
            "clone".into(),
            "-p".into(),
            "-o".into(),
            format!("encryption={}", volume.encryption.cipher),
            "-o".into(),
            "keyformat=raw".into(),
            "-o".into(),
            format!("keylocation=file://{}", volume.encryption.keylocation_path),
            "-o".into(),
            format!("mountpoint={}", volume.mount_path),
            "-o".into(),
            format!("eigna:org={}", volume.org_id),
            "-o".into(),
            format!("eigna:bot={}", volume.bot_id),
            "-o".into(),
            format!("eigna:pq_key_fp={}", volume.encryption.pq_key_fingerprint),
            "-o".into(),
            format!(
                "eigna:key_digest={}",
                volume.encryption.volume_key_digest_sha256
            ),
            volume.origin_snapshot.clone(),
            volume.dataset.clone(),
        ]
    }

    /// Builds exact shell-free argv for `zfs snapshot <dataset>@<snapshot_name>`.
    pub fn build_snapshot_args(dataset: &str, snapshot_name: &str) -> Result<Vec<String>, String> {
        validate_bot_dataset(dataset)?;
        let clean_snap = validate_zfs_snapshot_name(snapshot_name)?;
        Ok(vec!["snapshot".into(), format!("{dataset}@{clean_snap}")])
    }

    /// Builds exact shell-free argv for `zfs destroy -r <dataset>`.
    pub fn build_destroy_args(dataset: &str) -> Result<Vec<String>, String> {
        validate_bot_dataset(dataset)?;
        Ok(vec!["destroy".into(), "-r".into(), dataset.to_string()])
    }

    fn run_zfs(&self, args: &[String]) -> Result<String, String> {
        let output = Command::new(&self.zfs_bin)
            .args(args)
            .output()
            .map_err(|e| format!("Failed invoking `{}`: {e}", self.zfs_bin))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("zfs command failed: {stderr}"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

impl CowDiskDriver for ZfsCowDriver {
    fn clone_bot_disk(
        &mut self,
        org_id: &str,
        bot_id: &str,
        pq_key_fingerprint: &str,
    ) -> Result<CowDiskVolume, String> {
        let volume = build_cow_volume_descriptor(
            &self.pool,
            &self.base_snapshot,
            &self.vols_root,
            &self.key_root,
            org_id,
            bot_id,
            pq_key_fingerprint,
        )?;
        let args = self.build_clone_args(&volume);
        self.run_zfs(&args)?;
        Ok(volume)
    }

    fn snapshot_bot_disk(&mut self, dataset: &str, snapshot_name: &str) -> Result<String, String> {
        let args = Self::build_snapshot_args(dataset, snapshot_name)?;
        self.run_zfs(&args)?;
        Ok(args[1].clone())
    }

    fn destroy_bot_disk(&mut self, dataset: &str) -> Result<(), String> {
        let args = Self::build_destroy_args(dataset)?;
        self.run_zfs(&args)?;
        Ok(())
    }

    fn inspect_bot_disk(
        &self,
        org_id: &str,
        bot_id: &str,
    ) -> Result<Option<CowDiskVolume>, String> {
        let clean_org = validate_zfs_segment(org_id, "org_id")?;
        let clean_bot = validate_zfs_segment(bot_id, "bot_id")?;
        let dataset = format!("{}/orgs/{clean_org}/bots/{clean_bot}", self.pool);
        let args = vec![
            "list".into(),
            "-H".into(),
            "-o".into(),
            "name,eigna:pq_key_fp".into(),
            dataset,
        ];
        match self.run_zfs(&args) {
            Ok(out) => {
                let fp = out
                    .split('\t')
                    .nth(1)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != "-")
                    .unwrap_or("unknown");
                let vol = build_cow_volume_descriptor(
                    &self.pool,
                    &self.base_snapshot,
                    &self.vols_root,
                    &self.key_root,
                    &clean_org,
                    &clean_bot,
                    fp,
                )?;
                Ok(Some(vol))
            }
            Err(_) => Ok(None),
        }
    }
}

/// Recorded mock operation captured by [`MockCowDiskDriver`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedZfsOp {
    Clone {
        origin: String,
        dataset: String,
        mount_path: String,
    },
    Snapshot {
        full_snapshot: String,
    },
    Destroy {
        dataset: String,
    },
}

/// Deterministic in-memory ZFS CoW mock driver for unit tests (zero subprocess calls).
#[derive(Debug, Clone)]
pub struct MockCowDiskDriver {
    pub pool: String,
    pub base_snapshot: String,
    pub vols_root: String,
    pub key_root: String,
    pub volumes: BTreeMap<String, CowDiskVolume>,
    pub operations: Vec<RecordedZfsOp>,
}

impl Default for MockCowDiskDriver {
    fn default() -> Self {
        Self {
            pool: DEFAULT_ZFS_POOL.into(),
            base_snapshot: DEFAULT_ZFS_BASE_SNAPSHOT.into(),
            vols_root: DEFAULT_ZFS_VOLS_ROOT.into(),
            key_root: DEFAULT_ZFS_KEY_ROOT.into(),
            volumes: BTreeMap::new(),
            operations: Vec::new(),
        }
    }
}

impl CowDiskDriver for MockCowDiskDriver {
    fn clone_bot_disk(
        &mut self,
        org_id: &str,
        bot_id: &str,
        pq_key_fingerprint: &str,
    ) -> Result<CowDiskVolume, String> {
        let vol = build_cow_volume_descriptor(
            &self.pool,
            &self.base_snapshot,
            &self.vols_root,
            &self.key_root,
            org_id,
            bot_id,
            pq_key_fingerprint,
        )?;
        if self.volumes.contains_key(&vol.dataset) {
            return Err(format!("Dataset '{}' already exists.", vol.dataset));
        }
        // Invariant: no two bots may ever share a mount root or block device.
        if self.volumes.values().any(|existing| {
            existing.mount_path == vol.mount_path
                || existing.block_device_path == vol.block_device_path
        }) {
            return Err("Mount root or block device collision refused.".into());
        }
        self.operations.push(RecordedZfsOp::Clone {
            origin: vol.origin_snapshot.clone(),
            dataset: vol.dataset.clone(),
            mount_path: vol.mount_path.clone(),
        });
        self.volumes.insert(vol.dataset.clone(), vol.clone());
        Ok(vol)
    }

    fn snapshot_bot_disk(&mut self, dataset: &str, snapshot_name: &str) -> Result<String, String> {
        validate_bot_dataset(dataset)?;
        let clean_snap = validate_zfs_snapshot_name(snapshot_name)?;
        let vol = self
            .volumes
            .get_mut(dataset)
            .ok_or_else(|| format!("Dataset '{dataset}' does not exist."))?;
        let full = format!("{dataset}@{clean_snap}");
        vol.snapshots.push(full.clone());
        self.operations.push(RecordedZfsOp::Snapshot {
            full_snapshot: full.clone(),
        });
        Ok(full)
    }

    fn destroy_bot_disk(&mut self, dataset: &str) -> Result<(), String> {
        validate_bot_dataset(dataset)?;
        if self.volumes.remove(dataset).is_none() {
            return Err(format!("Dataset '{dataset}' does not exist."));
        }
        self.operations.push(RecordedZfsOp::Destroy {
            dataset: dataset.to_string(),
        });
        Ok(())
    }

    fn inspect_bot_disk(
        &self,
        org_id: &str,
        bot_id: &str,
    ) -> Result<Option<CowDiskVolume>, String> {
        let clean_org = validate_zfs_segment(org_id, "org_id")?;
        let clean_bot = validate_zfs_segment(bot_id, "bot_id")?;
        let dataset = format!("{}/orgs/{clean_org}/bots/{clean_bot}", self.pool);
        Ok(self.volumes.get(&dataset).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_a_and_bot_b_get_disjoint_cow_volumes_and_zero_base_duplication() {
        let mut mock = MockCowDiskDriver::default();
        let vol_a = mock
            .clone_bot_disk("acme", "bot-alpha", "fp_alpha_01")
            .unwrap();
        let vol_b = mock
            .clone_bot_disk("acme", "bot-bravo", "fp_bravo_02")
            .unwrap();

        assert_eq!(vol_a.origin_snapshot, "eigna-pool/base@golden");
        assert_eq!(vol_b.origin_snapshot, "eigna-pool/base@golden");
        assert_eq!(vol_a.differential_used_mib, 0);
        assert_eq!(vol_b.differential_used_mib, 0);

        // Strictly disjoint datasets, mount roots, block devices, and encryption key digests.
        assert_ne!(vol_a.dataset, vol_b.dataset);
        assert_ne!(vol_a.mount_path, vol_b.mount_path);
        assert_ne!(vol_a.block_device_path, vol_b.block_device_path);
        assert_ne!(
            vol_a.encryption.keylocation_path,
            vol_b.encryption.keylocation_path
        );
        assert_ne!(
            vol_a.encryption.volume_key_digest_sha256,
            vol_b.encryption.volume_key_digest_sha256
        );
        assert!(!vol_a.mount_path.starts_with(&vol_b.mount_path));
        assert!(!vol_b.mount_path.starts_with(&vol_a.mount_path));

        let snap = mock
            .snapshot_bot_disk(&vol_a.dataset, "auto-pause-1000")
            .unwrap();
        assert_eq!(snap, "eigna-pool/orgs/acme/bots/bot-alpha@auto-pause-1000");

        mock.destroy_bot_disk(&vol_a.dataset).unwrap();
        assert!(mock
            .inspect_bot_disk("acme", "bot-alpha")
            .unwrap()
            .is_none());
        assert!(mock
            .inspect_bot_disk("acme", "bot-bravo")
            .unwrap()
            .is_some());
    }

    #[test]
    fn rejects_dataset_and_shell_injection_strings_fail_closed() {
        let mut mock = MockCowDiskDriver::default();
        let bad_inputs = [
            "",
            "../other-org",
            "bot/sub",
            "bot\\sub",
            "bot@snap",
            "bot;rm -rf /",
            "bot$(id)",
            "bot|cat",
            "-oexec=bad",
            ".hidden",
            "UpperCase",
            "space inside",
        ];
        for bad in bad_inputs {
            assert!(
                mock.clone_bot_disk("acme", bad, "fp_ok").is_err(),
                "expected rejection for bot_id={bad:?}"
            );
            assert!(
                mock.clone_bot_disk(bad, "bot-1", "fp_ok").is_err(),
                "expected rejection for org_id={bad:?}"
            );
        }
        assert!(ZfsCowDriver::build_destroy_args("eigna-pool/base").is_err());
        assert!(ZfsCowDriver::build_snapshot_args("eigna-pool/orgs/a/bots/b", "snap;id").is_err());
    }

    #[test]
    fn zfs_driver_builds_exact_encrypted_clone_argv() {
        let driver = ZfsCowDriver::default();
        let vol = build_cow_volume_descriptor(
            &driver.pool,
            &driver.base_snapshot,
            &driver.vols_root,
            &driver.key_root,
            "acme",
            "cw-coding",
            "pqfp_998877",
        )
        .unwrap();
        let args = driver.build_clone_args(&vol);
        assert_eq!(args[0], "clone");
        assert!(args.contains(&"encryption=aes-256-gcm".to_string()));
        assert!(args.contains(&"eigna:pq_key_fp=pqfp_998877".to_string()));
        assert_eq!(args[args.len() - 2], "eigna-pool/base@golden");
        assert_eq!(args[args.len() - 1], "eigna-pool/orgs/acme/bots/cw-coding");
    }
}
