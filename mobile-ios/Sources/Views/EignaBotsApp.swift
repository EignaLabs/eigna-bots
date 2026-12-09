import SwiftUI

@main
public struct EignaBotsApp: App {
    @State private var store = AppStore()
    @Environment(\.colorScheme) private var systemScheme

    public init() {}

    public var body: some Scene {
        WindowGroup {
            EignaRootContainer(store: store)
                .preferredColorScheme(store.preferredColorScheme)
                .onOpenURL { url in
                    Task { await store.handleOpenURL(url) }
                }
        }
    }
}

private struct EignaRootContainer: View {
    @Bindable var store: AppStore
    @Environment(\.colorScheme) private var systemScheme

    var body: some View {
        let palette = store.resolvedPalette(systemScheme: systemScheme)
        Group {
            if store.isSignedIn {
                RootTabView(store: store)
            } else {
                LoginView(store: store)
            }
        }
        .environment(\.eignaPalette, palette)
        .tint(palette.accent.swiftUIColor)
        .overlay(alignment: .top) {
            if let toast = store.toastMessage {
                ToastBanner(text: toast)
                    .environment(\.eignaPalette, palette)
                    .padding(.top, 8)
                    .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .animation(.spring(response: 0.32, dampingFraction: 0.85), value: store.toastMessage)
    }
}

private struct ToastBanner: View {
    let text: String
    @Environment(\.eignaPalette) private var palette

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "checkmark.circle.fill")
                .font(.caption.weight(.semibold))
                .foregroundStyle(palette.okInk.swiftUIColor)
            Text(text)
                .font(.footnote.weight(.medium))
                .foregroundStyle(palette.ink.swiftUIColor)
                .lineLimit(2)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(palette.elevated.swiftUIColor, in: Capsule())
        .overlay(Capsule().stroke(palette.border.swiftUIColor, lineWidth: 1))
        .shadow(color: .black.opacity(0.25), radius: 12, y: 6)
        .padding(.horizontal, 16)
    }
}
