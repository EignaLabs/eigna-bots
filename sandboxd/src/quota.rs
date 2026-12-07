//! Strict zero-loss cloud subscription, quota, concurrency, and idle auto-pause enforcement.
//!
//! Local execution on the user's computer is always free and unlimited (`$0/mo`).
//! Cloud execution in isolated microVMs fails closed whenever a workspace has no active
//! cloud plan, hits its saved or active VM cap, exhausts monthly VM hours, or reaches `$0`
//! credits.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Default idle auto-pause duration (5 minutes) before snapshotting to disk and stopping RAM billing.
pub const DEFAULT_IDLE_AUTO_PAUSE_SECS: u64 = 5 * 60;

/// Per-Bot execution runtime mode persisted across desktop and mobile.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SandboxRuntimeMode {
    /// Runs directly on the user's computer at zero cloud cost.
    #[default]
    LocalFree,
    /// Runs inside an isolated cloud microVM with a dedicated Copy-on-Write encrypted disk.
    EignaCloud,
}

impl SandboxRuntimeMode {
    pub const fn segmented_label(self) -> &'static str {
        match self {
            Self::LocalFree => "This computer · Free",
            Self::EignaCloud => "Eigna Cloud · Isolated VM",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::LocalFree => "Local",
            Self::EignaCloud => "Eigna Cloud",
        }
    }

    pub const fn is_cloud(self) -> bool {
        matches!(self, Self::EignaCloud)
    }
}

/// Live runtime status chip for a Bot across desktop and mobile UI.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloudVmPowerState {
    #[default]
    LocalOnly,
    Awake,
    Sleeping,
    UpgradeRequired,
}

impl CloudVmPowerState {
    pub const fn chip_label(self) -> &'static str {
        match self {
            Self::LocalOnly => "Local",
            Self::Awake => "Cloud · Awake",
            Self::Sleeping => "Cloud · Sleeping",
            Self::UpgradeRequired => "Upgrade for Cloud",
        }
    }
}

/// Subscription plan tier governing zero-loss cloud VM unit economics.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloudPlanTier {
    /// `$0/mo`: unlimited local Bots, `0` cloud VMs.
    #[default]
    FreeLocal,
    /// `$29/mo`: up to 15 saved CoW cloud bots, max 2 active simultaneously, 120 h/mo VM compute,
    /// mandatory 5 min idle auto-pause, `$8` included credits.
    ProCloud,
    /// `$99/seat/mo`: up to 50 saved CoW cloud bots, max 5 active simultaneously (1 eligible
    /// for 24/7 always-on), 500 h/mo VM compute, `$25` included credits.
    TeamPower,
    /// `$499+/mo`: dedicated private pool, unlimited CoW bots within NVMe quota, configurable
    /// active concurrency and always-on slots.
    EnterpriseSwiss,
    /// Team member and time-limited investor catch-up demo tier with full Cloud VM access.
    Unlimited,
}

impl CloudPlanTier {
    /// Client-facing plan name (never discloses underlying cloud or data centre vendors).
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::FreeLocal => "Free Local",
            Self::ProCloud => "Pro Cloud",
            Self::TeamPower => "Team",
            Self::EnterpriseSwiss => "Enterprise",
            Self::Unlimited => "Unlimited",
        }
    }

    pub const fn price_label(self) -> &'static str {
        match self {
            Self::FreeLocal => "$0/mo",
            Self::ProCloud => "$29/mo",
            Self::TeamPower => "$99/seat/mo",
            Self::EnterpriseSwiss => "$499+/mo",
            Self::Unlimited => "Unlimited",
        }
    }

    pub const fn allows_cloud(self) -> bool {
        !matches!(self, Self::FreeLocal)
    }
}

/// Configurable dedicated pool limits for [`CloudPlanTier::EnterpriseSwiss`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnterpriseQuotaOverrides {
    pub max_active_cloud_vms: u32,
    pub max_always_on_vms: u32,
    pub nvme_quota_mib: u64,
    pub idle_auto_pause_secs: u64,
    #[serde(default)]
    pub monthly_vm_hours_cap: Option<u32>,
}

impl Default for EnterpriseQuotaOverrides {
    fn default() -> Self {
        Self {
            max_active_cloud_vms: 25,
            max_always_on_vms: 5,
            nvme_quota_mib: 2 * 1024 * 1024, // 2 TiB dedicated NVMe pool
            idle_auto_pause_secs: DEFAULT_IDLE_AUTO_PAUSE_SECS,
            monthly_vm_hours_cap: None,
        }
    }
}

