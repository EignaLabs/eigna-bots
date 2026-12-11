import Foundation
import Security

public enum KeychainKey: String, Sendable {
    case sessionCookie = "eigna.session.cookie"
    case orgId = "eigna.session.org_id"
    case apiKey = "eigna.session.api_key"
    case vaultSecretsJSON = "eigna.vault.secrets_json"
    case pluginTokensJSON = "eigna.plugins.oauth_tokens_json"
    case cachedAccountJSON = "eigna.session.account_json"
    case connectedComputersJSON = "eigna.remote.connected_computers_json"
}

public protocol SecretStoring: Sendable {
    func string(forKey key: String) -> String?
    func set(_ value: String, forKey key: String) throws
    func delete(forKey key: String)
}

public enum KeychainError: Error, LocalizedError, Sendable {
    case encodingFailed
    case osStatus(OSStatus)

    public var errorDescription: String? {
        switch self {
        case .encodingFailed:
            return "Failed to encode secret payload as UTF-8."
        case .osStatus(let status):
            return "Keychain operation failed (status \(status))."
        }
    }
}

/// Native iOS `Security.framework` Keychain store for session tokens, org ID, and encrypted Vault secrets.
public final class KeychainStore: SecretStoring {
    public let service: String

    public init(service: String = "ai.eigna.bots.mobile") {
        self.service = service
    }

    public func string(forKey key: String) -> String? {
        let query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: service,
            kSecAttrAccount: key,
            kSecReturnData: kCFBooleanTrue as Any,
            kSecMatchLimit: kSecMatchLimitOne,
        ]
        var result: AnyObject?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        guard status == errSecSuccess, let data = result as? Data else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    public func set(_ value: String, forKey key: String) throws {
        guard let data = value.data(using: .utf8) else {
            throw KeychainError.encodingFailed
        }
        let baseQuery: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: service,
            kSecAttrAccount: key,
        ]
        let attributes: [CFString: Any] = [
            kSecValueData: data,
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        let updateStatus = SecItemUpdate(baseQuery as CFDictionary, attributes as CFDictionary)
        if updateStatus == errSecItemNotFound {
            var addQuery = baseQuery
            addQuery[kSecValueData] = data
            addQuery[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let addStatus = SecItemAdd(addQuery as CFDictionary, nil)
            guard addStatus == errSecSuccess else {
                throw KeychainError.osStatus(addStatus)
            }
        } else if updateStatus != errSecSuccess {
            throw KeychainError.osStatus(updateStatus)
        }
    }

    public func delete(forKey key: String) {
        let query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: service,
            kSecAttrAccount: key,
        ]
        SecItemDelete(query as CFDictionary)
    }

    public func string(for key: KeychainKey) -> String? {
        string(forKey: key.rawValue)
    }

    public func set(_ value: String, for key: KeychainKey) throws {
        try set(value, forKey: key.rawValue)
    }

    public func delete(_ key: KeychainKey) {
        delete(forKey: key.rawValue)
    }
}

/// Thread-safe in-memory secret store for offline unit tests and fixture preview runs.
public final class InMemorySecretStore: SecretStoring, @unchecked Sendable {
    private let lock = NSLock()
    private var storage: [String: String] = [:]

    public init(initial: [String: String] = [:]) {
        self.storage = initial
    }

    public func string(forKey key: String) -> String? {
        lock.withLock { storage[key] }
    }

    public func set(_ value: String, forKey key: String) throws {
        lock.withLock { storage[key] = value }
    }

    public func delete(forKey key: String) {
        lock.withLock { _ = storage.removeValue(forKey: key) }
    }
}
