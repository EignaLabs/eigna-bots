import AuthenticationServices
import SafariServices
import SwiftUI
import UIKit

@MainActor
public final class WebAuthSessionCoordinator: NSObject, ASWebAuthenticationPresentationContextProviding {
    public static let shared = WebAuthSessionCoordinator()
    private var activeSession: ASWebAuthenticationSession?

    public func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        if let keyWindow = scenes.flatMap(\.windows).first(where: \.isKeyWindow) {
            return keyWindow
        }
        return scenes.first?.windows.first ?? ASPresentationAnchor()
    }

    public func startAuthSession(
        url: URL,
        callbackURLScheme: String,
        prefersEphemeral: Bool = false
    ) async throws -> URL {
        try await withCheckedThrowingContinuation { continuation in
            let session = ASWebAuthenticationSession(
                url: url,
                callbackURLScheme: callbackURLScheme
            ) { [weak self] callbackURL, error in
                Task { @MainActor in
                    self?.activeSession = nil
                    if let callbackURL {
                        continuation.resume(returning: callbackURL)
                    } else if let error {
                        continuation.resume(throwing: error)
                    } else {
                        continuation.resume(throwing: EignaAPIError.invalidResponse("Browser sign-in was cancelled."))
                    }
                }
            }
            session.presentationContextProvider = self
            session.prefersEphemeralWebBrowserSession = prefersEphemeral
            self.activeSession = session
            session.start()
        }
    }
}

public struct SafariSheetView: UIViewControllerRepresentable {
    public let url: URL

    public init(url: URL) {
        self.url = url
    }

    public func makeUIViewController(context: Context) -> SFSafariViewController {
        let vc = SFSafariViewController(url: url)
        vc.dismissButtonStyle = .done
        return vc
    }

    public func updateUIViewController(_ uiViewController: SFSafariViewController, context: Context) {}
}
