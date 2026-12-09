import Foundation

// MARK: - Auth & Identity

public struct EignaMembership: Codable, Equatable, Hashable, Identifiable, Sendable {
    public var id: String { orgId }
    public let orgId: String
    public let orgSlug: String
    public let orgDisplayName: String
    public let orgSector: String
    public let role: String

    enum CodingKeys: String, CodingKey {
        case orgId = "org_id"
        case orgSlug = "org_slug"
        case orgDisplayName = "org_display_name"
        case orgSector = "org_sector"
        case role
    }

    public init(
        orgId: String,
        orgSlug: String,
        orgDisplayName: String,
        orgSector: String = "",
        role: String = "member"
    ) {
        self.orgId = orgId
        self.orgSlug = orgSlug
        self.orgDisplayName = orgDisplayName
        self.orgSector = orgSector
        self.role = role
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
    public let approved: Bool
    public let memberships: [EignaMembership]

    public var displayName: String {
        let trimmed = name?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return trimmed.isEmpty ? email : trimmed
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
        self.approved = approved
        self.memberships = memberships.isEmpty
            ? [EignaMembership(orgId: orgId, orgSlug: orgSlug, orgDisplayName: orgName, role: role)]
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

public struct EignaModelItem: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let kind: String
    public let status: ModelReadiness
    public let version: String
    public let tier: ModelTier
    public let protocolUri: String?

    public init(
        id: String,
        name: String,
        kind: String,
        status: ModelReadiness,
        version: String,
        tier: ModelTier,
        protocolUri: String? = nil
    ) {
        self.id = id
        self.name = name
        self.kind = kind
        self.status = status
        self.version = version
        self.tier = tier
        self.protocolUri = protocolUri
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
    public var modelId: String
    public var systemPrompt: String
    public var runtimeMode: BotRuntimeMode
    public var cloudVMState: String
    public var isOrchestrator: Bool
    public var pinned: Bool
    public var unreadCount: Int
    public var voiceId: String
    public var reasoningEffort: ReasoningEffort
    public var skills: [String]
    public var avatarSymbol: String

    public init(
        id: String,
        name: String,
        role: String,
        modelId: String = "eigna-base",
        systemPrompt: String = "",
        runtimeMode: BotRuntimeMode = .cloud,
        cloudVMState: String = "awake",
        isOrchestrator: Bool = false,
        pinned: Bool = false,
        unreadCount: Int = 0,
        voiceId: String = "eigna-aria",
        reasoningEffort: ReasoningEffort = .medium,
        skills: [String] = [],
        avatarSymbol: String = "sparkles"
    ) {
        self.id = id
        self.name = name
        self.role = role
        self.modelId = modelId
        self.systemPrompt = systemPrompt
        self.runtimeMode = runtimeMode
        self.cloudVMState = cloudVMState
        self.isOrchestrator = isOrchestrator
        self.pinned = pinned
        self.unreadCount = unreadCount
        self.voiceId = voiceId
        self.reasoningEffort = reasoningEffort
        self.skills = skills
        self.avatarSymbol = avatarSymbol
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
