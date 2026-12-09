import SwiftUI

public struct LoginView: View {
    @Bindable var store: AppStore
    @Environment(\.eignaPalette) private var palette

    @State private var email = ""
    @State private var code = ""

    public init(store: AppStore) {
        self.store = store
    }

    public var body: some View {
        ZStack {
            palette.bg.swiftUIColor.ignoresSafeArea()

            ScrollView {
                VStack(spacing: 28) {
                    Spacer(minLength: 36)

                    VStack(spacing: 14) {
                        EignaMarkView(height: 52, color: palette.ink.swiftUIColor)
                        Text("Eigna Bots")
                            .font(.system(size: 30, weight: .bold, design: .default))
                            .tracking(-0.6)
                            .foregroundStyle(palette.ink.swiftUIColor)
                        Text("Private workspace for your company models, Cloud microVMs, and 24/7 Bots.")
                            .font(.subheadline)
                            .multilineTextAlignment(.center)
                            .foregroundStyle(palette.muted.swiftUIColor)
                            .frame(maxWidth: 300)
                    }

                    // Email Code Card
                    VStack(alignment: .leading, spacing: 14) {
                        Text(store.pendingChallengeId == nil ? "Sign in with email" : "Enter verification code")
                            .font(.headline)
                            .foregroundStyle(palette.ink.swiftUIColor)

                        if store.pendingChallengeId == nil {
                            TextField("name@company.com", text: $email)
                                .keyboardType(.emailAddress)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .textContentType(.emailAddress)
                                .padding(13)
                                .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                                .foregroundStyle(palette.ink.swiftUIColor)

                            Button {
                                Task { await store.requestEmailCode(email: email) }
                            } label: {
                                HStack {
                                    if store.isAuthenticating {
                                        ProgressView()
                                            .tint(palette.accentInk.swiftUIColor)
                                    }
                                    Text("Send sign-in code")
                                        .font(.subheadline.weight(.semibold))
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 13)
                                .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .foregroundStyle(palette.accentInk.swiftUIColor)
                            }
                            .disabled(store.isAuthenticating || email.trimmingCharacters(in: .whitespaces).isEmpty)
                        } else {
                            Text("Sent an 8-character code to \(store.pendingEmail)")
                                .font(.caption)
                                .foregroundStyle(palette.muted.swiftUIColor)

                            TextField("ABCD-EFGH", text: $code)
                                .textInputAutocapitalization(.characters)
                                .autocorrectionDisabled()
                                .font(.system(.body, design: .monospaced))
                                .padding(13)
                                .background(palette.bg.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .overlay(RoundedRectangle(cornerRadius: 12).stroke(palette.border.swiftUIColor, lineWidth: 1))
                                .foregroundStyle(palette.ink.swiftUIColor)

                            HStack(spacing: 10) {
                                Button("Back") {
                                    store.pendingChallengeId = nil
                                    code = ""
                                }
                                .font(.subheadline.weight(.medium))
                                .padding(.horizontal, 16)
                                .padding(.vertical, 12)
                                .background(palette.elevated.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                .foregroundStyle(palette.ink.swiftUIColor)

                                Button {
                                    Task { await store.verifyEmailCode(code: code) }
                                } label: {
                                    Text("Verify & Continue")
                                        .font(.subheadline.weight(.semibold))
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 12)
                                        .background(palette.accent.swiftUIColor, in: RoundedRectangle(cornerRadius: 12))
                                        .foregroundStyle(palette.accentInk.swiftUIColor)
                                }
                                .disabled(store.isAuthenticating || code.trimmingCharacters(in: .whitespaces).isEmpty)
                            }
                        }

                        if let err = store.authError {
                            HStack(spacing: 6) {
                                Image(systemName: "exclamationmark.triangle.fill")
                                    .font(.caption)
                                Text(err)
                                    .font(.caption)
                            }
                            .foregroundStyle(palette.dangerInk.swiftUIColor)
                            .padding(10)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(palette.dangerBg.swiftUIColor, in: RoundedRectangle(cornerRadius: 10))
                        }
                    }
                    .padding(18)
                    .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 18))
                    .overlay(RoundedRectangle(cornerRadius: 18).stroke(palette.border.swiftUIColor, lineWidth: 1))

                    // Divider
                    HStack(spacing: 12) {
                        Rectangle().fill(palette.border.swiftUIColor).frame(height: 1)
                        Text("or continue with")
                            .font(.caption.weight(.medium))
                            .foregroundStyle(palette.muted.swiftUIColor)
                        Rectangle().fill(palette.border.swiftUIColor).frame(height: 1)
                    }

                    // OAuth Providers via ASWebAuthenticationSession
                    VStack(spacing: 10) {
                        oauthButton(title: "Continue with Apple", icon: "apple.logo", provider: "apple")
                        oauthButton(title: "Continue with Google", icon: "globe", provider: "google")
                        oauthButton(title: "Continue with GitHub", icon: "chevron.left.forwardslash.chevron.right", provider: "github")
                    }

                    Text("Encrypted end to end over eigna:// protocol. Session credentials stay in your iOS Keychain.")
                        .font(.caption2)
                        .multilineTextAlignment(.center)
                        .foregroundStyle(palette.muted.swiftUIColor)
                        .padding(.top, 8)
                }
                .padding(.horizontal, 20)
                .padding(.bottom, 32)
            }
        }
    }

    private func oauthButton(title: String, icon: String, provider: String) -> some View {
        Button {
            Task { await store.signInWithBrowserProvider(provider) }
        } label: {
            HStack(spacing: 10) {
                Image(systemName: icon)
                    .font(.body.weight(.semibold))
                    .frame(width: 22)
                Text(title)
                    .font(.subheadline.weight(.semibold))
                Spacer()
                Image(systemName: "arrow.up.right")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(palette.muted.swiftUIColor)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 14)
            .background(palette.surface.swiftUIColor, in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(palette.border.swiftUIColor, lineWidth: 1))
            .foregroundStyle(palette.ink.swiftUIColor)
        }
        .disabled(store.isAuthenticating)
    }
}
