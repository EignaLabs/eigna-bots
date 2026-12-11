import CryptoKit
import Foundation

/// Decrypted zero-knowledge `EGS1` Bot Sync payload matching `desktop-gpui/src/bot_sync.rs`.
public struct DecodedBotSyncSnapshot: Equatable, Sendable {
    public let bots: [BotProfile]
    public let groups: [BotGroup]
    public let deletedBotIds: Set<String>
    public let deletedGroupIds: Set<String>
}

/// Pure Swift `CryptoKit` HKDF-SHA384 + AES-256-GCM codec for `/v1/bots/sync` `EGS1` blobs.
public enum BotSyncCrypto {
    public static let magicBytes: [UInt8] = Array("EGS1".utf8)
    public static let nonceLength = 12
    public static let kdfSalt = Data("eigna.bots.sync.v1.aead".utf8)

    public static func deriveKey(orgId: String, email: String) -> SymmetricKey? {
        let orgNorm = orgId.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let emailNorm = email.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !orgNorm.isEmpty, !emailNorm.isEmpty else { return nil }

        var ikm = Data()
        ikm.append(contentsOf: orgNorm.utf8)
        ikm.append(0x00)
        ikm.append(contentsOf: emailNorm.utf8)

        var info = Data("eigna.bots.sync.v1.key".utf8)
        info.append(contentsOf: orgNorm.utf8)
        info.append(contentsOf: emailNorm.utf8)

        return HKDF<SHA384>.deriveKey(
            inputKeyMaterial: SymmetricKey(data: ikm),
            salt: kdfSalt,
            info: info,
            outputByteCount: 32
        )
    }

    public static func aadData(orgId: String, email: String) -> Data {
        let orgNorm = orgId.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let emailNorm = email.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return Data("eigna-bots-sync-v1:\(orgNorm):\(emailNorm)".utf8)
    }

    /// Seals raw JSON bytes into `base64(EGS1 || nonce[12] || ct || tag[16])`.
    public static func sealRaw(
        orgId: String,
        email: String,
        plaintext: Data,
        nonceData: Data? = nil
    ) -> String? {
        guard let key = deriveKey(orgId: orgId, email: email) else { return nil }
        let aad = aadData(orgId: orgId, email: email)
        let nonce: AES.GCM.Nonce
        if let custom = nonceData, let n = try? AES.GCM.Nonce(data: custom) {
            nonce = n
        } else {
            nonce = AES.GCM.Nonce()
        }
        guard let sealed = try? AES.GCM.seal(plaintext, using: key, nonce: nonce, authenticating: aad) else {
            return nil
        }
        var wire = Data(magicBytes)
        wire.append(contentsOf: nonce)
        wire.append(sealed.ciphertext)
        wire.append(sealed.tag)
        return wire.base64EncodedString()
    }

    /// Decrypts a base64 `EGS1` blob trying `primaryOrgId`, then each `fallbackOrgIds`, then `"person"`.
    public static func openSnapshot(
        primaryOrgId: String,
        fallbackOrgIds: [String],
        email: String,
        ciphertextB64: String
    ) -> DecodedBotSyncSnapshot? {
        guard let wire = Data(base64Encoded: ciphertextB64.trimmingCharacters(in: .whitespacesAndNewlines)),
              wire.count >= magicBytes.count + nonceLength + 16,
              Array(wire.prefix(magicBytes.count)) == magicBytes else {
            return nil
        }

        let nonceSlice = wire[magicBytes.count..<(magicBytes.count + nonceLength)]
        let payloadSlice = wire[(magicBytes.count + nonceLength)...]
        guard payloadSlice.count >= 16 else { return nil }
        let ct = payloadSlice.dropLast(16)
        let tag = payloadSlice.suffix(16)
        guard let nonce = try? AES.GCM.Nonce(data: nonceSlice),
              let box = try? AES.GCM.SealedBox(nonce: nonce, ciphertext: ct, tag: tag) else {
            return nil
        }

        var candidates: [String] = []
        var seen: Set<String> = []
        for raw in ([primaryOrgId] + fallbackOrgIds + ["person"]) {
            let norm = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            guard !norm.isEmpty, seen.insert(norm).inserted else { continue }
            candidates.append(norm)
        }

        for orgCandidate in candidates {
            guard let key = deriveKey(orgId: orgCandidate, email: email) else { continue }
            let aad = aadData(orgId: orgCandidate, email: email)
            if let plaintext = try? AES.GCM.open(box, using: key, authenticating: aad),
               let decoded = parseSnapshotJSON(plaintext) {
                return decoded
            }
        }
        return nil
    }