/// Effective numeric guardrails resolved for a workspace plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanLimits {
    /// `None` means unlimited CoW bots within `nvme_quota_mib`.
    pub max_saved_cloud_bots: Option<u32>,
    pub max_active_cloud_vms: u32,
    /// `None` means dedicated pool hours (bounded by credits / contract).
    pub included_vm_hours_per_month: Option<u32>,
    pub idle_auto_pause_secs: u64,
    pub included_credits_cents: i64,
    pub max_always_on_vms: u32,
    pub nvme_quota_mib: Option<u64>,
}

impl CloudPlanTier {
    pub fn limits(self, overrides: Option<&EnterpriseQuotaOverrides>) -> PlanLimits {
        match self {
            Self::FreeLocal => PlanLimits {
                max_saved_cloud_bots: Some(0),
                max_active_cloud_vms: 0,
                included_vm_hours_per_month: Some(0),
                idle_auto_pause_secs: 0,
                included_credits_cents: 0,
                max_always_on_vms: 0,
                nvme_quota_mib: Some(0),
            },
            Self::ProCloud => PlanLimits {
                max_saved_cloud_bots: Some(15),
                max_active_cloud_vms: 2,
                included_vm_hours_per_month: Some(120),
                idle_auto_pause_secs: DEFAULT_IDLE_AUTO_PAUSE_SECS,
                included_credits_cents: 800,
                max_always_on_vms: 0,
                nvme_quota_mib: Some(15 * 4 * 1024),
            },
            Self::TeamPower => PlanLimits {
                max_saved_cloud_bots: Some(50),
                max_active_cloud_vms: 5,
                included_vm_hours_per_month: Some(500),
                idle_auto_pause_secs: DEFAULT_IDLE_AUTO_PAUSE_SECS,
                included_credits_cents: 2_500,
                max_always_on_vms: 1,
                nvme_quota_mib: Some(50 * 8 * 1024),
            },
            Self::EnterpriseSwiss => {
                let cfg = overrides.cloned().unwrap_or_default();
                PlanLimits {
                    max_saved_cloud_bots: None,
                    max_active_cloud_vms: cfg.max_active_cloud_vms.max(1),
                    included_vm_hours_per_month: cfg.monthly_vm_hours_cap,
                    idle_auto_pause_secs: cfg.idle_auto_pause_secs,
                    included_credits_cents: 49_900,
                    max_always_on_vms: cfg.max_always_on_vms,
                    nvme_quota_mib: Some(cfg.nvme_quota_mib.max(1024)),
                }
            }
            Self::Unlimited => PlanLimits {
                max_saved_cloud_bots: None,
                max_active_cloud_vms: 25,
                included_vm_hours_per_month: None,
                idle_auto_pause_secs: DEFAULT_IDLE_AUTO_PAUSE_SECS,
                included_credits_cents: 100_000,
                max_always_on_vms: 10,
                nvme_quota_mib: None,
            },
        }
    }
}

/// Fail-closed admission error returned whenever a cloud action would breach unit economics.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum QuotaError {
    CloudRequiresSubscription {
        upgrade_hint: String,
    },
    SavedBotLimitReached {
        used: u32,
        limit: u32,
        plan: CloudPlanTier,
    },
    ActiveConcurrencyLimitReached {
        active: u32,
        limit: u32,
        plan: CloudPlanTier,
    },
    CreditsExhausted {
        balance_cents: i64,
    },
    VmHoursExhausted {
        used_minutes: u32,
        limit_minutes: u32,
    },
    AlwaysOnNotEligible {
        used: u32,
        limit: u32,
        plan: CloudPlanTier,
    },
    NvmeQuotaExceeded {
        used_mib: u64,
        limit_mib: u64,
    },
    ModelKindLocalOnly {
        reason: String,
    },
}

