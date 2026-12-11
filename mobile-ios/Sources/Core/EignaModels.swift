import Foundation

// MARK: - Auth & Identity

public struct EignaMembership: Codable, Equatable, Hashable, Identifiable, Sendable {
    public var id: String { orgId }
    public let orgId: String
    public let orgSlug: String
    public let orgDisplayName: String
    public let orgSector: String
    public let role: String
    public let orgLogoUrl: String?

    enum CodingKeys: String, CodingKey {
        case orgId = "org_id"
        case orgSlug = "org_slug"
        case orgDisplayName = "org_display_name"
        case orgSector = "org_sector"
        case role
        case orgLogoUrl = "org_logo_url"
    }

    public init(
        orgId: String,
        orgSlug: String,
        orgDisplayName: String,
        orgSector: String = "",
        role: String = "member",
        orgLogoUrl: String? = nil
    ) {
        self.orgId = orgId
        self.orgSlug = orgSlug
        self.orgDisplayName = orgDisplayName
        self.orgSector = orgSector
        self.role = role
        let trimmed = orgLogoUrl?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.orgLogoUrl = (trimmed?.isEmpty == false) ? trimmed : nil
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let raw = try decoder.singleValueContainer().decode([String: AnyCodableValue].self)
        self.orgId = (try? c.decode(String.self, forKey: .orgId))
            ?? raw["orgId"]?.stringValue ?? ""
        self.orgSlug = (try? c.decode(String.self, forKey: .orgSlug))
            ?? raw["orgSlug"]?.stringValue ?? ""
        self.orgDisplayName = (try? c.decode(String.self, forKey: .orgDisplayName))
            ?? raw["orgDisplayName"]?.stringValue ?? self.orgSlug
        self.orgSector = (try? c.decode(String.self, forKey: .orgSector))
            ?? raw["orgSector"]?.stringValue ?? ""
        self.role = (try? c.decode(String.self, forKey: .role))
            ?? raw["role"]?.stringValue ?? "member"
        let rawLogo = (try? c.decodeIfPresent(String.self, forKey: .orgLogoUrl))
            ?? raw["orgLogoUrl"]?.stringValue
            ?? raw["logo_url"]?.stringValue
            ?? raw["logoUrl"]?.stringValue
        let trimmedLogo = rawLogo?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.orgLogoUrl = (trimmedLogo?.isEmpty == false) ? trimmedLogo : nil
    }
}

public struct EignaAccount: Codable, Equatable, Sendable {
    public let userId: String
    public let email: String
    public let name: String?
    public let role: String
    public let orgId: String
    public let orgSlug: String
    public let orgName: String
    public let orgLogoUrl: String?
    public let approved: Bool
    public let memberships: [EignaMembership]

    public var displayName: String {
        let trimmed = name?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return trimmed.isEmpty ? email : trimmed
    }

    public var activeOrgLogoUrl: String? {
        if let membershipLogo = memberships.first(where: { $0.orgId == orgId })?.orgLogoUrl,
           !membershipLogo.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return membershipLogo
        }
        let trimmed = orgLogoUrl?.trimmingCharacters(in: .whitespacesAndNewlines)
        return (trimmed?.isEmpty == false) ? trimmed : nil
    }

    public var initials: String {
        let parts = displayName.split(whereSeparator: { !$0.isLetter && !$0.isNumber })
        if parts.count >= 2 {
            return String(parts[0].prefix(1) + parts[1].prefix(1)).uppercased()
        }
        return String(displayName.prefix(2)).uppercased()
    }

    public init(
        userId: String,
        email: String,
        name: String?,
        role: String,
        orgId: String,
        orgSlug: String,
        orgName: String,
        orgLogoUrl: String? = nil,
        approved: Bool = true,
        memberships: [EignaMembership] = []
    ) {
        self.userId = userId
        self.email = email
        self.name = name
        self.role = role
        self.orgId = orgId
        self.orgSlug = orgSlug
        self.orgName = orgName
        let trimmedLogo = orgLogoUrl?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.orgLogoUrl = (trimmedLogo?.isEmpty == false) ? trimmedLogo : nil
        self.approved = approved
        self.memberships = memberships.isEmpty
            ? [EignaMembership(orgId: orgId, orgSlug: orgSlug, orgDisplayName: orgName, role: role, orgLogoUrl: self.orgLogoUrl)]
            : memberships
    }
}

public struct EmailCodeStartResponse: Codable, Equatable, Sendable {
    public let challengeId: String
    public let message: String

    enum CodingKeys: String, CodingKey {
        case challengeId = "challenge_id"
        case message
    }
}

public struct HandoffStartResponse: Codable, Equatable, Sendable {
    public let object: String
    public let handoffId: String
    public let status: String
    public let authorizationUrl: String
    public let expiresAt: String

    enum CodingKeys: String, CodingKey {
        case object
        case handoffId = "handoff_id"
        case status
        case authorizationUrl = "authorization_url"
        case expiresAt = "expires_at"
    }
}

public enum HandoffExchangeOutcome: Equatable, Sendable {
    case pending(status: String, expiresAt: String)
    case complete(account: EignaAccount, sessionCookie: String?)
    case refused(code: String, message: String)
}

// MARK: - Billing & Trial (B18)

public struct CloudPlanLimits: Codable, Equatable, Sendable {
    public let maxCloudVms: Int
    public let monthlyVmHoursCap: Int
    public let sustainedConcurrency: Int
    public let burstConcurrency: Int
    public let rpmCap: Int
    public let monthlyTrainingGpuHoursCap: Int
    public let priceEurCents: Int?
    public let exclVat: Bool
    public let allowIncludedDedicated48gb: Bool

    enum CodingKeys: String, CodingKey {
        case maxCloudVms = "max_cloud_vms"
        case monthlyVmHoursCap = "monthly_vm_hours_cap"
        case sustainedConcurrency = "sustained_concurrency"
        case burstConcurrency = "burst_concurrency"
        case rpmCap = "rpm_cap"
        case monthlyTrainingGpuHoursCap = "monthly_training_gpu_hours_cap"
        case priceEurCents = "price_eur_cents"
        case exclVat = "excl_vat"
        case allowIncludedDedicated48gb = "allow_included_dedicated_48gb"
    }

    public init(
        maxCloudVms: Int = 4,
        monthlyVmHoursCap: Int = 200,
        sustainedConcurrency: Int = 4,
        burstConcurrency: Int = 8,
        rpmCap: Int = 120,
        monthlyTrainingGpuHoursCap: Int = 10,
        priceEurCents: Int? = nil,
        exclVat: Bool = true,
        allowIncludedDedicated48gb: Bool = false
    ) {
        self.maxCloudVms = maxCloudVms
        self.monthlyVmHoursCap = monthlyVmHoursCap
        self.sustainedConcurrency = sustainedConcurrency
        self.burstConcurrency = burstConcurrency
        self.rpmCap = rpmCap
        self.monthlyTrainingGpuHoursCap = monthlyTrainingGpuHoursCap
        self.priceEurCents = priceEurCents
        self.exclVat = exclVat
        self.allowIncludedDedicated48gb = allowIncludedDedicated48gb
    }
}

public struct CloudBillingStatus: Codable, Equatable, Sendable {
    public let orgId: String
    public let plan: String
    public let displayName: String
    public let isUnlimited: Bool
    public let isTrial: Bool
    public let grantSource: String?
    public let trialEndsAt: String?
    public let trialDaysRemaining: Int?
    public let hasStripeBilling: Bool
    public let limits: CloudPlanLimits?

    enum CodingKeys: String, CodingKey {
        case orgId = "org_id"
        case plan
        case displayName = "display_name"
        case isUnlimited = "is_unlimited"
        case isTrial = "is_trial"
        case grantSource = "grant_source"
        case trialEndsAt = "trial_ends_at"
        case trialDaysRemaining = "trial_days_remaining"
        case hasStripeBilling = "has_stripe_billing"
        case limits
    }

    public var trialBannerText: String? {
        guard isTrial else { return nil }
        let days = max(0, trialDaysRemaining ?? 0)
        return "Trial · \(days)d left · No card required"
    }
}

public struct CloudBillingPortalResponse: Codable, Equatable, Sendable {
    public let portalUrl: String

    enum CodingKeys: String, CodingKey {
        case portalUrl = "portal_url"
    }
}

// MARK: - Models, Bots, Groups & Chat

public enum ModelTier: String, Codable, Sendable {
    case base
    case company
    case custom
}

public enum ModelReadiness: String, Codable, Sendable {
    case ready
    case warming
    case learning
    case asleep

    public var label: String {
        switch self {
        case .ready: return "Ready"
        case .warming: return "Warming"
        case .learning: return "Learning"
        case .asleep: return "Asleep"
        }
    }
}

public struct ModelHardwareTelemetry: Codable, Equatable, Sendable {
    public let gpuName: String
    public let machineId: String
    public let vramUsedGb: Double?
    public let vramTotalGb: Double
    public let precision: String
    public let bitsPerWeight: Double
    public let quantization: String

    enum CodingKeys: String, CodingKey {
        case gpuName = "gpu_name"
        case machineId = "machine_id"
        case vramUsedGb = "vram_used_gb"
        case vramTotalGb = "vram_total_gb"
        case precision
        case bitsPerWeight = "bits_per_weight"
        case quantization
        case baseModels = "base_models"
    }

    public let baseModels: [String]