    public static func parseSnapshotJSON(_ data: Data) -> DecodedBotSyncSnapshot? {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return nil
        }
        let deletedBotIds = Set((root["deletedBotIds"] as? [String]) ?? [])
        let deletedGroupIds = Set((root["deletedGroupIds"] as? [String]) ?? [])

        var bots: [BotProfile] = []
        if let rawBots = root["coworkers"] as? [[String: Any]] {
            for item in rawBots {
                guard let id = (item["id"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                      !id.isEmpty,
                      let name = (item["name"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                      !name.isEmpty else { continue }
                let role = (item["role"] as? String) ?? ""
                let status = (item["status"] as? String) ?? "idle"
                let modelId = (item["modelId"] as? String)
                    ?? (item["model_id"] as? String)
                    ?? "eigna-base"
                let systemPrompt = (item["systemPrompt"] as? String)
                    ?? (item["system_prompt"] as? String)
                    ?? ""
                let isOrchestrator = (item["isOrchestrator"] as? Bool)
                    ?? (item["is_orchestrator"] as? Bool)
                    ?? (id == "cw-general")
                let pinned = (item["pinned"] as? Bool) ?? isOrchestrator
                let parentBotId = ((item["parentBotId"] as? String) ?? (item["parent_bot_id"] as? String))?
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                let cleanParent = (parentBotId?.isEmpty == false) ? parentBotId : nil
                let cloudVMState = (item["cloudVmState"] as? String)
                    ?? (item["cloud_vm_state"] as? String)
                    ?? "awake"
                let voiceId = (item["voiceId"] as? String)
                    ?? (item["voice_id"] as? String)
                    ?? "eigna-aria"
                let effortRaw = ((item["reasoningEffort"] as? String) ?? (item["reasoning_effort"] as? String) ?? "medium").lowercased()
                let effort = ReasoningEffort(rawValue: effortRaw) ?? .medium
                let autoApprove = (item["autoApprovePermissions"] as? Bool)
                    ?? (item["auto_approve_permissions"] as? Bool)
                    ?? true

                bots.append(BotProfile(
                    id: id,
                    name: name,
                    role: role,
                    status: status == "working" ? "idle" : status,
                    modelId: modelId.isEmpty ? "eigna-base" : modelId,
                    systemPrompt: systemPrompt,
                    runtimeMode: .cloud,
                    cloudVMState: cloudVMState,
                    isOrchestrator: isOrchestrator,
                    pinned: pinned,
                    unreadCount: 0,
                    voiceId: voiceId,
                    reasoningEffort: effort,
                    autoApprovePermissions: autoApprove,
                    skills: (item["skills"] as? [String]) ?? [],
                    avatarSymbol: isOrchestrator ? "circle.hexagongrid.fill" : "sparkles",
                    parentBotId: cleanParent
                ))
            }
        }

        var groups: [BotGroup] = []
        if let rawGroups = root["groups"] as? [[String: Any]] {
            for item in rawGroups {
                guard let id = (item["id"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                      !id.isEmpty,
                      let name = (item["name"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                      !name.isEmpty else { continue }
                let members = (item["memberBotIds"] as? [String]) ?? (item["member_bot_ids"] as? [String]) ?? []
                let pinned = (item["pinned"] as? Bool) ?? false
                groups.append(BotGroup(id: id, name: name, memberBotIds: members, pinned: pinned))
            }
        }

        return DecodedBotSyncSnapshot(
            bots: bots,
            groups: groups,
            deletedBotIds: deletedBotIds,
            deletedGroupIds: deletedGroupIds
        )
    }
}