impl fmt::Display for QuotaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CloudRequiresSubscription { upgrade_hint } => f.write_str(upgrade_hint),
            Self::ModelKindLocalOnly { reason } => f.write_str(reason),
            Self::SavedBotLimitReached { used, limit, plan } => write!(
                f,
                "{} allows up to {limit} saved Eigna Cloud Bots ({used} currently saved). Pause or remove one, or upgrade your plan.",
                plan.display_name()
            ),
            Self::ActiveConcurrencyLimitReached {
                active,
                limit,
                plan,
            } => write!(
                f,
                "{} allows up to {limit} active cloud VMs at once ({active} awake). Wait for idle auto-pause (5 min) or sleep one first.",
                plan.display_name()
            ),
            Self::CreditsExhausted { .. } => f.write_str(
                "Cloud credits reached $0.00. Add prepaid credits in Settings to wake cloud VMs. Local Bots on this computer remain free.",
            ),
            Self::VmHoursExhausted {
                used_minutes,
                limit_minutes,
            } => write!(
                f,
                "Monthly cloud VM compute limit reached ({:.1} / {:.1} h). Add credits or upgrade in Settings to continue cloud runs.",
                f64::from(*used_minutes) / 60.0,
                f64::from(*limit_minutes) / 60.0
            ),
            Self::AlwaysOnNotEligible { used, limit, plan } => {
                if *limit == 0 {
                    write!(
                        f,
                        "{} does not include 24/7 always-on VMs. Upgrade to Team or Enterprise for always-on slots.",
                        plan.display_name()
                    )
                } else {
                    write!(
                        f,
                        "{} allows {limit} always-on VM ({used} in use). Turn off always-on on another Bot or upgrade.",
                        plan.display_name()
                    )
                }
            }
            Self::NvmeQuotaExceeded {
                used_mib,
                limit_mib,
            } => write!(
                f,
                "Dedicated storage quota reached ({used_mib} MiB / {limit_mib} MiB). Remove unused snapshots or expand pool storage."
            ),
        }
    }
}

impl std::error::Error for QuotaError {}

/// Outcome of quota admission and keep-alive checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaDecision {
    Allow,
    PauseRequired { reason: String },
    Deny(QuotaError),
}

impl QuotaDecision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// Persisted workspace cloud subscription & live usage snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaState {
    #[serde(default)]
    pub plan: CloudPlanTier,
    #[serde(default)]
    pub saved_cloud_bots: u32,
    #[serde(default)]
    pub active_cloud_vms: u32,
    #[serde(default)]
    pub always_on_vms: u32,
    #[serde(default)]
    pub vm_minutes_used_this_month: u32,
    #[serde(default)]
    pub credit_balance_cents: i64,
    #[serde(default)]
    pub nvme_used_mib: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enterprise_overrides: Option<EnterpriseQuotaOverrides>,
}

impl Default for QuotaState {
    fn default() -> Self {
        Self::for_plan(CloudPlanTier::FreeLocal)
    }
}

impl QuotaState {
    /// Initializes a clean zero-loss quota state with the plan's included credits.
    pub fn for_plan(plan: CloudPlanTier) -> Self {
        let overrides = if plan == CloudPlanTier::EnterpriseSwiss {
            Some(EnterpriseQuotaOverrides::default())
        } else {
            None
        };
        let limits = plan.limits(overrides.as_ref());
        Self {
            plan,
            saved_cloud_bots: 0,
            active_cloud_vms: 0,
            always_on_vms: 0,
            vm_minutes_used_this_month: 0,
            credit_balance_cents: limits.included_credits_cents,
            nvme_used_mib: 0,
            enterprise_overrides: overrides,
        }
    }

    pub fn limits(&self) -> PlanLimits {
        self.plan.limits(self.enterprise_overrides.as_ref())
    }

    /// Returns true if the workspace has hit `$0` credits or exhausted its monthly VM hours.
    pub fn is_hard_cutoff(&self) -> bool {
        if !self.plan.allows_cloud() {
            return true;
        }
        if self.credit_balance_cents <= 0 {
            return true;
        }
        if let Some(hours) = self.limits().included_vm_hours_per_month {
            if self.vm_minutes_used_this_month >= hours.saturating_mul(60) {
                return true;
            }
        }
        false
    }