    public init(
        gpuName: String,
        machineId: String,
        vramUsedGb: Double? = nil,
        vramTotalGb: Double,
        precision: String,
        bitsPerWeight: Double,
        quantization: String,
        baseModels: [String] = []
    ) {
        self.gpuName = gpuName
        self.machineId = machineId
        self.vramUsedGb = vramUsedGb
        self.vramTotalGb = vramTotalGb
        self.precision = precision
        self.bitsPerWeight = bitsPerWeight
        self.quantization = quantization
        self.baseModels = baseModels
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.gpuName = try c.decode(String.self, forKey: .gpuName)
        self.machineId = try c.decode(String.self, forKey: .machineId)
        self.vramUsedGb = try c.decodeIfPresent(Double.self, forKey: .vramUsedGb)
        self.vramTotalGb = try c.decode(Double.self, forKey: .vramTotalGb)
        self.precision = try c.decode(String.self, forKey: .precision)
        self.bitsPerWeight = try c.decode(Double.self, forKey: .bitsPerWeight)
        self.quantization = try c.decode(String.self, forKey: .quantization)
        self.baseModels = try c.decodeIfPresent([String].self, forKey: .baseModels) ?? []
    }

    public var precisionBadge: String {
        let quantLower = quantization.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let precTrim = precision.trimmingCharacters(in: .whitespacesAndNewlines)
        let isSubQuant = quantLower == "sub-quant"
            || quantLower == "sub_quant"
            || quantLower == "subquant"
            || precTrim.lowercased() == "sub-quant"
            || bitsPerWeight < 1.5
        if isSubQuant {
            if bitsPerWeight.isFinite && bitsPerWeight > 0 && bitsPerWeight < 1.5 {
                let raw = String(format: "%.2f", bitsPerWeight)
                let trimmed = raw.replacingOccurrences(of: #"(\.\d*?[1-9])0+$|\.0+$"#, with: "$1", options: .regularExpression)
                return "Sub-Quant · \(trimmed)-bit"
            }
            return "Sub-Quant · <1-bit"
        }
        let label = precTrim.isEmpty ? quantLower.uppercased() : precTrim
        let rounded = bitsPerWeight.rounded()
        if bitsPerWeight.isFinite && abs(bitsPerWeight - rounded) < 0.05 && rounded >= 1 {
            return "\(label) · \(Int(rounded))-bit"
        }
        return String(format: "%@ · %.1f-bit", label, bitsPerWeight)
    }

    public var vramUsageRatio: Double? {
        guard let used = vramUsedGb, used.isFinite, vramTotalGb.isFinite, vramTotalGb > 0 else {
            return nil
        }
        return min(max(used / vramTotalGb, 0.0), 1.0)
    }

    public var vramReadout: String {
        if let used = vramUsedGb, let ratio = vramUsageRatio {
            let pct = Int((ratio * 100.0).rounded())
            return String(format: "%.1f / %.0f GB (%d%%)", used, vramTotalGb, pct)
        }
        return String(format: "%.0f GB capacity", vramTotalGb)
    }
}

public enum BaseModelFamily: String, CaseIterable, Equatable, Sendable {
    case qwen
    case gemma
    case timesFm
    case deepSeek
    case kimi
    case ergo
    case glm
    case muse
    case mistral
    case nvidia
    case microsoft
    case generic

    public static func from(baseModelName raw: String) -> BaseModelFamily {
        let lower = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let tokens = Set(lower.components(separatedBy: CharacterSet.alphanumerics.inverted).filter { !$0.isEmpty })
        if lower.contains("qwen") {
            return .qwen
        } else if lower.contains("timesfm") || lower.contains("times-fm") || lower.contains("google") {
            return .timesFm
        } else if lower.contains("gemma") {
            return .gemma
        } else if lower.contains("deepseek") {
            return .deepSeek
        } else if lower.contains("kimi") || lower.contains("moonshot") {
            return .kimi
        } else if tokens.contains("ergo") || lower.contains("chronos") || lower.contains("amazon") {
            return .ergo
        } else if tokens.contains("glm") || lower.contains("glm-") || lower.contains("glm4") {
            return .glm
        } else if tokens.contains("muse") || lower.contains("llama") || tokens.contains("meta") {
            return .muse
        } else if lower.contains("mistral") || lower.contains("mixtral") {
            return .mistral
        } else if lower.contains("nemotron") || lower.contains("nvidia") {
            return .nvidia
        } else if tokens.contains("phi") || lower.contains("phi-") || lower.contains("microsoft") {
            return .microsoft
        } else {
            return .generic
        }
    }

    public var accentHex: UInt32 {
        switch self {
        case .qwen: return 0x6366F1
        case .gemma: return 0x10B981
        case .timesFm: return 0x3B82F6
        case .deepSeek: return 0x2563EB
        case .kimi: return 0x8B5CF6
        case .ergo: return 0xD97706
        case .glm: return 0x0EA5E9
        case .muse: return 0x0284C7
        case .mistral: return 0xEA580C
        case .nvidia: return 0x16A34A
        case .microsoft: return 0x0EA5E9
        case .generic: return 0x64748B
        }
    }
}

public struct EignaModelItem: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let kind: String
    public let status: ModelReadiness
    public let version: String
    public let tier: ModelTier
    public let protocolUri: String?
    public let hardware: ModelHardwareTelemetry?
    public let baseModels: [String]

    enum CodingKeys: String, CodingKey {
        case id, name, kind, status, version, tier, protocolUri, hardware
        case baseModels = "base_models"
    }

    public init(
        id: String,
        name: String,
        kind: String,
        status: ModelReadiness,
        version: String,
        tier: ModelTier,
        protocolUri: String? = nil,
        hardware: ModelHardwareTelemetry? = nil,
        baseModels: [String] = []
    ) {
        self.id = id
        self.name = name
        self.kind = kind
        self.status = status
        self.version = version
        self.tier = tier
        self.protocolUri = protocolUri
        self.hardware = hardware
        self.baseModels = baseModels
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(String.self, forKey: .id)
        self.name = try c.decode(String.self, forKey: .name)
        self.kind = try c.decode(String.self, forKey: .kind)
        self.status = try c.decode(ModelReadiness.self, forKey: .status)
        self.version = try c.decode(String.self, forKey: .version)
        self.tier = try c.decode(ModelTier.self, forKey: .tier)
        self.protocolUri = try c.decodeIfPresent(String.self, forKey: .protocolUri)
        self.hardware = try c.decodeIfPresent(ModelHardwareTelemetry.self, forKey: .hardware)
        self.baseModels = try c.decodeIfPresent([String].self, forKey: .baseModels) ?? []
    }

    /// Returns `true` when this model uses Eigna's NCM architecture (detected case-insensitively
    /// from `id`, `name`, `version`, `kind`, or hardware precision/quantization metadata).
    public var isNcmModel: Bool {
        func hasNcmToken(_ raw: String?) -> Bool {
            guard let raw else { return false }
            return raw.lowercased()
                .components(separatedBy: CharacterSet.alphanumerics.inverted)
                .contains("ncm")
        }
        return hasNcmToken(id)
            || hasNcmToken(name)
            || hasNcmToken(version)
            || hasNcmToken(kind)
            || hasNcmToken(hardware?.precision)
            || hasNcmToken(hardware?.quantization)
    }

    /// Returns explicit `baseModels` (or `hardware.baseModels`) when present, otherwise infers
    /// known base model names cleanly from `id`, `name`, and `version`.
    public var resolvedBaseModels: [String] {
        var out: [String] = []
        func appendUnique(_ raw: String) {
            let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { return }
            if !out.contains(where: { $0.caseInsensitiveCompare(trimmed) == .orderedSame }) {
                out.append(trimmed)
            }
        }
        for entry in baseModels { appendUnique(entry) }
        if out.isEmpty, let hwBases = hardware?.baseModels {
            for entry in hwBases { appendUnique(entry) }
        }
        if !out.isEmpty { return out }

        let haystack = [id, name, version]
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }
            .filter { !$0.isEmpty }
            .joined(separator: " ")
        let tokens = Set(haystack.components(separatedBy: CharacterSet.alphanumerics.inverted).filter { !$0.isEmpty })

        if haystack.contains("gemma4") || haystack.contains("gemma-4") || haystack.contains("gemma_4") {
            appendUnique("Gemma-4")
        } else if haystack.contains("gemma") {
            appendUnique("Gemma")
        }
        if haystack.contains("timesfm25") || haystack.contains("timesfm-2.5") || haystack.contains("timesfm_2_5") {
            appendUnique("TimesFM-2.5")
        } else if haystack.contains("timesfm") {
            appendUnique("TimesFM")
        }
        if haystack.contains("qwen4") || haystack.contains("qwen-4") || haystack.contains("qwen_4") {
            appendUnique("Qwen4-35B-A3B")
        } else if haystack.contains("qwen") {
            appendUnique("Qwen")
        }
        if haystack.contains("deepseek") { appendUnique("DeepSeek") }
        if tokens.contains("kimi") { appendUnique("Kimi") }
        if tokens.contains("ergo") { appendUnique("Ergo") }
        if tokens.contains("glm") || haystack.contains("glm-") || haystack.contains("glm4") { appendUnique("GLM") }
        if tokens.contains("muse") { appendUnique("Muse") }
        if haystack.contains("chronos") { appendUnique("Chronos-2") }
        if haystack.contains("mistral") { appendUnique("Mistral") }
        if haystack.contains("llama") { appendUnique("Llama") }
        if haystack.contains("nemotron") { appendUnique("Nemotron") }
        if tokens.contains("phi") { appendUnique("Phi") }
        return out
    }
}

public enum ReasoningEffort: String, Codable, CaseIterable, Sendable, Identifiable {
    case low
    case medium
    case high
    case xhigh

