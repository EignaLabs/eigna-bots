import SwiftUI

public struct PluginsView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    @State private var searchText = ""
    @State private var newAccountLabel = ""
    @State private var accountPromptSlug: String?
    @State private var newOpRef = ""
    @State private var opRefError: String?
    @State private var customMCPName = ""
    @State private var customMCPURL = ""
    @State private var showCustomMCPForm = false

    public init(store: AppStore) {
        self.store = store
    }

    private func filteredPlugins(in category: PluginCategory) -> [PluginDescriptor] {
        AppStore.builtinPlugins.filter { plugin in
            guard plugin.category == category else { return false }
            let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if q.isEmpty { return true }
            return plugin.name.lowercased().contains(q) || plugin.subtitle.lowercased().contains(q)
        }
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                palette.bg.swiftUIColor.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 20) {
                        // Search bar
                        HStack(spacing: 8) {
                            Image(systemName: "magnifyingglass")
                                .font(.subheadline)
                                .foregroundStyle(palette.muted.swiftUIColor)
                            TextField("Search plugins & MCP presets", text: $searchText)
                                .font(.subheadline)
                                .foregroundStyle(palette.ink.swiftUIColor)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 10)
                        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))

                        // 1-Click Browser OAuth Plugins
                        pluginSection(
                            title: "1-Click Browser OAuth",
                            subtitle: "Connect Google Workspace, multi-account Gmail, Calendar, Drive, Sheets, GitHub, Slack, Linear, and Stripe.",
                            plugins: filteredPlugins(in: .oauth)
                        )

                        // Messaging Suite (mandatory Needs You approval)
                        pluginSection(
                            title: "Messaging Suite",
                            subtitle: "Every outbound send is gated in Needs You for human approval.",
                            plugins: filteredPlugins(in: .messaging)
                        )

                        // Social & Creative
                        pluginSection(
                            title: "Social & Creative",
                            subtitle: "Inspect Figma designs, Blender 3D scenes, Higgsfield studio assets, Zernio, and X.",
                            plugins: filteredPlugins(in: .social)
                        )

                        // Finance & Trading
                        pluginSection(
                            title: "Finance & Trading",
                            subtitle: "Calibrated forecasts, risk regimes, and approval-gated trade drafts.",
                            plugins: filteredPlugins(in: .finance)
                        )

                        // 1Password op:// References
                        onePasswordSection

                        // Custom Streamable HTTP MCP (MCP 2025-03-26)
                        mcpSection
                    }
                    .padding(16)
                }
            }
            .navigationTitle("Plugins")
            .navigationBarTitleDisplayMode(.large)
            .alert("Add account label", isPresented: Binding(
                get: { accountPromptSlug != nil },
                set: { if !$0 { accountPromptSlug = nil } }
            )) {
                TextField("e.g. Work, Personal, Founder", text: $newAccountLabel)
                Button("Continue") {
                    if let slug = accountPromptSlug {
                        let label = newAccountLabel
                        newAccountLabel = ""
                        accountPromptSlug = nil
                        Task { await store.connectOAuthPlugin(slug: slug, accountLabel: label) }
                    }
                }
                Button("Cancel", role: .cancel) {
                    newAccountLabel = ""
                    accountPromptSlug = nil
                }
            } message: {
                Text("Sign in via browser OAuth and store this account under a clear label.")
            }
        }
    }

    @ViewBuilder
    private func pluginSection(title: String, subtitle: String, plugins: [PluginDescriptor]) -> some View {
        if !plugins.isEmpty {
            VStack(alignment: .leading, spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(.caption.weight(.semibold))
                        .textCase(.uppercase)
                        .tracking(0.6)
                        .foregroundStyle(palette.muted.swiftUIColor)
                    Text(subtitle)
                        .font(.caption2)
                        .foregroundStyle(palette.muted.swiftUIColor)
                }

                VStack(spacing: 10) {
                    ForEach(plugins) { plugin in
                        pluginCard(plugin)
                    }
                }
            }
        }
    }

    private func pluginIconTint(_ slug: String) -> Color {
        switch slug {
        case "figma":
            return Color(red: 0.635, green: 0.349, blue: 1.0)
        case "blender":
            return Color(red: 0.918, green: 0.463, blue: 0.0)
        default:
            return palette.ink.swiftUIColor
        }
    }

    private func pluginSetupHint(_ plugin: PluginDescriptor) -> String {
        switch plugin.slug {
        case "figma":
            return "Figma: Use a Personal Access Token (figd_...), op:// reference, desktop MCP, or the Figma MCP preset below."
        case "blender":
            return "Blender: Connect local Blender MCP socket (127.0.0.1:9876) on Desktop or a Streamable HTTP Blender MCP URL below."
        default:
            return "Configure \(plugin.name) in Keychain Vault or MCP presets"
        }
    }

    private func pluginCard(_ plugin: PluginDescriptor) -> some View {
        let linked = store.connectedAccounts.filter { $0.providerSlug == plugin.slug }

        return VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: plugin.icon)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(pluginIconTint(plugin.slug))
                    .frame(width: 38, height: 38)
                    .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(plugin.name)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        if plugin.requiresHumanApproval {
                            StatusPill("Needs you", bg: palette.warnBg.swiftUIColor, fg: palette.warnInk.swiftUIColor, icon: "hand.raised.fill")
                        }
                    }
                    Text(plugin.subtitle)
                        .font(.caption)
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .fixedSize(horizontal: false, vertical: true)
                }

                Spacer(minLength: 4)
            }

            if !linked.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(linked) { acc in
                            StatusPill(
                                acc.email.map { "\(acc.label) · \($0)" } ?? acc.label,
                                bg: palette.okBg.swiftUIColor,
                                fg: palette.okInk.swiftUIColor,
                                icon: "checkmark.circle.fill"
                            )
                        }
                    }
                }
            }

            HStack(spacing: 8) {
                if let pairingChannel = plugin.pairingChannel {
                    Button {
                        store.openChannelPairing(channel: pairingChannel)
                    } label: {
                        Label(
                            pairingChannel == "telegram" ? "Configure Pairing" : "Link via QR",
                            systemImage: pairingChannel == "telegram" ? "slider.horizontal.3" : "qrcode"
                        )
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(palette.accent.swiftUIColor, in: Capsule())
                        .foregroundStyle(palette.accentInk.swiftUIColor)
                    }
                }

                if plugin.supportsOAuth {
                    Button {
                        if plugin.supportsMultiAccount && !linked.isEmpty {
                            accountPromptSlug = plugin.slug
                        } else {
                            Task { await store.connectOAuthPlugin(slug: plugin.slug) }
                        }
                    } label: {
                        Label(
                            linked.isEmpty ? "Connect" : (plugin.supportsMultiAccount ? "Add account" : "Reconnect"),
                            systemImage: linked.isEmpty ? "arrow.up.right" : "plus"
                        )
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(linked.isEmpty ? palette.accent.swiftUIColor : palette.elevated.swiftUIColor, in: Capsule())
                        .foregroundStyle(linked.isEmpty ? palette.accentInk.swiftUIColor : palette.ink.swiftUIColor)
                    }
                } else {
                    Button {
                        store.showToast(pluginSetupHint(plugin))
                    } label: {
                        Text(plugin.pairingChannel != nil ? "API Token" : "Configure")
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 12)
                            .padding(.vertical, 7)
                            .background(palette.elevated.swiftUIColor, in: Capsule())
                            .foregroundStyle(palette.ink.swiftUIColor)
                    }
                }
            }
        }
        .padding(14)
        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
    }

    private var onePasswordSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("1Password · Metadata-Only op:// References")
                .font(.caption.weight(.semibold))
                .textCase(.uppercase)
                .tracking(0.6)
                .foregroundStyle(palette.muted.swiftUIColor)

            VStack(alignment: .leading, spacing: 10) {
                Text("Bots only read op:// vault pointers. Raw secret values never enter chat transcripts or logs.")
                    .font(.caption)
                    .foregroundStyle(palette.muted.swiftUIColor)

                ForEach(store.onePasswordRefs) { ref in
                    HStack {
                        Image(systemName: "key.fill")
                            .font(.caption)
                            .foregroundStyle(palette.okInk.swiftUIColor)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(ref.displaySummary)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Text(ref.rawValue)
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(palette.muted.swiftUIColor)
                        }
                        Spacer()
                    }
                    .padding(9)
                    .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                }

                HStack(spacing: 8) {
                    TextField("op://Vault/Item/field", text: $newOpRef)
                        .font(.system(.caption, design: .monospaced))
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .padding(9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    Button("Add") {
                        opRefError = store.addOnePasswordRef(newOpRef)
                        if opRefError == nil { newOpRef = "" }
                    }
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.accentInk.swiftUIColor)
                }

                if let err = opRefError {
                    Text(err)
                        .font(.caption2)
                        .foregroundStyle(palette.dangerInk.swiftUIColor)
                }
            }
            .padding(14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
        }
    }

    private var mcpSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Streamable HTTP MCP (2025-03-26)")
                    .font(.caption.weight(.semibold))
                    .textCase(.uppercase)
                    .tracking(0.6)
                    .foregroundStyle(palette.muted.swiftUIColor)
                Spacer()
                Button(showCustomMCPForm ? "Close" : "+ Custom") {
                    showCustomMCPForm.toggle()
                }
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.ink.swiftUIColor)
            }

            // 1-Click MCP Presets
            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                ForEach(MCPPreset.builtIn) { preset in
                    Button {
                        Task { await store.addMCPPreset(preset) }
                    } label: {
                        VStack(alignment: .leading, spacing: 6) {
                            Image(systemName: preset.icon)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(palette.ink.swiftUIColor)
                            Text(preset.name)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(palette.ink.swiftUIColor)
                                .multilineTextAlignment(.leading)
                                .lineLimit(2)
                            Text(preset.subtitle)
                                .font(.caption2)
                                .foregroundStyle(palette.muted.swiftUIColor)
                                .multilineTextAlignment(.leading)
                                .lineLimit(2)
                        }
                        .padding(11)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                        .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }

            if showCustomMCPForm {
                VStack(spacing: 8) {
                    TextField("MCP Server Name", text: $customMCPName)
                        .padding(9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
                    TextField("https://host/mcp", text: $customMCPURL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .padding(9)
                        .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        .overlay(RoundedRectangle(cornerRadius: 10).stroke(palette.border.swiftUIColor, lineWidth: 1))
                    Button("Discover Tools") {
                        let n = customMCPName
                        let u = customMCPURL
                        customMCPName = ""
                        customMCPURL = ""
                        showCustomMCPForm = false
                        Task { await store.addCustomMCPServer(name: n, endpointUrl: u) }
                    }
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                    .foregroundStyle(palette.accentInk.swiftUIColor)
                }
                .padding(14)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 16))
                .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border.swiftUIColor, lineWidth: 1))
            }

            // Active MCP servers
            ForEach(store.mcpServers) { server in
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(server.name)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Spacer()
                        StatusPill(server.status, bg: palette.okBg.swiftUIColor, fg: palette.okInk.swiftUIColor)
                    }
                    Text(server.endpointUrl)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .lineLimit(1)
                    if !server.tools.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach(server.tools) { tool in
                                    StatusPill(
                                        tool.name,
                                        bg: tool.destructiveHint ? palette.warnBg.swiftUIColor : palette.elevated.swiftUIColor,
                                        fg: tool.destructiveHint ? palette.warnInk.swiftUIColor : palette.muted.swiftUIColor
                                    )
                                }
                            }
                        }
                    }
                }
                .padding(14)
                .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
            }
        }
    }
}
