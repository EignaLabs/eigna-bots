import Foundation

public enum AppLanguage: String, CaseIterable, Identifiable, Codable, Sendable {
    case en
    case es
    case de

    public var id: String { rawValue }

    public var code: String { rawValue }

    public var shortBadge: String {
        switch self {
        case .en: return "EN"
        case .es: return "ES"
        case .de: return "DE"
        }
    }

    public var nativeName: String {
        switch self {
        case .en: return "English"
        case .es: return "Español"
        case .de: return "Deutsch"
        }
    }

    public static func fromCode(_ raw: String?) -> AppLanguage {
        guard let raw else { return .en }
        let primary = raw
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .split(whereSeparator: { $0 == "-" || $0 == "_" })
            .first
            .map { String($0).lowercased() } ?? ""
        return AppLanguage(rawValue: primary) ?? .en
    }
}

public enum MobileRuntimeChoice: String, Codable, Equatable, Sendable {
    case cloud
    case computer
}

/// Pure 3-step Mobile-native onboarding state machine (Language -> Cloud/Tailscale Runtime -> Ready).
/// Mobile Bots run exclusively via Eigna Cloud Bots or a direct Tailscale/LAN bridge to the user's computer.
public struct OnboardingState: Equatable, Sendable {
    public static let totalSteps: Int = 3

    public var step: Int = 0
    public var selectedRuntime: MobileRuntimeChoice = .cloud
    public var computerNameDraft: String = ""
    public var computerHostPortDraft: String = ""
    public var computerTokenDraft: String = ""
    public var computerTestStatus: String?
    public var biometricLockEnabled: Bool = true
    public var notificationsEnabled: Bool = true

    public init(
        step: Int = 0,
        selectedRuntime: MobileRuntimeChoice = .cloud,
        computerNameDraft: String = "",
        computerHostPortDraft: String = "",
        computerTokenDraft: String = "",
        computerTestStatus: String? = nil,
        biometricLockEnabled: Bool = true,
        notificationsEnabled: Bool = true
    ) {
        self.step = step
        self.selectedRuntime = selectedRuntime
        self.computerNameDraft = computerNameDraft
        self.computerHostPortDraft = computerHostPortDraft
        self.computerTokenDraft = computerTokenDraft
        self.computerTestStatus = computerTestStatus
        self.biometricLockEnabled = biometricLockEnabled
        self.notificationsEnabled = notificationsEnabled
    }

    public mutating func nextStep() {
        if step + 1 < Self.totalSteps {
            step += 1
        }
    }

    public mutating func prevStep() {
        step = max(0, step - 1)
    }

    public mutating func selectRuntime(_ choice: MobileRuntimeChoice) {
        selectedRuntime = choice
    }
}

private final class I18nBundleMarker {}

/// Lightweight 1-JSON-per-language i18n loader (`en.json`, `es.json`, `de.json`) with English fallback.
public final class I18nStore: Sendable {
    public static let languageStorageKey = "eigna.app.language"
    public static let onboardingCompletedStorageKey = "eigna.onboarding.completed"
    public static let onboardingFocusStorageKey = "eigna.onboarding.focus"
    public static let onboardingHarnessesStorageKey = "eigna.onboarding.harnesses"

    public static let shared = I18nStore(bundle: Bundle(for: I18nBundleMarker.self))

    private let catalogs: [AppLanguage: [String: String]]

    public init(bundle: Bundle = .main) {
        var loaded: [AppLanguage: [String: String]] = [:]
        for lang in AppLanguage.allCases {
            if let data = Self.loadJSONData(code: lang.code, bundle: bundle),
               let parsed = try? Self.parseCatalog(data: data) {
                loaded[lang] = parsed
            }
        }
        self.catalogs = loaded
    }

    public init(catalogs: [AppLanguage: [String: String]]) {
        self.catalogs = catalogs
    }

    public static func loadJSONData(code: String, bundle: Bundle) -> Data? {
        let bundles = [bundle, Bundle.main]
        for b in bundles {
            if let url = b.url(forResource: code, withExtension: "json", subdirectory: "i18n"),
               let data = try? Data(contentsOf: url) {
                return data
            }
            if let url = b.url(forResource: code, withExtension: "json"),
               let data = try? Data(contentsOf: url) {
                return data
            }
        }
        return nil
    }

    public static func parseCatalog(data: Data) throws -> [String: String] {
        let raw = try JSONSerialization.jsonObject(with: data, options: [])
        guard let root = raw as? [String: Any] else {
            return [:]
        }
        var flat: [String: String] = [:]
        flatten(prefix: "", dict: root, out: &flat)
        return flat
    }

    private static func flatten(prefix: String, dict: [String: Any], out: inout [String: String]) {
        for (k, v) in dict {
            let nextKey = prefix.isEmpty ? k : "\(prefix).\(k)"
            if let nested = v as? [String: Any] {
                flatten(prefix: nextKey, dict: nested, out: &out)
            } else if let str = v as? String {
                out[nextKey] = str
            }
        }
    }

    public func keys(for lang: AppLanguage) -> Set<String> {
        Set(catalogs[lang]?.keys.map { $0 } ?? [])
    }

    public func allValues(for lang: AppLanguage) -> [String: String] {
        catalogs[lang] ?? [:]
    }

    public func t(_ key: String, lang: AppLanguage, args: [String: String] = [:]) -> String {
        var value = catalogs[lang]?[key] ?? catalogs[.en]?[key] ?? key
        for (name, replacement) in args {
            value = value.replacingOccurrences(of: "{\(name)}", with: replacement)
        }
        return value
    }
}