    public var id: String { rawValue }
    public var label: String {
        switch self {
        case .low: return "Low"
        case .medium: return "Medium"
        case .high: return "High"
        case .xhigh: return "Max"
        }
    }
}

public enum BotRuntimeMode: String, Codable, Sendable {
    case cloud
    case local
}

public struct BotProfile: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var name: String
    public var role: String
    public var status: String
    public var modelId: String
    public var systemPrompt: String
    public var runtimeMode: BotRuntimeMode
    public var cloudVMState: String
    public var isOrchestrator: Bool
    public var pinned: Bool
    public var unreadCount: Int
    public var voiceId: String
    public var reasoningEffort: ReasoningEffort
    public var autoApprovePermissions: Bool
    public var skills: [String]
    public var avatarSymbol: String
    public var parentBotId: String?
    public var remoteComputerId: String?
    public var remoteComputerName: String?
    public var remoteBotId: String?

    public var isRemoteComputerBot: Bool {
        guard let cid = remoteComputerId?.trimmingCharacters(in: .whitespacesAndNewlines) else {
            return false
        }
        return !cid.isEmpty
    }

    public var isSubBot: Bool {
        guard let parent = parentBotId?.trimmingCharacters(in: .whitespacesAndNewlines) else {
            return false
        }
        return !parent.isEmpty
    }

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case role
        case status
        case modelId
        case systemPrompt
        case runtimeMode
        case cloudVMState
        case isOrchestrator
        case pinned
        case unreadCount
        case voiceId
        case reasoningEffort
        case autoApprovePermissions
        case skills
        case avatarSymbol
        case parentBotId = "parent_bot_id"
        case remoteComputerId
        case remoteComputerName
        case remoteBotId
    }

    private enum AltCodingKeys: String, CodingKey {
        case parentBotId
        case model_id
        case system_prompt
        case runtime_mode
        case cloud_vm_state
        case is_orchestrator
        case voice_id
        case reasoning_effort
        case auto_approve_permissions
    }

    public init(
        id: String,
        name: String,
        role: String,
        status: String = "idle",
        modelId: String = "eigna-base",
        systemPrompt: String = "",
        runtimeMode: BotRuntimeMode = .cloud,
        cloudVMState: String = "awake",
        isOrchestrator: Bool = false,
        pinned: Bool = false,
        unreadCount: Int = 0,
        voiceId: String = "eigna-aria",
        reasoningEffort: ReasoningEffort = .medium,
        autoApprovePermissions: Bool = true,
        skills: [String] = [],
        avatarSymbol: String = "sparkles",
        parentBotId: String? = nil,
        remoteComputerId: String? = nil,
        remoteComputerName: String? = nil,
        remoteBotId: String? = nil
    ) {
        self.id = id
        self.name = name
        self.role = role
        self.status = status
        self.modelId = modelId
        self.systemPrompt = systemPrompt
        self.runtimeMode = runtimeMode
        self.cloudVMState = cloudVMState
        self.isOrchestrator = isOrchestrator
        self.pinned = pinned
        self.unreadCount = unreadCount
        self.voiceId = voiceId
        self.reasoningEffort = reasoningEffort
        self.autoApprovePermissions = autoApprovePermissions
        self.skills = skills
        self.avatarSymbol = avatarSymbol
        self.parentBotId = parentBotId
        self.remoteComputerId = remoteComputerId
        self.remoteComputerName = remoteComputerName
        self.remoteBotId = remoteBotId
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let alt = try decoder.container(keyedBy: AltCodingKeys.self)
        self.id = try c.decode(String.self, forKey: .id)
        self.name = try c.decode(String.self, forKey: .name)
        self.role = (try? c.decode(String.self, forKey: .role)) ?? ""
        self.status = (try? c.decode(String.self, forKey: .status)) ?? "idle"
        self.modelId = (try? c.decode(String.self, forKey: .modelId))
            ?? (try? alt.decode(String.self, forKey: .model_id))
            ?? "eigna-base"
        self.systemPrompt = (try? c.decode(String.self, forKey: .systemPrompt))
            ?? (try? alt.decode(String.self, forKey: .system_prompt))
            ?? ""
        self.runtimeMode = (try? c.decode(BotRuntimeMode.self, forKey: .runtimeMode))
            ?? (try? alt.decode(BotRuntimeMode.self, forKey: .runtime_mode))
            ?? .cloud
        self.cloudVMState = (try? c.decode(String.self, forKey: .cloudVMState))
            ?? (try? alt.decode(String.self, forKey: .cloud_vm_state))
            ?? "awake"
        self.isOrchestrator = (try? c.decode(Bool.self, forKey: .isOrchestrator))
            ?? (try? alt.decode(Bool.self, forKey: .is_orchestrator))
            ?? false
        self.pinned = (try? c.decode(Bool.self, forKey: .pinned)) ?? false
        self.unreadCount = (try? c.decode(Int.self, forKey: .unreadCount)) ?? 0
        self.voiceId = (try? c.decode(String.self, forKey: .voiceId))
            ?? (try? alt.decode(String.self, forKey: .voice_id))
            ?? "eigna-aria"
        self.reasoningEffort = (try? c.decode(ReasoningEffort.self, forKey: .reasoningEffort))
            ?? (try? alt.decode(ReasoningEffort.self, forKey: .reasoning_effort))
            ?? .medium
        self.autoApprovePermissions = (try? c.decode(Bool.self, forKey: .autoApprovePermissions))
            ?? (try? alt.decode(Bool.self, forKey: .auto_approve_permissions))
            ?? true
        self.skills = (try? c.decode([String].self, forKey: .skills)) ?? []
        self.avatarSymbol = (try? c.decode(String.self, forKey: .avatarSymbol)) ?? "sparkles"
        let rawParent = (try? c.decodeIfPresent(String.self, forKey: .parentBotId))
            ?? (try? alt.decodeIfPresent(String.self, forKey: .parentBotId))
        let trimmedParent = rawParent?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.parentBotId = (trimmedParent?.isEmpty == false) ? trimmedParent : nil
        self.remoteComputerId = try? c.decodeIfPresent(String.self, forKey: .remoteComputerId)
        self.remoteComputerName = try? c.decodeIfPresent(String.self, forKey: .remoteComputerName)
        self.remoteBotId = try? c.decodeIfPresent(String.self, forKey: .remoteBotId)
    }
}

public struct SanitizedTurnOutput: Equatable, Sendable {
    public let content: String
    public let reasoningContent: String?

    public init(content: String, reasoningContent: String?) {
        self.content = content
        self.reasoningContent = reasoningContent
    }
}

/// Extracts `<think>...</think>` and `<thinking>...</thinking>` blocks (including unclosed trailing
/// blocks) into collapsible reasoning and strips raw `[SPAWN_BOT: ...]`, `[ASK_BOT: ...]`,
/// `[CREATE_GROUP: ...]`, and `[CLOUD_EXEC: ...]` control directives from visible chat text.
public enum AssistantTurnSanitizer {
    private static let directiveTags = ["SPAWN_BOT", "ASK_BOT", "CREATE_GROUP", "CLOUD_EXEC"]

    public static func sanitize(
        rawContent: String,
        existingReasoning: String? = nil
    ) -> SanitizedTurnOutput {
        let (withoutThink, extractedThoughts) = extractThinkBlocks(rawContent)
        let withoutDirectives = stripBracketDirectives(withoutThink)
        let visible = normalizeWhitespace(withoutDirectives)

        var parts: [String] = []
        if let existing = existingReasoning?.trimmingCharacters(in: .whitespacesAndNewlines), !existing.isEmpty {
            parts.append(existing)
        }
        for thought in extractedThoughts {
            let clean = thought.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !clean.isEmpty else { continue }
            if !parts.contains(where: { $0 == clean || $0.contains(clean) }) {
                parts.append(clean)
            }
        }
        let merged = parts.isEmpty ? nil : parts.joined(separator: "\n\n")
        return SanitizedTurnOutput(content: visible, reasoningContent: merged)
    }

    private static func extractThinkBlocks(_ raw: String) -> (String, [String]) {
        var visible = ""
        var thoughts: [String] = []
        var cursor = raw.startIndex

        while cursor < raw.endIndex {
            let tail = raw[cursor...]
            let thinkRange = tail.range(of: "<think>", options: .caseInsensitive)
            let thinkingRange = tail.range(of: "<thinking>", options: .caseInsensitive)

            let chosen: (Range<String.Index>, String)? = {
                switch (thinkRange, thinkingRange) {
                case let (a?, b?):
                    return a.lowerBound <= b.lowerBound ? (a, "</think>") : (b, "</thinking>")
                case let (a?, nil):
                    return (a, "</think>")
                case let (nil, b?):
                    return (b, "</thinking>")
                case (nil, nil):
                    return nil
                }
            }()

            guard let (openRange, closeTag) = chosen else {
                visible.append(contentsOf: raw[cursor...])
                break
            }

            visible.append(contentsOf: raw[cursor..<openRange.lowerBound])
            let bodyStart = openRange.upperBound
            if let closeRange = raw[bodyStart...].range(of: closeTag, options: .caseInsensitive) {
                let inner = raw[bodyStart..<closeRange.lowerBound].trimmingCharacters(in: .whitespacesAndNewlines)
                if !inner.isEmpty {
                    thoughts.append(inner)
                }
                cursor = closeRange.upperBound
            } else {
                let inner = raw[bodyStart...].trimmingCharacters(in: .whitespacesAndNewlines)
                if !inner.isEmpty {
                    thoughts.append(inner)
                }
                cursor = raw.endIndex
            }
        }

        for stray in ["</think>", "</thinking>"] {
            while let range = visible.range(of: stray, options: .caseInsensitive) {
                visible.removeSubrange(range)
            }
        }
        return (visible, thoughts)
    }