    fn check_plan_and_cutoff(&self) -> Result<(), QuotaError> {
        if !self.plan.allows_cloud() {
            return Err(QuotaError::CloudRequiresSubscription {
                upgrade_hint: "Eigna Cloud requires a Pro Cloud ($29/mo) or Team plan. Local Bots on this computer remain free and unlimited.".into(),
            });
        }
        if self.credit_balance_cents <= 0 {
            return Err(QuotaError::CreditsExhausted {
                balance_cents: self.credit_balance_cents,
            });
        }
        if let Some(hours) = self.limits().included_vm_hours_per_month {
            let limit_minutes = hours.saturating_mul(60);
            if self.vm_minutes_used_this_month >= limit_minutes {
                return Err(QuotaError::VmHoursExhausted {
                    used_minutes: self.vm_minutes_used_this_month,
                    limit_minutes,
                });
            }
        }
        Ok(())
    }

    /// Strict fail-closed admission check before creating/provisioning a bot.
    pub fn admit_create_bot(
        &self,
        mode: SandboxRuntimeMode,
        requested_always_on: bool,
        estimated_disk_mib: u64,
    ) -> QuotaDecision {
        if mode == SandboxRuntimeMode::LocalFree {
            return QuotaDecision::Allow;
        }
        if let Err(err) = self.check_plan_and_cutoff() {
            return QuotaDecision::Deny(err);
        }
        let limits = self.limits();
        if let Some(max_saved) = limits.max_saved_cloud_bots {
            if self.saved_cloud_bots >= max_saved {
                return QuotaDecision::Deny(QuotaError::SavedBotLimitReached {
                    used: self.saved_cloud_bots,
                    limit: max_saved,
                    plan: self.plan,
                });
            }
        }
        if let Some(nvme_limit) = limits.nvme_quota_mib {
            let projected = self.nvme_used_mib.saturating_add(estimated_disk_mib);
            if projected > nvme_limit {
                return QuotaDecision::Deny(QuotaError::NvmeQuotaExceeded {
                    used_mib: projected,
                    limit_mib: nvme_limit,
                });
            }
        }
        if requested_always_on && self.always_on_vms >= limits.max_always_on_vms {
            return QuotaDecision::Deny(QuotaError::AlwaysOnNotEligible {
                used: self.always_on_vms,
                limit: limits.max_always_on_vms,
                plan: self.plan,
            });
        }
        QuotaDecision::Allow
    }

    /// Strict fail-closed admission check before waking a sleeping/cold bot microVM.
    pub fn admit_wake_bot(&self, mode: SandboxRuntimeMode, is_always_on: bool) -> QuotaDecision {
        if mode == SandboxRuntimeMode::LocalFree {
            return QuotaDecision::Allow;
        }
        if let Err(err) = self.check_plan_and_cutoff() {
            return QuotaDecision::Deny(err);
        }
        let limits = self.limits();
        if is_always_on && limits.max_always_on_vms == 0 {
            return QuotaDecision::Deny(QuotaError::AlwaysOnNotEligible {
                used: self.always_on_vms,
                limit: 0,
                plan: self.plan,
            });
        }
        if self.active_cloud_vms >= limits.max_active_cloud_vms {
            return QuotaDecision::Deny(QuotaError::ActiveConcurrencyLimitReached {
                active: self.active_cloud_vms,
                limit: limits.max_active_cloud_vms,
                plan: self.plan,
            });
        }
        QuotaDecision::Allow
    }

    /// Evaluates whether an already-awake cloud microVM may stay running or MUST snapshot & pause.
    ///
    /// Hard `$0` credit and monthly VM-hour cutoffs override always-on so negative margin is
    /// structurally impossible.
    pub fn evaluate_keep_alive(&self, idle_secs: u64, is_always_on: bool) -> QuotaDecision {
        if let Err(err) = self.check_plan_and_cutoff() {
            return QuotaDecision::PauseRequired {
                reason: err.to_string(),
            };
        }
        let limits = self.limits();
        if !is_always_on
            && limits.idle_auto_pause_secs > 0
            && idle_secs >= limits.idle_auto_pause_secs
        {
            return QuotaDecision::PauseRequired {
                reason: format!(
                    "Idle auto-pause reached ({} min idle). Snapshot saved and RAM released.",
                    limits.idle_auto_pause_secs / 60
                ),
            };
        }
        QuotaDecision::Allow
    }

    pub fn saved_bots_summary(&self) -> String {
        match self.limits().max_saved_cloud_bots {
            Some(limit) => format!("{} / {limit}", self.saved_cloud_bots),
            None => format!("{} / Pool quota", self.saved_cloud_bots),
        }
    }

