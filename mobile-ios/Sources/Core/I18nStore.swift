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

public struct OnboardingHarnessItem: Identifiable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let icon: String

    public init(id: String, name: String, icon: String) {
        self.id = id
        self.name = name
        self.icon = icon
    }

    public static let all: [OnboardingHarnessItem] = [
        OnboardingHarnessItem(id: "claude-code", name: "Claude Code", icon: "terminal.fill"),
        OnboardingHarnessItem(id: "codex", name: "Codex", icon: "chevron.left.forwardslash.chevron.right"),
        OnboardingHarnessItem(id: "antigravity", name: "Antigravity (AGY)", icon: "sparkles"),
        OnboardingHarnessItem(id: "cursor", name: "Cursor", icon: "cursorarrow.rays"),
        OnboardingHarnessItem(id: "gemini-cli", name: "Gemini CLI", icon: "command.square.fill"),
        OnboardingHarnessItem(id: "ollama-lmstudio", name: "Ollama / LM Studio", icon: "desktopcomputer"),
    ]
}

public struct OnboardingQuickPluginItem: Identifiable, Equatable, Sendable {
    public let id: String
    public let label: String

    public static let all: [OnboardingQuickPluginItem] = [
        OnboardingQuickPluginItem(id: "gmail", label: "Gmail"),
        OnboardingQuickPluginItem(id: "figma", label: "Figma"),
        OnboardingQuickPluginItem(id: "blender", label: "Blender"),
        OnboardingQuickPluginItem(id: "whatsapp-business", label: "WhatsApp / Telegram"),
    ]
}

public struct OnboardingFocusItem: Identifiable, Equatable, Sendable {
    public let id: String
    public let icon: String
    public let titleKey: String
    public let bodyKey: String

    public static let all: [OnboardingFocusItem] = [
        OnboardingFocusItem(
            id: "designer",
            icon: "paintbrush.pointed.fill",
            titleKey: "onboarding.step5.focusDesignerTitle",
            bodyKey: "onboarding.step5.focusDesignerBody"
        ),
        OnboardingFocusItem(
            id: "founder",
            icon: "bolt.fill",
            titleKey: "onboarding.step5.focusFounderTitle",
            bodyKey: "onboarding.step5.focusFounderBody"
        ),
        OnboardingFocusItem(
            id: "developer",
            icon: "chevron.left.forwardslash.chevron.right",
            titleKey: "onboarding.step5.focusDeveloperTitle",
            bodyKey: "onboarding.step5.focusDeveloperBody"
        ),
        OnboardingFocusItem(
            id: "personal",
            icon: "sparkles",
            titleKey: "onboarding.step5.focusPersonalTitle",
            bodyKey: "onboarding.step5.focusPersonalBody"
        ),
    ]
}

/// Pure 5-step onboarding state machine (Sendable & directly unit-testable).
public struct OnboardingState: Equatable, Sendable {
    public static let totalSteps: Int = 5

    public var step: Int = 0
    public var enabledHarnesses: Set<String> = []
    public var skippedHarnesses: Set<String> = []
    public var pendingPluginSlug: String?
    public var selectedFocus: String?

    public init(
        step: Int = 0,
        enabledHarnesses: Set<String> = [],
        skippedHarnesses: Set<String> = [],
        pendingPluginSlug: String? = nil,
        selectedFocus: String? = nil
    ) {
        self.step = step
        self.enabledHarnesses = enabledHarnesses
        self.skippedHarnesses = skippedHarnesses
        self.pendingPluginSlug = pendingPluginSlug
        self.selectedFocus = selectedFocus
    }

    public mutating func nextStep() {
        if step + 1 < Self.totalSteps {
            step += 1
        }
    }

    public mutating func prevStep() {
        step = max(0, step - 1)
    }

    public mutating func toggleEnableHarness(_ id: String) {
        if enabledHarnesses.contains(id) {
            enabledHarnesses.remove(id)
        } else {
            enabledHarnesses.insert(id)
            skippedHarnesses.remove(id)
        }
    }

    public mutating func toggleSkipHarness(_ id: String) {
        if skippedHarnesses.contains(id) {
            skippedHarnesses.remove(id)
        } else {
            skippedHarnesses.insert(id)
            enabledHarnesses.remove(id)
        }
    }

    public mutating func toggleQuickPlugin(_ slug: String) {
        pendingPluginSlug = (pendingPluginSlug == slug) ? nil : slug
    }

    public mutating func selectFocus(_ focusId: String) {
        selectedFocus = (selectedFocus == focusId) ? nil : focusId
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