    private static func stripBracketDirectives(_ text: String) -> String {
        var out = ""
        var cursor = text.startIndex

        while cursor < text.endIndex {
            var earliest: Range<String.Index>?
            for tag in directiveTags {
                let prefix = "[\(tag):"
                if let found = text[cursor...].range(of: prefix) {
                    if earliest == nil || found.lowerBound < earliest!.lowerBound {
                        earliest = found
                    }
                }
            }
            guard let startRange = earliest else {
                out.append(contentsOf: text[cursor...])
                break
            }
            out.append(contentsOf: text[cursor..<startRange.lowerBound])

            var idx = startRange.upperBound
            var depth = 1
            var inString = false
            var escaped = false
            var closedAt: String.Index?

            while idx < text.endIndex {
                let ch = text[idx]
                if inString {
                    if escaped {
                        escaped = false
                    } else if ch == "\\" {
                        escaped = true
                    } else if ch == "\"" {
                        inString = false
                    }
                } else {
                    if ch == "\"" {
                        inString = true
                    } else if ch == "[" {
                        depth += 1
                    } else if ch == "]" {
                        depth -= 1
                        if depth == 0 {
                            closedAt = idx
                            break
                        }
                    }
                }
                idx = text.index(after: idx)
            }

            if let endIdx = closedAt {
                cursor = text.index(after: endIdx)
            } else {
                cursor = text.endIndex
            }
        }
        return out
    }

    private static func normalizeWhitespace(_ text: String) -> String {
        let rawLines = text.components(separatedBy: "\n")
        var out: [String] = []
        var blankCount = 0
        for line in rawLines {
            let trimmedEnd = line.replacingOccurrences(of: "\\s+$", with: "", options: .regularExpression)
            if trimmedEnd.trimmingCharacters(in: .whitespaces).isEmpty {
                blankCount += 1
                if blankCount <= 1 && !out.isEmpty {
                    out.append("")
                }
            } else {
                blankCount = 0
                out.append(trimmedEnd)
            }
        }
        while out.last?.isEmpty == true {
            out.removeLast()
        }
        return out.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
    }
}

public struct BotGroup: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var name: String
    public var memberBotIds: [String]
    public var pinned: Bool
    public var unreadCount: Int

    public init(id: String, name: String, memberBotIds: [String], pinned: Bool = false, unreadCount: Int = 0) {
        self.id = id
        self.name = name
        self.memberBotIds = memberBotIds
        self.pinned = pinned
        self.unreadCount = unreadCount
    }
}

public struct ChatImageAttachment: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let dataUri: String
    public let mimeType: String

    public init(id: String = UUID().uuidString, dataUri: String, mimeType: String = "image/jpeg") {
        self.id = id
        self.dataUri = dataUri
        self.mimeType = mimeType
    }
}

public struct ChatMessage: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let role: String
    public var content: String
    public var reasoningContent: String?
    public let timestamp: String
    public var senderBotName: String?
    public var modelBadge: String?
    public var attachments: [ChatImageAttachment]
    public var isStreaming: Bool

    public init(
        id: String = UUID().uuidString,
        role: String,
        content: String,
        reasoningContent: String? = nil,
        timestamp: String = "Now",
        senderBotName: String? = nil,
        modelBadge: String? = nil,
        attachments: [ChatImageAttachment] = [],
        isStreaming: Bool = false
    ) {
        self.id = id
        self.role = role
        self.content = content
        self.reasoningContent = reasoningContent
        self.timestamp = timestamp
        self.senderBotName = senderBotName
        self.modelBadge = modelBadge
        self.attachments = attachments
        self.isStreaming = isStreaming
    }
}

// MARK: - Bot Sync (`/v1/bots/sync`)

public struct BotSyncEnvelope: Codable, Equatable, Sendable {
    public let exists: Bool
    public let revision: Int
    public let schemaVersion: String?
    public let ciphertextB64: String?
    public let updatedByDeviceId: String?
    public let updatedAt: String?

    enum CodingKeys: String, CodingKey {
        case exists
        case revision
        case schemaVersion = "schema_version"
        case ciphertextB64 = "ciphertext_b64"
        case updatedByDeviceId = "updated_by_device_id"
        case updatedAt = "updated_at"
    }
}

public struct BotSyncPutResponse: Codable, Equatable, Sendable {
    public let revision: Int
    public let schemaVersion: String?
    public let updatedAt: String?

    enum CodingKeys: String, CodingKey {
        case revision
        case schemaVersion = "schema_version"
        case updatedAt = "updated_at"
    }
}

// MARK: - 24/7 Cloud Routines (B19)

public struct BotRoutine: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let botId: String
    public let botName: String
    public let groupId: String?
    public let title: String
    public let instruction: String
    public let cron: String?
    public let intervalMinutes: Int?
    public let timezone: String
    public var enabled: Bool
    public var runWhenOffline: Bool
    public let model: String
    public let targetVmId: String?
    public let lastRunAt: String?
    public let lastRunStatus: String?
    public let lastOutputPreview: String?
    public let nextRunAt: String?
    public let updatedAt: String

    enum CodingKeys: String, CodingKey {
        case id
        case botId = "bot_id"
        case botName = "bot_name"
        case groupId = "group_id"
        case title
        case instruction
        case cron
        case intervalMinutes = "interval_minutes"
        case timezone
        case enabled
        case runWhenOffline = "run_when_offline"
        case model
        case targetVmId = "target_vm_id"
        case lastRunAt = "last_run_at"
        case lastRunStatus = "last_run_status"
        case lastOutputPreview = "last_output_preview"
        case nextRunAt = "next_run_at"
        case updatedAt = "updated_at"
    }

    public var cadenceLabel: String {
        if let cron = cron?.trimmingCharacters(in: .whitespaces), !cron.isEmpty {
            switch cron {
            case "*/15 * * * *": return "Every 15m"
            case "*/30 * * * *": return "Every 30m"
            case "0 * * * *": return "Hourly"
            case "0 9 * * *": return "Daily 9:00"
            case "30 8 * * 1-5": return "Weekdays 8:30"
            case "0 9 * * 1-5": return "Weekdays 9:00"
            default: return cron
            }
        }
        if let mins = intervalMinutes {
            return "Every \(mins)m"
        }
        return "Scheduled"
    }
}

public struct UpsertBotRoutinePayload: Codable, Equatable, Sendable {
    public let botId: String
    public let botName: String?
    public let groupId: String?
    public let title: String
    public let instruction: String
    public let cron: String?
    public let intervalMinutes: Int?
    public let timezone: String
    public let enabled: Bool
    public let runWhenOffline: Bool
    public let model: String

    enum CodingKeys: String, CodingKey {
        case botId = "bot_id"
        case botName = "bot_name"
        case groupId = "group_id"
        case title
        case instruction
        case cron
        case intervalMinutes = "interval_minutes"
        case timezone
        case enabled
        case runWhenOffline = "run_when_offline"
        case model
    }
}

public struct BotRoutineRun: Codable, Equatable, Identifiable, Sendable {
    public var id: String { runId }
    public let runId: String
    public let routineId: String
    public let botId: String
    public let botName: String
    public let groupId: String?
    public let title: String
    public let trigger: String
    public let status: String
    public let model: String
    public let output: String
    public let outputPreview: String
    public let errorCode: String?
    public let durationMs: Int
    public let ranAt: String

    enum CodingKeys: String, CodingKey {
        case runId = "run_id"
        case routineId = "routine_id"
        case botId = "bot_id"
        case botName = "bot_name"
        case groupId = "group_id"
        case title
        case trigger
        case status
        case model
        case output
        case outputPreview = "output_preview"
        case errorCode = "error_code"
        case durationMs = "duration_ms"
        case ranAt = "ran_at"
    }
}

public struct ListBotRoutinesResponse: Codable, Equatable, Sendable {
    public let object: String?
    public let data: [BotRoutine]
}

public struct ListBotRoutineRunsResponse: Codable, Equatable, Sendable {
    public let object: String?
    public let data: [BotRoutineRun]
}

public struct DeleteBotRoutineResponse: Codable, Equatable, Sendable {
    public let deleted: Bool
    public let id: String
}

// MARK: - Cloud VMs

public struct CloudVMView: Codable, Equatable, Identifiable, Sendable {
    public var id: String { vmId }
    public let vmId: String
    public let botId: String
    public let region: String
    public let runtime: String
    public let powerState: String
    public let idleAutoPauseSecs: Int?
    public let lastActivityAt: String?

    enum CodingKeys: String, CodingKey {
        case vmId = "vm_id"
        case botId = "bot_id"
        case region
        case runtime
        case powerState = "power_state"
        case idleAutoPauseSecs = "idle_auto_pause_secs"
        case lastActivityAt = "last_activity_at"
    }

    public var isAwake: Bool {
        powerState == "awake" || powerState == "provisioning"
    }
}

public struct CloudVMScreenSnapshot: Codable, Equatable, Sendable {
    public let imageB64: String
    public let width: Int
    public let height: Int
    public let url: String
    public let title: String
    public let hasBrowser: Bool
    public let hasTerminal: Bool
    public let cwd: String
    public let vm: CloudVMView

    enum CodingKeys: String, CodingKey {
        case imageB64 = "image_b64"
        case width
        case height
        case url
        case title
        case hasBrowser = "has_browser"
        case hasTerminal = "has_terminal"
        case cwd
        case vm
    }
}

public struct CloudVMInputPayload: Codable, Equatable, Sendable {
    public let action: String
    public var url: String?
    public var x: Int?
    public var y: Int?
    public var button: Int?
    public var text: String?
    public var key: String?
    public var deltaY: Int?