    pub fn active_vms_summary(&self) -> String {
        let limit = self.limits().max_active_cloud_vms;
        format!("{} / {limit}", self.active_cloud_vms)
    }

    pub fn vm_hours_remaining_summary(&self) -> String {
        match self.limits().included_vm_hours_per_month {
            Some(0) => "0 h".into(),
            Some(hours) => {
                let total_mins = hours.saturating_mul(60);
                let rem_mins = total_mins.saturating_sub(self.vm_minutes_used_this_month);
                format!("{:.1} / {hours} h", f64::from(rem_mins) / 60.0)
            }
            None => "Dedicated pool".into(),
        }
    }

    pub fn credits_summary(&self) -> String {
        let cents = self.credit_balance_cents.max(0);
        format!("${}.{:02}", cents / 100, cents % 100)
    }

    pub fn auto_pause_summary(&self) -> String {
        let secs = self.limits().idle_auto_pause_secs;
        if secs == 0 {
            "Local only".into()
        } else {
            format!("{} min idle", secs / 60)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_local_allows_unlimited_local_and_blocks_cloud() {
        let q = QuotaState::for_plan(CloudPlanTier::FreeLocal);
        assert!(q
            .admit_create_bot(SandboxRuntimeMode::LocalFree, false, 0)
            .is_allowed());
        assert!(q
            .admit_wake_bot(SandboxRuntimeMode::LocalFree, false)
            .is_allowed());

        match q.admit_create_bot(SandboxRuntimeMode::EignaCloud, false, 0) {
            QuotaDecision::Deny(QuotaError::CloudRequiresSubscription { upgrade_hint }) => {
                assert!(upgrade_hint.contains("Pro Cloud"));
                assert!(upgrade_hint.contains("Local Bots"));
                assert!(!upgrade_hint.to_ascii_lowercase().contains("coworker"));
                assert!(!upgrade_hint.contains("--"));
                assert!(!upgrade_hint.to_ascii_lowercase().contains("beta"));
            }
            other => panic!("expected CloudRequiresSubscription, got {other:?}"),
        }
        assert!(matches!(
            q.admit_wake_bot(SandboxRuntimeMode::EignaCloud, false),
            QuotaDecision::Deny(QuotaError::CloudRequiresSubscription { .. })
        ));
    }

    #[test]
    fn pro_cloud_enforces_saved_concurrency_idle_and_zero_credit_cutoff() {
        let mut q = QuotaState::for_plan(CloudPlanTier::ProCloud);
        assert_eq!(q.credit_balance_cents, 800);
        assert_eq!(q.limits().max_saved_cloud_bots, Some(15));
        assert_eq!(q.limits().max_active_cloud_vms, 2);
        assert_eq!(q.limits().included_vm_hours_per_month, Some(120));
        assert_eq!(q.limits().idle_auto_pause_secs, 300);

        q.saved_cloud_bots = 14;
        assert!(q
            .admit_create_bot(SandboxRuntimeMode::EignaCloud, false, 0)
            .is_allowed());
        q.saved_cloud_bots = 15;
        assert!(matches!(
            q.admit_create_bot(SandboxRuntimeMode::EignaCloud, false, 0),
            QuotaDecision::Deny(QuotaError::SavedBotLimitReached {
                used: 15,
                limit: 15,
                ..
            })
        ));

        // Always-on rejected on Pro Cloud.
        q.saved_cloud_bots = 1;
        assert!(matches!(
            q.admit_create_bot(SandboxRuntimeMode::EignaCloud, true, 0),
            QuotaDecision::Deny(QuotaError::AlwaysOnNotEligible { limit: 0, .. })
        ));

        // Concurrency cap: 2 allowed, 3rd denied.
        q.active_cloud_vms = 1;
        assert!(q
            .admit_wake_bot(SandboxRuntimeMode::EignaCloud, false)
            .is_allowed());
        q.active_cloud_vms = 2;
        assert!(matches!(
            q.admit_wake_bot(SandboxRuntimeMode::EignaCloud, false),
            QuotaDecision::Deny(QuotaError::ActiveConcurrencyLimitReached {
                active: 2,
                limit: 2,
                ..
            })
        ));

        // 5-minute idle auto-pause detector.
        assert!(q.evaluate_keep_alive(299, false).is_allowed());
        assert!(matches!(
            q.evaluate_keep_alive(300, false),
            QuotaDecision::PauseRequired { .. }
        ));

        // Hard fail-closed cutoff at $0 credits and exhausted monthly hours.
        q.active_cloud_vms = 0;
        q.credit_balance_cents = 0;
        assert!(matches!(
            q.admit_wake_bot(SandboxRuntimeMode::EignaCloud, false),
            QuotaDecision::Deny(QuotaError::CreditsExhausted { balance_cents: 0 })
        ));
        assert!(matches!(
            q.evaluate_keep_alive(0, false),
            QuotaDecision::PauseRequired { .. }
        ));

        q.credit_balance_cents = 500;
        q.vm_minutes_used_this_month = 120 * 60;
        assert!(matches!(
            q.admit_wake_bot(SandboxRuntimeMode::EignaCloud, false),
            QuotaDecision::Deny(QuotaError::VmHoursExhausted { .. })
        ));
    }

    #[test]
    fn team_power_allows_one_always_on_slot_and_enterprise_uses_nvme_quota() {
        let mut team = QuotaState::for_plan(CloudPlanTier::TeamPower);
        assert_eq!(team.credit_balance_cents, 2_500);
        assert!(team
            .admit_create_bot(SandboxRuntimeMode::EignaCloud, true, 0)
            .is_allowed());
        team.always_on_vms = 1;
        assert!(matches!(
            team.admit_create_bot(SandboxRuntimeMode::EignaCloud, true, 0),
            QuotaDecision::Deny(QuotaError::AlwaysOnNotEligible {
                used: 1,
                limit: 1,
                ..
            })
        ));
        // Always-on survives 5 min idle while credits remain positive.
        assert!(team.evaluate_keep_alive(3600, true).is_allowed());
        // Hard cutoff overrides even always-on at $0 credits!
        team.credit_balance_cents = 0;
        assert!(matches!(
            team.evaluate_keep_alive(0, true),
            QuotaDecision::PauseRequired { .. }
        ));

        let mut ent = QuotaState::for_plan(CloudPlanTier::EnterpriseSwiss);
        ent.saved_cloud_bots = 500;
        assert!(ent
            .admit_create_bot(SandboxRuntimeMode::EignaCloud, false, 1024)
            .is_allowed());
        assert_eq!(ent.plan.display_name(), "Enterprise");
        ent.nvme_used_mib = ent.limits().nvme_quota_mib.unwrap();
        assert!(matches!(
            ent.admit_create_bot(SandboxRuntimeMode::EignaCloud, false, 64),
            QuotaDecision::Deny(QuotaError::NvmeQuotaExceeded { .. })
        ));
    }

    #[test]
    fn quota_error_copy_uses_bots_and_forbids_legacy_coworker_term() {
        let forbidden = concat!("co", "worker");
        let free_hint = match QuotaState::for_plan(CloudPlanTier::FreeLocal).admit_create_bot(
            SandboxRuntimeMode::EignaCloud,
            false,
            0,
        ) {
            QuotaDecision::Deny(err) => err.to_string(),
            other => panic!("expected Deny, got {other:?}"),
        };
        let errors = [
            QuotaError::CloudRequiresSubscription {
                upgrade_hint: free_hint,
            },
            QuotaError::SavedBotLimitReached {
                used: 15,
                limit: 15,
                plan: CloudPlanTier::ProCloud,
            },
            QuotaError::CreditsExhausted { balance_cents: 0 },
            QuotaError::AlwaysOnNotEligible {
                used: 1,
                limit: 1,
                plan: CloudPlanTier::TeamPower,
            },
        ];
        for err in errors {
            let msg = err.to_string();
            assert!(
                !msg.to_ascii_lowercase().contains(forbidden),
                "QuotaError copy leaked forbidden term: {msg}"
            );
            assert!(
                msg.contains("Bot"),
                "QuotaError copy must use Bot/Bots wording: {msg}"
            );
        }
    }

    #[test]
    fn unlimited_plan_unlocks_full_cloud_access() {
        assert_eq!(CloudPlanTier::Unlimited.display_name(), "Unlimited");
        assert!(CloudPlanTier::Unlimited.allows_cloud());
        let q = QuotaState::for_plan(CloudPlanTier::Unlimited);
        assert_eq!(
            q.admit_create_bot(SandboxRuntimeMode::EignaCloud, true, 0),
            QuotaDecision::Allow
        );
    }
}