    enum CodingKeys: String, CodingKey {
        case action
        case url
        case x
        case y
        case button
        case text
        case key
        case deltaY = "delta_y"
    }
}

public struct CloudVMTerminalResult: Codable, Equatable, Sendable {
    public let stdout: String
    public let stderr: String
    public let exitCode: Int
    public let cwd: String
    public let durationMs: Int

    enum CodingKeys: String, CodingKey {
        case stdout
        case stderr
        case exitCode = "exit_code"
        case cwd
        case durationMs = "duration_ms"
    }
}

public struct CloudVMExecResult: Codable, Equatable, Sendable {
    public let exitCode: Int
    public let stdout: String
    public let stderr: String
    public let durationMs: Int

    enum CodingKeys: String, CodingKey {
        case exitCode = "exit_code"
        case stdout
        case stderr
        case durationMs = "duration_ms"
    }
}

public struct CloudVMFileEntry: Codable, Equatable, Identifiable, Sendable {
    public var id: String { name }
    public let name: String
    public let isDir: Bool
    public let size: Int

    enum CodingKeys: String, CodingKey {
        case name
        case isDir = "is_dir"
        case size
    }
}

public struct CloudVMFilesResult: Codable, Equatable, Sendable {
    public let path: String
    public let entries: [CloudVMFileEntry]
}

// MARK: - Native QR Channel Pairing (`/v1/cloud-vms/{bot_id}/channels/*`)

public struct ChannelPairingRequest: Codable, Equatable, Identifiable, Sendable {
    public var id: String { "\(code)-\(senderId)" }
    public let code: String
    public let senderId: String
    public let senderLabel: String
    public let requestedAt: String

    enum CodingKeys: String, CodingKey {
        case code
        case senderId = "sender_id"
        case senderLabel = "sender_label"
        case requestedAt = "requested_at"
    }

    public init(code: String, senderId: String, senderLabel: String, requestedAt: String = "") {
        self.code = code
        self.senderId = senderId
        self.senderLabel = senderLabel
        self.requestedAt = requestedAt
    }
}

public struct ChannelState: Codable, Equatable, Identifiable, Sendable {
    public var id: String { channel }
    public let channel: String
    public let status: String
    public let qr: String?
    public let qrVersion: Int
    public let linkedIdentity: String?
    public let dmPolicy: String
    public let allowFrom: [String]
    public let pairingRequests: [ChannelPairingRequest]
    public let lastError: String?
    public let updatedAt: String

    enum CodingKeys: String, CodingKey {
        case channel
        case status
        case qr
        case qrVersion = "qr_version"
        case linkedIdentity = "linked_identity"
        case dmPolicy = "dm_policy"
        case allowFrom = "allow_from"
        case pairingRequests = "pairing_requests"
        case lastError = "last_error"
        case updatedAt = "updated_at"
    }

    public init(
        channel: String,
        status: String = "disconnected",
        qr: String? = nil,
        qrVersion: Int = 0,
        linkedIdentity: String? = nil,
        dmPolicy: String = "pairing",
        allowFrom: [String] = [],
        pairingRequests: [ChannelPairingRequest] = [],
        lastError: String? = nil,
        updatedAt: String = ""
    ) {
        self.channel = channel
        self.status = status
        self.qr = qr
        self.qrVersion = qrVersion
        self.linkedIdentity = linkedIdentity
        self.dmPolicy = dmPolicy
        self.allowFrom = allowFrom
        self.pairingRequests = pairingRequests
        self.lastError = lastError
        self.updatedAt = updatedAt
    }
}

public struct CloudVMChannelsResponse: Codable, Equatable, Sendable {
    public let botId: String
    public let channels: [ChannelState]

    enum CodingKeys: String, CodingKey {
        case botId = "bot_id"
        case channels
    }
}

public struct StartChannelPairRequest: Codable, Equatable, Sendable {
    public let forceRefresh: Bool
    public let deviceName: String

    enum CodingKeys: String, CodingKey {
        case forceRefresh = "force_refresh"
        case deviceName = "device_name"
    }

    public init(forceRefresh: Bool, deviceName: String) {
        self.forceRefresh = forceRefresh
        self.deviceName = deviceName
    }
}

public struct ChannelActionRequest: Codable, Equatable, Sendable {
    public let action: String
    public let code: String?
    public let dmPolicy: String?
    public let allowFrom: [String]?

    enum CodingKeys: String, CodingKey {
        case action
        case code
        case dmPolicy = "dm_policy"
        case allowFrom = "allow_from"
    }

    public init(
        action: String,
        code: String? = nil,
        dmPolicy: String? = nil,
        allowFrom: [String]? = nil
    ) {
        self.action = action
        self.code = code
        self.dmPolicy = dmPolicy
        self.allowFrom = allowFrom
    }
}

// MARK: - Plugins, OAuth (B17/B19) & MCP

public struct PluginOAuthProviderInfo: Codable, Equatable, Identifiable, Sendable {
    public var id: String { slug }
    public let slug: String
    public let name: String
    public let configured: Bool
    public let callbackUrl: String
    public let scopes: [String]

    enum CodingKeys: String, CodingKey {
        case slug
        case name
        case configured
        case callbackUrl = "callback_url"
        case scopes
    }
}

public struct PluginOAuthStartResponse: Codable, Equatable, Sendable {
    public let authorizeUrl: String
    public let state: String
    public let expiresInSecs: Int

    enum CodingKeys: String, CodingKey {
        case authorizeUrl = "authorize_url"
        case state
        case expiresInSecs = "expires_in_secs"
    }
}

public struct PluginOAuthExchangeResponse: Codable, Equatable, Sendable {
    public let provider: String
    public let accessToken: String
    public let refreshToken: String?
    public let expiresInSecs: Int?
    public let scope: String?
    public let accountLabel: String
    public let accountEmail: String?

    enum CodingKeys: String, CodingKey {
        case provider
        case accessToken = "access_token"
        case refreshToken = "refresh_token"
        case expiresInSecs = "expires_in_secs"
        case scope
        case accountLabel = "account_label"
        case accountEmail = "account_email"
    }
}

public struct PluginOAuthRefreshResponse: Codable, Equatable, Sendable {
    public let accessToken: String
    public let refreshToken: String?
    public let expiresInSecs: Int?
    public let scope: String?
    public let accountEmail: String?
    public let accountLabel: String?

    enum CodingKeys: String, CodingKey {
        case accessToken = "access_token"
        case refreshToken = "refresh_token"
        case expiresInSecs = "expires_in_secs"
        case scope
        case accountEmail = "account_email"
        case accountLabel = "account_label"
    }
}

public enum ParsedPluginOAuthCallback: Equatable, Sendable {
    case handoff(handoffCode: String, provider: String, account: String?)
    case error(error: String, provider: String?)
}

public enum PluginCategory: String, Codable, CaseIterable, Sendable, Identifiable {
    case oauth = "1-Click OAuth"
    case messaging = "Messaging"
    case social = "Social & Creative"
    case finance = "Finance & Trading"
    case secrets = "Secrets"

    public var id: String { rawValue }
}

public struct ConnectedPluginAccount: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let providerSlug: String
    public let label: String
    public let email: String?
    public let connectedAt: String

    public init(
        id: String = UUID().uuidString,
        providerSlug: String,
        label: String,
        email: String? = nil,
        connectedAt: String = "Connected"
    ) {
        self.id = id
        self.providerSlug = providerSlug
        self.label = label
        self.email = email
        self.connectedAt = connectedAt
    }
}

public struct PluginDescriptor: Identifiable, Equatable, Sendable {
    public var id: String { slug }
    public let slug: String
    public let name: String
    public let subtitle: String
    public let category: PluginCategory
    public let icon: String
    public let supportsOAuth: Bool
    public let supportsMultiAccount: Bool
    public let requiresHumanApproval: Bool
    public let pairingChannel: String?
}

public struct MCPToolDescriptor: Codable, Equatable, Identifiable, Sendable {
    public var id: String { name }
    public let name: String
    public let description: String
    public let destructiveHint: Bool

    public init(name: String, description: String = "", destructiveHint: Bool = false) {
        self.name = name
        self.description = description
        self.destructiveHint = destructiveHint
    }
}

public struct CustomMCPServer: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var name: String
    public var endpointUrl: String
    public var enabled: Bool
    public var tools: [MCPToolDescriptor]
    public var status: String

    public init(
        id: String = UUID().uuidString,
        name: String,
        endpointUrl: String,
        enabled: Bool = true,
        tools: [MCPToolDescriptor] = [],
        status: String = "Ready"
    ) {
        self.id = id
        self.name = name
        self.endpointUrl = endpointUrl
        self.enabled = enabled
        self.tools = tools
        self.status = status
    }
}

public struct MCPPreset: Identifiable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let subtitle: String
    public let endpointUrl: String
    public let icon: String

    public static let builtIn: [MCPPreset] = [
        MCPPreset(
            id: "whatsapp-mcp",
            name: "WhatsApp Business Tools MCP",
            subtitle: "Templates, thread search, and gated sends",
            endpointUrl: "https://mcp.eigna.ai/whatsapp/mcp",
            icon: "message.badge.filled.fill"
        ),
        MCPPreset(
            id: "eigna-hq-mcp",
            name: "Eigna HQ MCP",
            subtitle: "Organization policies, specialists, and models",
            endpointUrl: "https://api.eigna.ai/v1/mcp",
            icon: "building.2"
        ),
        MCPPreset(
            id: "edel-markets",
            name: "Edel Markets",
            subtitle: "Spot, Perps, Swaps / RFQ, calibrated forecasts, risk checks, and gated trade actions.",
            endpointUrl: "https://mcp.edel-api.xyz/mcp",
            icon: "chart.xyaxis.line"
        ),
        MCPPreset(
            id: "1password-connect",
            name: "1Password Connect",
            subtitle: "Metadata-only vault lookup via op:// pointers",
            endpointUrl: "http://127.0.0.1:8080/mcp",
            icon: "key.viewfinder"
        ),
        MCPPreset(
            id: "figma-mcp",
            name: "Figma MCP",
            subtitle: "Design context, components, tokens, and frame screenshots",
            endpointUrl: "https://mcp.figma.com/mcp",
            icon: "paintbrush.pointed.fill"
        ),
    ]
}

// MARK: - Approvals ("Needs You")

public enum ApprovalDecision: String, Codable, Sendable {
    case pending
    case approved
    case denied
}

public struct ApprovalItem: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let botId: String
    public let botName: String
    public let channel: String
    public let title: String
    public let recipientOrTarget: String
    public let payloadPreview: String
    public let riskNote: String
    public let createdAt: String
    public var decision: ApprovalDecision

    public init(
        id: String,
        botId: String,
        botName: String,
        channel: String,
        title: String,
        recipientOrTarget: String,
        payloadPreview: String,
        riskNote: String,
        createdAt: String,
        decision: ApprovalDecision = .pending
    ) {
        self.id = id
        self.botId = botId
        self.botName = botName
        self.channel = channel
        self.title = title
        self.recipientOrTarget = recipientOrTarget
        self.payloadPreview = payloadPreview
        self.riskNote = riskNote
        self.createdAt = createdAt
        self.decision = decision
    }
}

// MARK: - Voice (`kata-voice-duplex-v1`)

public struct BotVoiceProfile: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let origin: String
    public let language: String
    public let description: String

    public static let builtIn: [BotVoiceProfile] = [
        BotVoiceProfile(
            id: "eigna-aria",
            name: "Aria",
            origin: "builtin",
            language: "Multilingual",
            description: "Warm, articulate studio voice"
        ),
        BotVoiceProfile(
            id: "eigna-atlas",
            name: "Atlas",
            origin: "builtin",
            language: "Multilingual",
            description: "Calm, grounded studio baritone"
        ),
    ]
}

public struct BotSpeechResponse: Codable, Equatable, Sendable {
    public let audioB64: String
    public let mimeType: String
    public let voiceId: String

    enum CodingKeys: String, CodingKey {
        case audioB64 = "audio_b64"
        case mimeType = "mime_type"
        case voiceId = "voice_id"
    }
}

public struct DuplexVoiceTurnResponse: Codable, Equatable, Sendable {
    public let text: String
    public let audioB64: String
    public let mimeType: String
    public let voiceId: String
    public let model: String

    enum CodingKeys: String, CodingKey {
        case text
        case audioB64 = "audio_b64"
        case mimeType = "mime_type"
        case voiceId = "voice_id"
        case model
    }
}

// MARK: - Org Theme State

public struct OrgThemeState: Codable, Equatable, Sendable {
    public let orgId: String
    public let theme: BrandThemePalette?

    enum CodingKeys: String, CodingKey {
        case orgId = "org_id"
        case theme
    }
}

// MARK: - Flexible JSON Value Helper

public enum AnyCodableValue: Codable, Equatable, Sendable {
    case string(String)
    case int(Int)
    case double(Double)
    case bool(Bool)
    case object([String: AnyCodableValue])
    case array([AnyCodableValue])
    case null

    public var stringValue: String? {
        if case .string(let s) = self { return s }
        return nil
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .null
        } else if let b = try? container.decode(Bool.self) {
            self = .bool(b)
        } else if let i = try? container.decode(Int.self) {
            self = .int(i)
        } else if let d = try? container.decode(Double.self) {
            self = .double(d)
        } else if let s = try? container.decode(String.self) {
            self = .string(s)
        } else if let arr = try? container.decode([AnyCodableValue].self) {
            self = .array(arr)
        } else if let obj = try? container.decode([String: AnyCodableValue].self) {
            self = .object(obj)
        } else {
            self = .null
        }
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .string(let s): try container.encode(s)
        case .int(let i): try container.encode(i)
        case .double(let d): try container.encode(d)
        case .bool(let b): try container.encode(b)
        case .object(let o): try container.encode(o)
        case .array(let a): try container.encode(a)
        case .null: try container.encodeNil()
        }
    }
}

// MARK: - Inline Candle Bars & Interactive Change-Request Canvas (v0.21.0)

public struct CandleBar: Codable, Equatable, Sendable {
    public let label: String
    public let open: Double
    public let high: Double
    public let low: Double
    public let close: Double
    public let volume: Double?

    public var isBullish: Bool { close >= open }

    public init(
        label: String,
        open: Double,
        high: Double,
        low: Double,
        close: Double,
        volume: Double? = nil
    ) {
        self.label = label
        self.open = open
        self.high = max(high, max(open, close))
        self.low = min(low, min(open, close))
        self.close = close
        self.volume = volume
    }
}

public struct CandleChartSpec: Codable, Equatable, Sendable {
    public static let defaultSpreadGuardMinPct: Double = 1.0
    public static let defaultSpreadGuardMaxPct: Double = 5.0

    public let symbol: String
    public let timeframe: String
    public let candles: [CandleBar]
    public let bid: Double?
    public let ask: Double?
    public let midRef: Double?
    public let spreadPct: Double?
    public let skewBps: Double?
    public let forecastP10: Double?
    public let forecastP50: Double?
    public let forecastP90: Double?
    public let spreadGuardMinPct: Double?
    public let spreadGuardMaxPct: Double?
    public let title: String?

    public var displayTitle: String {
        if let t = title?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty {
            return t
        }
        return "\(symbol) · \(timeframe)"
    }

    public var firstOpen: Double { candles.first?.open ?? 0 }
    public var lastClose: Double { candles.last?.close ?? 0 }

    public var changePct: Double? {
        guard abs(firstOpen) > 1e-12 else { return nil }
        let pct = ((lastClose - firstOpen) / firstOpen) * 100.0
        return pct.isFinite ? pct : nil
    }

    public var effectiveMid: Double {
        if let m = midRef, m.isFinite, m > 0 { return m }
        if let b = bid, let a = ask, b.isFinite, a.isFinite, b > 0, a > 0 {
            return (b + a) * 0.5
        }
        return lastClose
    }

    public var effectiveSpreadPct: Double? {
        if let sp = spreadPct, sp.isFinite, sp >= 0 { return sp }
        if let b = bid, let a = ask, b.isFinite, a.isFinite, b > 0, a >= b {
            let mid = effectiveMid
            if mid > 1e-12 { return ((a - b) / mid) * 100.0 }
        }
        return nil
    }

    public var guardMinPct: Double {
        if let v = spreadGuardMinPct, v.isFinite, v >= 0 { return v }
        return Self.defaultSpreadGuardMinPct
    }

    public var guardMaxPct: Double {
        let minVal = guardMinPct
        if let v = spreadGuardMaxPct, v.isFinite, v >= minVal { return v }
        return max(Self.defaultSpreadGuardMaxPct, minVal)
    }

    public var isWithinSpreadGuard: Bool? {
        guard let sp = effectiveSpreadPct else { return nil }
        return sp >= guardMinPct && sp <= guardMaxPct
    }

    public var hasForecast: Bool {
        forecastP10 != nil || forecastP50 != nil || forecastP90 != nil
    }

    public var hasBidAsk: Bool {
        bid != nil || ask != nil
    }

    public func priceBounds(showBidAsk: Bool, showForecast: Bool) -> (min: Double, max: Double) {
        var lo = Double.infinity
        var hi = -Double.infinity
        for bar in candles {
            lo = min(lo, bar.low)
            hi = max(hi, bar.high)
        }
        if showBidAsk {
            for val in [bid, ask, midRef].compactMap({ $0 }) {
                lo = min(lo, val)
                hi = max(hi, val)
            }
        }
        if showForecast {
            for val in [forecastP10, forecastP50, forecastP90].compactMap({ $0 }) {
                lo = min(lo, val)
                hi = max(hi, val)
            }
        }
        guard lo.isFinite, hi.isFinite else { return (0, 1) }
        let span = abs(hi - lo)
        let pad = span < 1e-9 ? max(abs(hi) * 0.02, 0.5) : span * 0.08
        return (lo - pad, hi + pad)
    }
}

public enum CanvasArtifact: Equatable, Sendable, Identifiable {
    case candles(CandleChartSpec)
    case document(title: String, language: String?, body: String)

    public var id: String {
        switch self {
        case .candles(let spec):
            return "candles:\(spec.symbol):\(spec.timeframe):\(spec.candles.count):\(spec.lastClose)"
        case .document(let title, let lang, let body):
            return "doc:\(title):\(lang ?? ""):\(body.count)"
        }
    }

    public var title: String {
        switch self {
        case .candles(let spec): return spec.displayTitle
        case .document(let title, _, _): return title
        }
    }

    public var isCandles: Bool {
        if case .candles = self { return true }
        return false
    }
}

public struct ExtractedChatArtifacts: Equatable, Sendable {
    public let displayText: String
    public let candles: [CandleChartSpec]
    public let documents: [CanvasArtifact]

    public var primaryArtifact: CanvasArtifact? {
        if let last = candles.last { return .candles(last) }
        return documents.first
    }
}

public enum CanvasArtifactParser {
    public static func formatPrice(_ value: Double) -> String {
        guard value.isFinite else { return "0.00" }
        let a = abs(value)
        if a >= 1000.0 { return String(format: "%.1f", value) }
        if a >= 1.0 || a == 0.0 { return String(format: "%.2f", value) }
        if a >= 0.01 { return String(format: "%.4f", value) }
        return String(format: "%.6f", value)
    }

    private static func finiteDouble(_ value: Any?) -> Double? {
        if let num = value as? NSNumber {
            // Avoid treating JSON booleans as 0/1
            if CFGetTypeID(num) == CFBooleanGetTypeID() { return nil }
            let d = num.doubleValue
            return d.isFinite ? d : nil
        }
        if let str = value as? String,
           let d = Double(str.trimmingCharacters(in: .whitespacesAndNewlines)),
           d.isFinite {
            return d
        }
        return nil
    }

    private static func optDouble(_ dict: [String: Any], _ keys: [String]) -> Double? {
        for key in keys {
            if let v = finiteDouble(dict[key]) { return v }
        }
        return nil
    }

    private static func optString(_ dict: [String: Any], _ keys: [String]) -> String? {
        for key in keys {
            if let s = dict[key] as? String {
                let trimmed = s.trimmingCharacters(in: .whitespacesAndNewlines)
                if !trimmed.isEmpty { return trimmed }
            } else if let num = dict[key] as? NSNumber, CFGetTypeID(num) != CFBooleanGetTypeID() {
                return num.stringValue
            }
        }
        return nil
    }

    private static func parseCandle(_ raw: Any, index: Int) -> CandleBar? {
        if let dict = raw as? [String: Any] {
            guard let o = optDouble(dict, ["o", "open"]),
                  let h = optDouble(dict, ["h", "high"]),
                  let l = optDouble(dict, ["l", "low"]),
                  let c = optDouble(dict, ["c", "close"]) else {
                return nil
            }
            let vol = optDouble(dict, ["v", "vol", "volume"]).flatMap { $0 >= 0 ? $0 : nil }
            let label = optString(dict, ["t", "time", "timestamp", "label", "date"]) ?? "#\(index + 1)"
            return CandleBar(label: label, open: o, high: h, low: l, close: c, volume: vol)
        }
        if let arr = raw as? [Any], arr.count >= 5 {
            let label: String
            if let s = arr[0] as? String, !s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                label = s.trimmingCharacters(in: .whitespacesAndNewlines)
            } else if let num = arr[0] as? NSNumber, CFGetTypeID(num) != CFBooleanGetTypeID() {
                label = num.stringValue
            } else {
                label = "#\(index + 1)"
            }
            guard let o = finiteDouble(arr[1]),
                  let h = finiteDouble(arr[2]),
                  let l = finiteDouble(arr[3]),
                  let c = finiteDouble(arr[4]) else {
                return nil
            }
            let vol = arr.count > 5 ? finiteDouble(arr[5]).flatMap { $0 >= 0 ? $0 : nil } : nil
            return CandleBar(label: label, open: o, high: h, low: l, close: c, volume: vol)
        }
        return nil
    }

    public static func parseCandleChartJSON(_ raw: String) -> CandleChartSpec? {
        guard let data = raw.trimmingCharacters(in: .whitespacesAndNewlines).data(using: .utf8),
              let obj = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let arr = (obj["candles"] ?? obj["ohlcv"] ?? obj["bars"]) as? [Any],
              arr.count >= 2 else {
            return nil
        }
        var bars: [CandleBar] = []
        bars.reserveCapacity(arr.count)
        for (idx, item) in arr.enumerated() {
            guard let bar = parseCandle(item, index: idx) else { return nil }
            bars.append(bar)
        }
        guard bars.count >= 2 else { return nil }

        let symbol = optString(obj, ["symbol", "ticker", "pair", "market", "asset"]) ?? "MARKET"
        let timeframe = optString(obj, ["timeframe", "tf", "interval"]) ?? "15m"
        let nestedForecast = obj["forecast"] as? [String: Any]
        let p10 = optDouble(obj, ["forecast_p10", "forecastP10", "p10"])
            ?? nestedForecast.flatMap { optDouble($0, ["p10", "low"]) }
        let p50 = optDouble(obj, ["forecast_p50", "forecastP50", "p50"])
            ?? nestedForecast.flatMap { optDouble($0, ["p50", "mid", "median"]) }
        let p90 = optDouble(obj, ["forecast_p90", "forecastP90", "p90"])
            ?? nestedForecast.flatMap { optDouble($0, ["p90", "high"]) }
        let guardMin = optDouble(obj, ["spread_guard_min_pct", "spreadGuardMinPct"]).flatMap { $0 >= 0 ? $0 : nil }
            ?? CandleChartSpec.defaultSpreadGuardMinPct
        let guardMax = optDouble(obj, ["spread_guard_max_pct", "spreadGuardMaxPct"]).flatMap { $0 >= 0 ? $0 : nil }
            ?? CandleChartSpec.defaultSpreadGuardMaxPct

        return CandleChartSpec(
            symbol: symbol,
            timeframe: timeframe,
            candles: bars,
            bid: optDouble(obj, ["bid"]),
            ask: optDouble(obj, ["ask"]),
            midRef: optDouble(obj, ["mid_ref", "midRef", "mid"]),
            spreadPct: optDouble(obj, ["spread_pct", "spreadPct", "spread"]),
            skewBps: optDouble(obj, ["skew_bps", "skewBps", "skew"]),
            forecastP10: p10,
            forecastP50: p50,
            forecastP90: p90,
            spreadGuardMinPct: guardMin,
            spreadGuardMaxPct: guardMax,
            title: optString(obj, ["title", "name"])
        )
    }

    private static func parseFenceHeader(_ rawInfo: String) -> (String, String?) {
        let trimmed = rawInfo.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return ("", nil) }
        if let colonIdx = trimmed.firstIndex(of: ":") {
            let lang = trimmed[..<colonIdx].trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let title = trimmed[trimmed.index(after: colonIdx)...]
                .trimmingCharacters(in: .whitespacesAndNewlines)
                .trimmingCharacters(in: CharacterSet(charactersIn: "\""))
            return (lang, title.isEmpty ? nil : title)
        }
        let parts = trimmed.split(maxSplits: 1, whereSeparator: { $0.isWhitespace })
        let lang = parts.first.map { String($0).lowercased() } ?? ""
        let rest = parts.count > 1 ? String(parts[1]).trimmingCharacters(in: .whitespacesAndNewlines) : ""
        if rest.hasPrefix("title=") {
            let clean = String(rest.dropFirst(6)).trimmingCharacters(in: CharacterSet(charactersIn: "\" "))
            return (lang, clean.isEmpty ? nil : clean)
        }
        let clean = rest.trimmingCharacters(in: CharacterSet(charactersIn: "\""))
        return (lang, clean.isEmpty ? nil : clean)
    }

    private static func inferDocumentTitle(lang: String, customTitle: String?, body: String) -> String {
        if let t = customTitle?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty {
            return t
        }
        if lang == "json",
           let data = body.data(using: .utf8),
           let obj = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] {
            if let t = optString(obj, ["title", "name", "strategy", "symbol"]) {
                return "\(t) (JSON)"
            }
            if obj["spread_pct"] != nil || obj["bid"] != nil || obj["skew_bps"] != nil {
                return "Quoting Policy (JSON)"
            }
            return "JSON Config"
        }
        for line in body.components(separatedBy: .newlines).prefix(3) {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.hasPrefix("# ") {
                let h = String(trimmed.dropFirst(2)).trimmingCharacters(in: .whitespaces)
                if !h.isEmpty { return h }
            }
        }
        switch lang {
        case "canvas", "md", "markdown": return "Canvas Draft"
        case "rs", "rust": return "Rust Snippet"
        case "swift": return "Swift Snippet"
        case "ts", "tsx", "typescript": return "TypeScript Snippet"
        case "py", "python": return "Python Script"
        case "sql": return "SQL Query"
        case "yaml", "yml": return "YAML Config"
        case "": return "Canvas Block"
        default: return "\(lang.uppercased()) Block"
        }
    }

    private static func extractRawCandleJSONObjects(_ text: String, candles: inout [CandleChartSpec]) -> String {
        guard text.contains("{"),
              text.contains("\"candles\"") || text.contains("\"ohlcv\"") || text.contains("\"bars\"") else {
            return text
        }
        let chars = Array(text)
        var out = ""
        var cursor = 0
        var i = 0
        while i < chars.count {
            if chars[i] == "{" {
                var depth = 0
                var inStr = false
                var escaped = false
                var endIdx: Int?
                var j = i
                while j < chars.count {
                    let ch = chars[j]
                    if inStr {
                        if escaped {
                            escaped = false
                        } else if ch == "\\" {
                            escaped = true
                        } else if ch == "\"" {
                            inStr = false
                        }
                    } else {
                        if ch == "\"" {
                            inStr = true
                        } else if ch == "{" {
                            depth += 1
                        } else if ch == "}" {
                            depth = max(0, depth - 1)
                            if depth == 0 {
                                endIdx = j + 1
                                break
                            }
                        }
                    }
                    j += 1
                }
                if let end = endIdx {
                    let candidate = String(chars[i..<end])
                    if let spec = parseCandleChartJSON(candidate) {
                        out += String(chars[cursor..<i])
                        candles.append(spec)
                        cursor = end
                        i = end
                        continue
                    }
                }
            }
            i += 1
        }
        out += String(chars[cursor..<chars.count])
        return out
    }

    public static func extract(from content: String) -> ExtractedChatArtifacts {
        var candles: [CandleChartSpec] = []
        var documents: [CanvasArtifact] = []
        var proseSegments: [String] = []
        var currentProse = ""

        var inFence = false
        var fenceLang = ""
        var fenceTitle: String?
        var fenceOpenLine = ""
        var fenceBody = ""

        for line in content.components(separatedBy: .newlines) {
            let trimmed = line.drop(while: { $0 == " " || $0 == "\t" })
            if !inFence {
                if trimmed.hasPrefix("```") {
                    if !currentProse.isEmpty {
                        proseSegments.append(extractRawCandleJSONObjects(currentProse, candles: &candles))
                        currentProse = ""
                    }
                    let info = String(trimmed.dropFirst(3))
                    let (lang, title) = parseFenceHeader(info)
                    fenceLang = lang
                    fenceTitle = title
                    fenceOpenLine = line
                    fenceBody = ""
                    inFence = true
                    continue
                }
                if !currentProse.isEmpty { currentProse += "\n" }
                currentProse += line
            } else if trimmed.hasPrefix("```") {
                let bodyTrimmed = fenceBody.trimmingCharacters(in: .whitespacesAndNewlines)
                let isCandleFence = ["candles", "ohlcv", "candlestick", "json", ""].contains(fenceLang)
                if isCandleFence, let spec = parseCandleChartJSON(bodyTrimmed) {
                    candles.append(spec)
                } else {
                    let nonEmptyCount = bodyTrimmed
                        .components(separatedBy: .newlines)
                        .filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
                        .count
                    let isExplicitCanvas = fenceLang == "canvas"
                    if !bodyTrimmed.isEmpty && (isExplicitCanvas || nonEmptyCount >= 3) {
                        let title = inferDocumentTitle(lang: fenceLang, customTitle: fenceTitle, body: bodyTrimmed)
                        let lang = (!fenceLang.isEmpty && fenceLang != "canvas") ? fenceLang : nil
                        documents.append(.document(title: title, language: lang, body: bodyTrimmed))
                    }
                    if isExplicitCanvas {
                        if !bodyTrimmed.isEmpty { proseSegments.append(bodyTrimmed) }
                    } else {
                        var block = fenceOpenLine + "\n" + fenceBody
                        if !fenceBody.hasSuffix("\n") && !fenceBody.isEmpty { block += "\n" }
                        block += "```"
                        proseSegments.append(block)
                    }
                }
                inFence = false
                fenceLang = ""
                fenceTitle = nil
                fenceOpenLine = ""
                fenceBody = ""
            } else {
                if !fenceBody.isEmpty { fenceBody += "\n" }
                fenceBody += line
            }
        }

        if inFence {
            proseSegments.append(fenceOpenLine + (fenceBody.isEmpty ? "" : "\n" + fenceBody))
        } else if !currentProse.isEmpty {
            proseSegments.append(extractRawCandleJSONObjects(currentProse, candles: &candles))
        }

        let joined = proseSegments
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
            .joined(separator: "\n\n")

        return ExtractedChatArtifacts(displayText: joined, candles: candles, documents: documents)
    }

    public static func buildChangePrompt(
        artifact: CanvasArtifact,
        selectedCandle: Int?,
        selectedLine: Int?,
        showBidAsk: Bool,
        showSpreadGuard: Bool,
        showForecast: Bool,
        instruction: String
    ) -> String {
        let clean = instruction.trimmingCharacters(in: .whitespacesAndNewlines)
        switch artifact {
        case .candles(let spec):
            var lines: [String] = []
            lines.append("[Canvas change request for \(spec.symbol) (\(spec.timeframe))]")
            var parts = ["Last close \(formatPrice(spec.lastClose))"]
            if let b = spec.bid { parts.append("Bid \(formatPrice(b))") }
            if let a = spec.ask { parts.append("Ask \(formatPrice(a))") }
            if let sp = spec.effectiveSpreadPct { parts.append(String(format: "Spread %.2f%%", sp)) }
            if let sk = spec.skewBps { parts.append(String(format: "Skew %+.1f bps", sk)) }
            lines.append("Current state: \(parts.joined(separator: " · "))")
            if let idx = selectedCandle, spec.candles.indices.contains(idx) {
                let bar = spec.candles[idx]
                lines.append(
                    "Focused candle #\(idx + 1) (\(bar.label)): O \(formatPrice(bar.open)) · H \(formatPrice(bar.high)) · L \(formatPrice(bar.low)) · C \(formatPrice(bar.close))"
                )
            }
            var overlays: [String] = []
            if showBidAsk { overlays.append("Bid/Ask") }
            if showSpreadGuard {
                overlays.append(String(format: "Spread Guard (%.1f%%–%.1f%%)", spec.guardMinPct, spec.guardMaxPct))
            }
            if showForecast { overlays.append("Forecast (p10–p90)") }
            if !overlays.isEmpty {
                lines.append("Active overlays: \(overlays.joined(separator: ", "))")
            }
            lines.append("Requested change: \(clean)")
            lines.append("Apply this change and return an updated ```candles JSON block (keeping symbol, timeframe, candles, and updated bid, ask, spread_pct, skew_bps, and forecast fields) so the Canvas updates automatically.")
            return lines.joined(separator: "\n")

        case .document(let title, let lang, let body):
            var lines: [String] = []
            let langTag = lang.map { " (\($0))" } ?? ""
            lines.append("[Canvas change request for \(title)\(langTag)]")
            if let idx = selectedLine {
                let bodyLines = body.components(separatedBy: .newlines)
                if bodyLines.indices.contains(idx) {
                    lines.append("Focused line \(idx + 1): \(bodyLines[idx].trimmingCharacters(in: .whitespaces))")
                }
            }
            let snippet = String(body.prefix(2400))
            lines.append("Current content:\n```\n\(snippet)\n```")
            lines.append("Requested change: \(clean)")
            lines.append("Apply this change and return the complete updated content inside a fenced ```canvas block so the Canvas refreshes automatically.")
            return lines.joined(separator: "\n")
        }
    }
}

// MARK: - Secretary Bot Second-Brain & Relationship Map (Lockstep Mobile Parity)

public enum SecondBrainContactCategory: String, Codable, CaseIterable, Sendable {
    case investor
    case client
    case team
    case partner
    case other

    public var label: String {
        switch self {
        case .investor: return "Investors"
        case .client: return "Clients"
        case .team: return "Team"
        case .partner: return "Partners"
        case .other: return "Other"
        }
    }
}

public struct SecondBrainContact: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var name: String
    public var telegramHandle: String?
    public var company: String?
    public var previousCompany: String?
    public var role: String?
    public var category: SecondBrainContactCategory
    public var lastContactIso: String?
    public var lastChannel: String?
    public var summary: String
    public var openFollowups: [String]
    public var messageCount: Int
    public var careerChanged: Bool

    public init(
        id: String,
        name: String,
        telegramHandle: String? = nil,
        company: String? = nil,
        previousCompany: String? = nil,
        role: String? = nil,
        category: SecondBrainContactCategory = .other,
        lastContactIso: String? = nil,
        lastChannel: String? = nil,
        summary: String = "",
        openFollowups: [String] = [],
        messageCount: Int = 0,
        careerChanged: Bool = false
    ) {
        self.id = id
        self.name = name
        self.telegramHandle = telegramHandle
        self.company = company
        self.previousCompany = previousCompany
        self.role = role
        self.category = category
        self.lastContactIso = lastContactIso
        self.lastChannel = lastChannel
        self.summary = summary
        self.openFollowups = openFollowups
        self.messageCount = messageCount
        self.careerChanged = careerChanged
    }
}

public struct SecondBrainTaskItem: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var title: String
    public var contactName: String?
    public var source: String
    public var dueHint: String?
    public var done: Bool

    public init(
        id: String,
        title: String,
        contactName: String? = nil,
        source: String = "Manual",
        dueHint: String? = nil,
        done: Bool = false
    ) {
        self.id = id
        self.title = title
        self.contactName = contactName
        self.source = source
        self.dueHint = dueHint
        self.done = done
    }
}

public struct CallNoteSummary: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var title: String
    public var appSource: String
    public var startedAt: String
    public var keyPoints: [String]
    public var commitments: [String]

    public init(
        id: String,
        title: String,
        appSource: String = "Mic",
        startedAt: String = "",
        keyPoints: [String] = [],
        commitments: [String] = []
    ) {
        self.id = id
        self.title = title
        self.appSource = appSource
        self.startedAt = startedAt
        self.keyPoints = keyPoints
        self.commitments = commitments
    }
}

public struct SecondBrainState: Codable, Equatable, Sendable {
    public var contacts: [SecondBrainContact]
    public var tasks: [SecondBrainTaskItem]
    public var callNotes: [CallNoteSummary]

    public init(
        contacts: [SecondBrainContact] = [],
        tasks: [SecondBrainTaskItem] = [],
        callNotes: [CallNoteSummary] = []
    ) {
        self.contacts = contacts
        self.tasks = tasks
        self.callNotes = callNotes
    }

    public mutating func toggleTask(id: String) {
        guard let idx = tasks.firstIndex(where: { $0.id == id }) else { return }
        tasks[idx].done.toggle()
    }

    public mutating func addTask(title: String, source: String = "Manual") {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        guard !tasks.contains(where: { $0.title.caseInsensitiveCompare(trimmed) == .orderedSame }) else { return }
        tasks.insert(
            SecondBrainTaskItem(id: "task-\(UUID().uuidString.prefix(8))", title: trimmed, source: source),
            at: 0
        )
    }

    public static let telegramGateMessage =
        "Connect Telegram with our standard pairing first to unlock full-history scanning."

    public static func canStartTelegramHistoryScan(telegramPaired: Bool) -> Bool {
        telegramPaired
    }
}
