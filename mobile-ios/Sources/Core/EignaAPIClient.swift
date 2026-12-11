import CryptoKit
import Foundation

public struct EignaAuthCredentials: Equatable, Sendable {
    public var sessionCookie: String?
    public var apiKey: String?

    public init(sessionCookie: String? = nil, apiKey: String? = nil) {
        self.sessionCookie = sessionCookie
        self.apiKey = apiKey
    }

    public var hasCredentials: Bool {
        !(sessionCookie?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
            || !(apiKey?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
    }
}

public enum EignaAPIError: Error, LocalizedError, Equatable, Sendable {
    case unauthorized
    case invalidURL(String)
    case forbiddenModel(String)
    case httpError(status: Int, code: String, message: String)
    case decodingError(String)
    case invalidResponse(String)

    public var errorDescription: String? {
        switch self {
        case .unauthorized:
            return "Your Eigna session expired. Sign in to continue."
        case .invalidURL(let url):
            return "Invalid URL: \(url)"
        case .forbiddenModel(let msg):
            return msg
        case .httpError(_, _, let message):
            return message
        case .decodingError(let msg):
            return "Could not decode gateway response: \(msg)"
        case .invalidResponse(let msg):
            return msg
        }
    }
}

public struct PKCEPair: Equatable, Sendable {
    public let verifier: String
    public let challenge: String
}

public struct ChatStreamDelta: Equatable, Sendable {
    public let content: String
    public let reasoningContent: String?
}

public enum ParsedAuthCallback: Equatable, Sendable {
    case handoff(handoffId: String)
    case error(String)
}

/// Pure Swift 6 `URLSession` async/await client for `https://api.eigna.ai`.
public final class EignaAPIClient: Sendable {
    public static let defaultGatewayURL = "https://api.eigna.ai"
    public static let protocolHeaderName = "X-Eigna-Protocol"
    public static let protocolVersion = "eigna/1"
    public static let clientOriginHeaderName = "X-Eigna-Origin"
    public static let clientOriginValue = "eigna-bots-ios"
    public static let webOriginHeaderValue = "https://app.eigna.ai"
    public static let mobileAuthReturnId = "mobile"
    public static let mobileAuthCallbackScheme = "eigna"
    public static let mobilePluginOAuthRedirectURI = "eigna-bots://oauth/callback"
    public static let mcpProtocolVersion = "2025-03-26"

    public let baseURL: String
    private let session: URLSession

    public init(baseURL: String = EignaAPIClient.defaultGatewayURL, session: URLSession = .shared) {
        var clean = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
        while clean.hasSuffix("/") { clean.removeLast() }
        if clean.hasSuffix("/v1") { clean = String(clean.dropLast(3)) }
        self.baseURL = clean.isEmpty ? Self.defaultGatewayURL : clean
        self.session = session
    }

    // MARK: - PKCE & Cookie Helpers

    public static func generatePKCES256() -> PKCEPair {
        var bytes = [UInt8](repeating: 0, count: 48)
        _ = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        let verifier = base64URLEncode(Data(bytes))
        let challenge = pkceS256Challenge(verifier: verifier)
        return PKCEPair(verifier: verifier, challenge: challenge)
    }

    public static func pkceS256Challenge(verifier: String) -> String {
        let digest = SHA256.hash(data: Data(verifier.utf8))
        return base64URLEncode(Data(digest))
    }

    public static func base64URLEncode(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    public static func extractSessionCookie(from response: HTTPURLResponse) -> String? {
        let rawHeaders = response.allHeaderFields
        var candidates: [String] = []
        for (key, value) in rawHeaders {
            if String(describing: key).lowercased() == "set-cookie" {
                candidates.append(String(describing: value))
            }
        }
        return extractSessionCookie(fromSetCookieHeaders: candidates)
    }

    public static func extractSessionCookie(fromSetCookieHeaders headers: [String]) -> String? {
        var fallback: String?
        for raw in headers {
            // Split multiple cookies carefully on comma not inside Expires date
            let parts = raw.components(separatedBy: ";")
            guard let pair = parts.first?.trimmingCharacters(in: .whitespacesAndNewlines),
                  let eq = pair.firstIndex(of: "=") else { continue }
            let name = String(pair[..<eq]).trimmingCharacters(in: .whitespaces)
            let value = String(pair[pair.index(after: eq)...]).trimmingCharacters(in: .whitespaces)
            guard !name.isEmpty, !value.isEmpty else { continue }
            if name == "__Host-eigna" || name == "eigna-local" {
                return pair
            }
            if fallback == nil {
                fallback = pair
            }
        }
        return fallback
    }

    // MARK: - Request Builder

    private func makeRequest(
        path: String,
        method: String,
        auth: EignaAuthCredentials? = nil,
        body: Data? = nil,
        accept: String = "application/json",
        extraHeaders: [String: String] = [:]
    ) throws -> URLRequest {
        let full = path.hasPrefix("http") ? path : "\(baseURL)\(path)"
        guard let url = URL(string: full) else {
            throw EignaAPIError.invalidURL(full)
        }
        var req = URLRequest(url: url)
        req.httpMethod = method
        // Never allow URLSession's shared HTTPCookieStorage to override our explicit Cookie header
        // with a stale session cookie from a previous organization.
        req.httpShouldHandleCookies = false
        req.setValue(accept, forHTTPHeaderField: "Accept")
        req.setValue(Self.protocolVersion, forHTTPHeaderField: Self.protocolHeaderName)
        req.setValue(Self.clientOriginValue, forHTTPHeaderField: Self.clientOriginHeaderName)
        req.setValue(Self.webOriginHeaderValue, forHTTPHeaderField: "Origin")
        if let body {
            req.httpBody = body
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        if let auth {
            if let key = auth.apiKey?.trimmingCharacters(in: .whitespacesAndNewlines), !key.isEmpty {
                req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
            } else if let cookie = auth.sessionCookie?.trimmingCharacters(in: .whitespacesAndNewlines), !cookie.isEmpty {
                req.setValue(cookie, forHTTPHeaderField: "Cookie")
            }
        }
        for (k, v) in extraHeaders {
            req.setValue(v, forHTTPHeaderField: k)
        }
        return req
    }

    private func execute(_ request: URLRequest) async throws -> (Data, HTTPURLResponse) {
        let (data, response) = try await session.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw EignaAPIError.invalidResponse("Non-HTTP response received.")
        }
        return (data, http)
    }

    private func parseHTTPError(status: Int, data: Data) -> EignaAPIError {
        if status == 401 {
            return .unauthorized
        }
        var code = "http_\(status)"
        var message = "Gateway returned HTTP \(status)."
        if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
            if let errObj = json["error"] as? [String: Any] {
                if let c = errObj["code"] as? String, !c.isEmpty { code = c }
                if let m = errObj["message"] as? String, !m.isEmpty { message = m }
            } else if let errStr = json["error"] as? String, !errStr.isEmpty {
                code = errStr
            }
            if let m = json["message"] as? String, !m.isEmpty {
                message = m
            }
        }
        return .httpError(
            status: status,
            code: code,
            message: CloudVMPointerMath.sanitizeCloudVMProviderOutput(message)
        )
    }

    // MARK: - Auth Endpoints

    /// Sends a one-time email sign-in code (`POST /auth/start`).
    public func requestEmailCode(email: String) async throws -> EmailCodeStartResponse {
        let payload = try JSONSerialization.data(withJSONObject: ["email": email.trimmingCharacters(in: .whitespacesAndNewlines)])
        let req = try makeRequest(path: "/auth/start", method: "POST", body: payload)
        let (data, http) = try await execute(req)
        guard (200...299).contains(http.statusCode) else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(EmailCodeStartResponse.self, from: data)
    }

    /// Verifies the one-time email code (`POST /auth/verify`) and returns the session cookie.
    public func verifyEmailCode(challengeId: String, code: String) async throws -> String {
        let payload = try JSONSerialization.data(withJSONObject: [
            "challenge_id": challengeId.trimmingCharacters(in: .whitespacesAndNewlines),
            "code": code.trimmingCharacters(in: .whitespacesAndNewlines),
        ])
        let req = try makeRequest(path: "/auth/verify", method: "POST", body: payload)
        let (data, http) = try await execute(req)
        guard (200...299).contains(http.statusCode) else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        guard let cookie = Self.extractSessionCookie(from: http) else {
            throw EignaAPIError.invalidResponse("Verification succeeded without a session cookie.")
        }
        return cookie
    }

    /// Starts PKCE mobile OAuth handoff (`POST /auth/handoffs/start`) with `return_id: "mobile"`
    /// so `api.eigna.ai` + `app.eigna.ai` redirect back to `eigna://auth/callback?handoff_id=...`.
    public func startAuthHandoff(
        codeChallenge: String,
        returnId: String = EignaAPIClient.mobileAuthReturnId
    ) async throws -> HandoffStartResponse {
        let payload = try JSONSerialization.data(withJSONObject: [
            "app_id": "corpo_web",
            "return_id": returnId,
            "code_challenge": codeChallenge,
            "code_challenge_method": "S256",
        ])
        let req = try makeRequest(path: "/auth/handoffs/start", method: "POST", body: payload)
        let (data, http) = try await execute(req)
        guard http.statusCode == 201 || http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(HandoffStartResponse.self, from: data)
    }

    /// Parses `eigna://auth/callback?handoff_id=...` (or `eigna-bots://auth/callback?handoff_id=...`)
    /// returned by `ASWebAuthenticationSession` or Safari `.onOpenURL`.
    public static func parseAuthCallbackURL(_ url: URL) -> ParsedAuthCallback? {
        let scheme = url.scheme?.lowercased() ?? ""
        let host = url.host?.lowercased() ?? ""
        let path = url.path.lowercased()
        guard (scheme == "eigna" || scheme == "eigna-bots"),
              host == "auth",
              path == "/callback" || path == "/callback/",
              let components = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return nil
        }
        let items = components.queryItems ?? []
        func val(_ name: String) -> String? {
            items.first(where: { $0.name == name })?.value?.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        if let error = val("error_description") ?? val("error"), !error.isEmpty {
            return .error(error)
        }
        guard let handoffId = val("handoff_id"), !handoffId.isEmpty else {
            return nil
        }
        return .handoff(handoffId: handoffId)
    }

    /// Exchanges completed browser handoff (`POST /auth/handoffs/exchange`).
    public func exchangeAuthHandoff(handoffId: String, codeVerifier: String) async throws -> HandoffExchangeOutcome {
        let payload = try JSONSerialization.data(withJSONObject: [
            "handoff_id": handoffId,
            "app_id": "corpo_web",
            "code_verifier": codeVerifier,
        ])
        let req = try makeRequest(path: "/auth/handoffs/exchange", method: "POST", body: payload)
        let (data, http) = try await execute(req)
        if http.statusCode == 202 {
            let json = (try? JSONSerialization.jsonObject(with: data) as? [String: Any]) ?? [:]
            return .pending(
                status: json["status"] as? String ?? "pending",
                expiresAt: json["expires_at"] as? String ?? ""
            )
        }
        if http.statusCode == 403 {
            let err = parseHTTPError(status: 403, data: data)
            if case .httpError(_, let code, let message) = err {
                return .refused(code: code, message: message)
            }
            return .refused(code: "denied", message: "This account does not have access yet.")
        }
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        let account = try Self.parseSessionAccount(from: data)
        let cookie = Self.extractSessionCookie(from: http)
        return .complete(account: account, sessionCookie: cookie)
    }

    public func fetchSession(auth: EignaAuthCredentials) async throws -> EignaAccount {
        let req = try makeRequest(path: "/auth/session", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try Self.parseSessionAccount(from: data)
    }

    public func buildSwitchOrgRequest(auth: EignaAuthCredentials, orgSlug: String) throws -> URLRequest {
        let payload = try JSONSerialization.data(withJSONObject: ["org_slug": orgSlug.trimmingCharacters(in: .whitespacesAndNewlines)])
        return try makeRequest(
            path: "/auth/switch-org",
            method: "POST",
            auth: auth,
            body: payload,
            extraHeaders: ["Origin": Self.webOriginHeaderValue]
        )
    }

    public func switchOrg(auth: EignaAuthCredentials, orgSlug: String) async throws -> (EignaAccount, String?) {
        let req = try buildSwitchOrgRequest(auth: auth, orgSlug: orgSlug)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        let account = try Self.parseSessionAccount(from: data)
        return (account, Self.extractSessionCookie(from: http))
    }

    public func logout(auth: EignaAuthCredentials) async throws {
        let req = try makeRequest(path: "/auth/logout", method: "POST", auth: auth)
        _ = try? await execute(req)
    }

    public static func parseSessionAccount(from data: Data) throws -> EignaAccount {
        guard let root = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw EignaAPIError.decodingError("Session JSON is not an object.")
        }
        let session = (root["session"] as? [String: Any]) ?? root
        let orgId = ((session["org_id"] ?? session["orgId"]) as? String)?.trimmingCharacters(in: .whitespaces) ?? ""
        let orgSlug = ((session["org_slug"] ?? session["orgSlug"]) as? String)?.trimmingCharacters(in: .whitespaces) ?? ""
        let orgName = ((session["org_display_name"] ?? session["orgDisplayName"]) as? String)?.trimmingCharacters(in: .whitespaces)
            ?? (orgSlug.isEmpty ? "Workspace" : orgSlug)
        let orgLogoUrl = ((session["org_logo_url"] ?? session["orgLogoUrl"] ?? session["logo_url"] ?? session["logoUrl"]) as? String)?
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let user = (session["user"] as? [String: Any]) ?? [:]
        let userId = (user["id"] as? String) ?? ""
        let email = (user["email"] as? String) ?? ""
        let name = (user["name"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
        let role = (user["role"] as? String) ?? "member"
        guard !orgId.isEmpty, !email.isEmpty else {
            throw EignaAPIError.decodingError("Session payload missed org_id or user.email.")
        }

        var memberships: [EignaMembership] = []
        if let rawList = session["memberships"] as? [[String: Any]] {
            for item in rawList {
                let mid = (item["org_id"] ?? item["orgId"]) as? String ?? ""
                guard !mid.isEmpty else { continue }
                let mslug = (item["org_slug"] ?? item["orgSlug"]) as? String ?? ""
                let mname = (item["org_display_name"] ?? item["orgDisplayName"]) as? String ?? mslug
                let msector = (item["org_sector"] ?? item["orgSector"]) as? String ?? ""
                let mrole = item["role"] as? String ?? "member"
                let mlogo = (item["org_logo_url"] ?? item["orgLogoUrl"] ?? item["logo_url"] ?? item["logoUrl"]) as? String
                memberships.append(EignaMembership(
                    orgId: mid,
                    orgSlug: mslug,
                    orgDisplayName: mname,
                    orgSector: msector,
                    role: mrole,
                    orgLogoUrl: mlogo
                ))
            }
        }
        return EignaAccount(
            userId: userId,
            email: email,
            name: (name?.isEmpty == false) ? name : nil,
            role: role,
            orgId: orgId,
            orgSlug: orgSlug,
            orgName: orgName,
            orgLogoUrl: (orgLogoUrl?.isEmpty == false) ? orgLogoUrl : nil,
            approved: true,
            memberships: memberships
        )
    }

    // MARK: - Billing & Trial (B18)

    public func fetchCloudBillingStatus(auth: EignaAuthCredentials) async throws -> CloudBillingStatus {
        let req = try makeRequest(path: "/v1/billing/cloud/status", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudBillingStatus.self, from: data)
    }

    public func createBillingPortalSession(
        auth: EignaAuthCredentials,
        returnUrl: String = "https://app.eigna.ai/billing/cloud"
    ) async throws -> CloudBillingPortalResponse {
        let payload = try JSONSerialization.data(withJSONObject: ["return_url": returnUrl])
        let req = try makeRequest(path: "/v1/billing/cloud/portal", method: "POST", auth: auth, body: payload)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudBillingPortalResponse.self, from: data)
    }

    // MARK: - Models & Streaming Chat Completions

    public func fetchModels(auth: EignaAuthCredentials) async throws -> [EignaModelItem] {
        let req = try makeRequest(path: "/v1/models", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try Self.parseModelsResponse(from: data)
    }

    public static func parseModelsResponse(from data: Data) throws -> [EignaModelItem] {
        let parsed = try JSONSerialization.jsonObject(with: data)
        let list: [[String: Any]]
        if let arr = parsed as? [[String: Any]] {
            list = arr
        } else if let obj = parsed as? [String: Any], let arr = (obj["data"] ?? obj["models"]) as? [[String: Any]] {
            list = arr
        } else {
            throw EignaAPIError.decodingError("Unexpected /v1/models response shape.")
        }

        var items: [EignaModelItem] = []
        for item in list {
            let id = ((item["id"] ?? item["name"]) as? String)?.trimmingCharacters(in: .whitespaces) ?? ""
            guard !id.isEmpty else { continue }
            let idLower = id.lowercased()
            let variant = (item["variant"] as? String)?.lowercased() ?? ""
            let packKind = (item["pack_kind"] as? String)?.lowercased() ?? ""
            let business = (item["business"] as? String)?.trimmingCharacters(in: .whitespaces)
            let kindRaw = (item["kind"] as? String) ?? business ?? "eigna"
            let version = (item["version"] as? String) ?? "v1"
            let tier: ModelTier
            if idLower == "eigna-base" || variant == "base" || variant == "shared-base" || kindRaw.lowercased() == "base" {
                tier = .base
            } else if packKind == "custom" {
                tier = .custom
            } else {
                tier = .company
            }

            let readinessStr: String
            if let s = item["readiness"] as? String {
                readinessStr = s.lowercased()
            } else if let obj = item["readiness"] as? [String: Any], let s = obj["state"] as? String {
                readinessStr = s.lowercased()
            } else if let s = item["serving_state"] as? String {
                readinessStr = s.lowercased()
            } else if let s = item["status"] as? String {
                readinessStr = s.lowercased()
            } else {
                readinessStr = "ready"
            }

            let status: ModelReadiness
            if readinessStr.contains("warm") || readinessStr.contains("pending") {
                status = .warming
            } else if readinessStr.contains("asleep") || readinessStr.contains("sleep") {
                status = .asleep
            } else if readinessStr.contains("learn") {
                status = .learning
            } else {
                status = .ready
            }

            let name = (item["name"] as? String)?.trimmingCharacters(in: .whitespaces)
            let displayName = (name?.isEmpty == false) ? name! : (idLower == "eigna-base" ? "Eigna Base" : id)
            let ownedBy = (item["owned_by"] as? String)?.lowercased()
            let uri = tier == .base ? "eigna://base/\(idLower)" : (ownedBy.map { "eigna://org/\($0)/model/\(idLower)" } ?? "eigna://base/\(idLower)")

            var hardware: ModelHardwareTelemetry? = nil
            if let hwObj = item["hardware"] as? [String: Any],
               let hwData = try? JSONSerialization.data(withJSONObject: hwObj),
               let decodedHw = try? JSONDecoder().decode(ModelHardwareTelemetry.self, from: hwData),
               (!decodedHw.gpuName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                   || !decodedHw.machineId.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty) {
                hardware = decodedHw
            }

            let baseModels = Self.extractBaseModels(from: item)

            items.append(EignaModelItem(
                id: id,
                name: displayName,
                kind: business ?? kindRaw,
                status: status,
                version: version,
                tier: tier,
                protocolUri: uri,
                hardware: hardware,
                baseModels: baseModels
            ))
        }

        let rank: [ModelTier: Int] = [.base: 0, .company: 1, .custom: 2]
        return items.sorted { lhs, rhs in
            let r0 = rank[lhs.tier] ?? 9
            let r1 = rank[rhs.tier] ?? 9
            if r0 != r1 { return r0 < r1 }
            if lhs.id == "eigna-base" { return true }
            if rhs.id == "eigna-base" { return false }
            return lhs.name.localizedCaseInsensitiveCompare(rhs.name) == .orderedAscending
        }
    }

    public static func extractBaseModels(from item: [String: Any]) -> [String] {
        var out: [String] = []
        func collect(_ value: Any?) {
            if let arr = value as? [String] {
                for raw in arr {
                    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !trimmed.isEmpty && !out.contains(where: { $0.caseInsensitiveCompare(trimmed) == .orderedSame }) {
                        out.append(trimmed)
                    }
                }
            } else if let str = value as? String {
                for part in str.split(separator: ",") {
                    let trimmed = part.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !trimmed.isEmpty && !out.contains(where: { $0.caseInsensitiveCompare(trimmed) == .orderedSame }) {
                        out.append(trimmed)
                    }
                }
            }
        }
        collect(item["base_models"])
        let hwObj = item["hardware"] as? [String: Any]
        if out.isEmpty { collect(hwObj?["base_models"]) }
        if out.isEmpty { collect(item["base_model"]) }
        if out.isEmpty { collect(hwObj?["base_model"]) }
        return out
    }

    public static func buildChatCompletionPayload(
        modelId: String,
        systemPrompt: String?,
        history: [ChatMessage],
        reasoningEffort: ReasoningEffort,
        stream: Bool
    ) throws -> Data {
        var wireMessages: [[String: Any]] = []
        if let sys = systemPrompt?.trimmingCharacters(in: .whitespacesAndNewlines), !sys.isEmpty {
            wireMessages.append(["role": "system", "content": sys])
        }
        for msg in history.suffix(24) {
            if msg.role == "system" { continue }
            if msg.role == "assistant" {
                let trimmed = msg.content.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed.hasPrefix("Error: HTTP ") || trimmed.hasPrefix("Error: ") { continue }
            }
            if msg.role == "user", !msg.attachments.isEmpty {
                var parts: [[String: Any]] = []
                let text = msg.content.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    ? "Analyze the attached image."
                    : msg.content
                parts.append(["type": "text", "text": text])
                for img in msg.attachments.prefix(4) {
                    parts.append([
                        "type": "image_url",
                        "image_url": ["url": img.dataUri],
                    ])
                }
                wireMessages.append(["role": "user", "content": parts])
            } else if !msg.content.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                wireMessages.append(["role": msg.role, "content": msg.content])
            }
        }
        let effortWire = reasoningEffort == .low ? "low" : (reasoningEffort == .medium ? "medium" : "high")
        let body: [String: Any] = [
            "model": modelId.isEmpty ? "eigna-base" : modelId,
            "messages": wireMessages,
            "reasoning_effort": effortWire,
            "stream": stream,
        ]
        return try JSONSerialization.data(withJSONObject: body)
    }

    public static func parseSSELine(_ rawLine: String) -> ChatStreamDelta? {
        let line = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
        guard line.hasPrefix("data:") else { return nil }
        let payload = String(line.dropFirst(5)).trimmingCharacters(in: .whitespaces)
        guard !payload.isEmpty, payload != "[DONE]",
              let data = payload.data(using: .utf8),
              let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let choices = json["choices"] as? [[String: Any]],
              let first = choices.first else {
            return nil
        }
        let source = (first["delta"] as? [String: Any]) ?? (first["message"] as? [String: Any])
        let content = (source?["content"] as? String) ?? ""
        let reasoning = source?["reasoning_content"] as? String
        if content.isEmpty && (reasoning?.isEmpty ?? true) {
            return nil
        }
        return ChatStreamDelta(content: content, reasoningContent: reasoning)
    }

    /// Streams chat completion tokens from `POST /v1/chat/completions` via native `URLSession.bytes`.
    public func streamChatCompletion(
        auth: EignaAuthCredentials,
        modelId: String,
        systemPrompt: String?,
        history: [ChatMessage],
        reasoningEffort: ReasoningEffort
    ) -> AsyncThrowingStream<ChatStreamDelta, Error> {
        AsyncThrowingStream { continuation in
            let task = Task {
                do {
                    let payload = try Self.buildChatCompletionPayload(
                        modelId: modelId,
                        systemPrompt: systemPrompt,
                        history: history,
                        reasoningEffort: reasoningEffort,
                        stream: true
                    )
                    let req = try makeRequest(
                        path: "/v1/chat/completions",
                        method: "POST",
                        auth: auth,
                        body: payload,
                        accept: "text/event-stream"
                    )
                    let (bytes, response) = try await session.bytes(for: req)
                    guard let http = response as? HTTPURLResponse else {
                        throw EignaAPIError.invalidResponse("Non-HTTP stream response.")
                    }
                    guard http.statusCode == 200 else {
                        var errData = Data()
                        for try await b in bytes { errData.append(b) }
                        throw parseHTTPError(status: http.statusCode, data: errData)
                    }
                    var fallbackBuffer = ""
                    var sawSSE = false
                    for try await line in bytes.lines {
                        if line.trimmingCharacters(in: .whitespaces).hasPrefix("data:") {
                            sawSSE = true
                            if let delta = Self.parseSSELine(line) {
                                continuation.yield(delta)
                            }
                        } else if !sawSSE {
                            fallbackBuffer.append(line)
                        }
                    }
                    if !sawSSE, !fallbackBuffer.isEmpty, let jsonData = fallbackBuffer.data(using: .utf8),
                       let json = try? JSONSerialization.jsonObject(with: jsonData) as? [String: Any],
                       let choices = json["choices"] as? [[String: Any]],
                       let msg = choices.first?["message"] as? [String: Any],
                       let content = msg["content"] as? String {
                        continuation.yield(ChatStreamDelta(
                            content: content,
                            reasoningContent: msg["reasoning_content"] as? String
                        ))
                    }
                    continuation.finish()
                } catch {
                    continuation.finish(throwing: error)
                }
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    // MARK: - Bot Sync (`/v1/bots/sync`)

    public func fetchBotSync(auth: EignaAuthCredentials) async throws -> BotSyncEnvelope {
        let req = try makeRequest(path: "/v1/bots/sync", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(BotSyncEnvelope.self, from: data)
    }

    public func putBotSync(
        auth: EignaAuthCredentials,
        expectedRevision: Int,
        ciphertextB64: String,
        deviceId: String
    ) async throws -> BotSyncPutResponse {
        let payload = try JSONSerialization.data(withJSONObject: [
            "expected_revision": expectedRevision,
            "schema_version": "eigna_bots_sync_v1",
            "ciphertext_b64": ciphertextB64,
            "device_id": deviceId,
        ])
        let req = try makeRequest(path: "/v1/bots/sync", method: "PUT", auth: auth, body: payload)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(BotSyncPutResponse.self, from: data)
    }

    // MARK: - 24/7 Cloud Bot Routines (B19)

    public func listRoutines(auth: EignaAuthCredentials) async throws -> [BotRoutine] {
        let req = try makeRequest(path: "/v1/bots/routines", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(ListBotRoutinesResponse.self, from: data).data
    }

    public func upsertRoutine(
        auth: EignaAuthCredentials,
        routineId: String,
        payload: UpsertBotRoutinePayload
    ) async throws -> BotRoutine {
        let body = try JSONEncoder().encode(payload)
        let encodedId = routineId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? routineId
        let req = try makeRequest(path: "/v1/bots/routines/\(encodedId)", method: "PUT", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(BotRoutine.self, from: data)
    }

    public func deleteRoutine(auth: EignaAuthCredentials, routineId: String) async throws -> DeleteBotRoutineResponse {
        let encodedId = routineId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? routineId
        let req = try makeRequest(path: "/v1/bots/routines/\(encodedId)", method: "DELETE", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(DeleteBotRoutineResponse.self, from: data)
    }

    public func runRoutineNow(auth: EignaAuthCredentials, routineId: String) async throws -> BotRoutineRun {
        let encodedId = routineId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? routineId
        let req = try makeRequest(path: "/v1/bots/routines/\(encodedId)/run", method: "POST", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(BotRoutineRun.self, from: data)
    }

    public func listRoutineRuns(auth: EignaAuthCredentials, routineId: String? = nil, limit: Int = 50) async throws -> [BotRoutineRun] {
        var query = "?limit=\(max(1, min(50, limit)))"
        if let routineId, !routineId.isEmpty {
            let enc = routineId.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? routineId
            query += "&routine_id=\(enc)"
        }
        let req = try makeRequest(path: "/v1/bots/routines/runs\(query)", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(ListBotRoutineRunsResponse.self, from: data).data
    }

    // MARK: - Cloud Bot VMs

    private func assertPermittedCloudVM(botId: String, modelKind: String? = nil, modelId: String? = nil) throws {
        guard CloudVMPointerMath.isValidCloudBotId(botId) else {
            throw EignaAPIError.invalidResponse("Invalid Bot ID.")
        }
        if CloudVMPointerMath.isForbiddenCloudVMModel(modelKind: modelKind, modelId: modelId)
            || CloudVMPointerMath.isForbiddenCloudVMModel(modelKind: nil, modelId: botId) {
            throw EignaAPIError.forbiddenModel(CloudVMPointerMath.cybersecurityCloudBlockedMessage)
        }
    }

    public func listCloudVMs(auth: EignaAuthCredentials) async throws -> [CloudVMView] {
        let req = try makeRequest(path: "/v1/cloud-vms", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        struct Wrapper: Codable { let data: [CloudVMView]? }
        return (try JSONDecoder().decode(Wrapper.self, from: data)).data ?? []
    }

    public func wakeCloudVM(auth: EignaAuthCredentials, botId: String) async throws -> CloudVMView {
        try assertPermittedCloudVM(botId: botId)
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/wake", method: "POST", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMView.self, from: data)
    }

    public func pauseCloudVM(auth: EignaAuthCredentials, botId: String) async throws -> CloudVMView {
        try assertPermittedCloudVM(botId: botId)
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/pause", method: "POST", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMView.self, from: data)
    }

    public func fetchCloudVMScreen(auth: EignaAuthCredentials, botId: String) async throws -> CloudVMScreenSnapshot {
        try assertPermittedCloudVM(botId: botId)
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/screen", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMScreenSnapshot.self, from: data)
    }

    public func sendCloudVMInput(auth: EignaAuthCredentials, botId: String, input: CloudVMInputPayload) async throws -> CloudVMScreenSnapshot {
        try assertPermittedCloudVM(botId: botId)
        let body = try JSONEncoder().encode(input)
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/input", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMScreenSnapshot.self, from: data)
    }

    public func runCloudVMTerminal(auth: EignaAuthCredentials, botId: String, command: String) async throws -> CloudVMTerminalResult {
        try assertPermittedCloudVM(botId: botId)
        let body = try JSONSerialization.data(withJSONObject: ["command": command, "timeout_secs": 20])
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/terminal", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        let raw = try JSONDecoder().decode(CloudVMTerminalResult.self, from: data)
        return CloudVMTerminalResult(
            stdout: CloudVMPointerMath.sanitizeCloudVMProviderOutput(raw.stdout),
            stderr: CloudVMPointerMath.sanitizeCloudVMProviderOutput(raw.stderr),
            exitCode: raw.exitCode,
            cwd: CloudVMPointerMath.sanitizeCloudVMProviderOutput(raw.cwd),
            durationMs: raw.durationMs
        )
    }

    public func openZedInCloudVM(auth: EignaAuthCredentials, botId: String) async throws -> CloudVMExecResult {
        try assertPermittedCloudVM(botId: botId)
        let body = try JSONSerialization.data(withJSONObject: [
            "command": ["sh", "-lc", CloudVMPointerMath.openZedVMCommand],
            "timeout_secs": 15,
        ])
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/exec", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMExecResult.self, from: data)
    }

    public func listCloudVMFiles(auth: EignaAuthCredentials, botId: String, subpath: String? = nil) async throws -> CloudVMFilesResult {
        try assertPermittedCloudVM(botId: botId)
        var path = "/v1/cloud-vms/\(botId)/files"
        if let subpath, !subpath.isEmpty {
            let enc = subpath.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? subpath
            path += "?path=\(enc)"
        }
        let req = try makeRequest(path: path, method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMFilesResult.self, from: data)
    }

    public func clearCloudVMFiles(auth: EignaAuthCredentials, botId: String) async throws {
        try assertPermittedCloudVM(botId: botId)
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/files", method: "DELETE", auth: auth)
        let (data, http) = try await execute(req)
        guard (200...299).contains(http.statusCode) else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
    }

    // MARK: - Native QR Channel Pairing (`/v1/cloud-vms/{bot_id}/channels/*`)

    private func normalizedPairingChannel(_ channel: String) throws -> String {
        let norm = channel.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard norm == "whatsapp" || norm == "signal" || norm == "telegram" else {
            throw EignaAPIError.invalidResponse("Unsupported channel: \(channel)")
        }
        return norm
    }

    public func fetchCloudVMChannels(
        auth: EignaAuthCredentials,
        botId: String
    ) async throws -> CloudVMChannelsResponse {
        try assertPermittedCloudVM(botId: botId)
        let req = try makeRequest(path: "/v1/cloud-vms/\(botId)/channels", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard (200...299).contains(http.statusCode) else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(CloudVMChannelsResponse.self, from: data)
    }

    public func startCloudVMChannelPair(
        auth: EignaAuthCredentials,
        botId: String,
        channel: String,
        forceRefresh: Bool,
        deviceName: String = "Eigna Bots iOS"
    ) async throws -> ChannelState {
        try assertPermittedCloudVM(botId: botId)
        let normChannel = try normalizedPairingChannel(channel)
        let body = try JSONEncoder().encode(
            StartChannelPairRequest(forceRefresh: forceRefresh, deviceName: deviceName)
        )
        let req = try makeRequest(
            path: "/v1/cloud-vms/\(botId)/channels/\(normChannel)/pair",
            method: "POST",
            auth: auth,
            body: body
        )
        let (data, http) = try await execute(req)
        guard (200...299).contains(http.statusCode) else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(ChannelState.self, from: data)
    }

    public func sendCloudVMChannelAction(
        auth: EignaAuthCredentials,
        botId: String,
        channel: String,
        request: ChannelActionRequest
    ) async throws -> ChannelState {
        try assertPermittedCloudVM(botId: botId)
        let normChannel = try normalizedPairingChannel(channel)
        let body = try JSONEncoder().encode(request)
        let req = try makeRequest(
            path: "/v1/cloud-vms/\(botId)/channels/\(normChannel)/action",
            method: "POST",
            auth: auth,
            body: body
        )
        let (data, http) = try await execute(req)
        guard (200...299).contains(http.statusCode) else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(ChannelState.self, from: data)
    }

    // MARK: - Plugins 1-Click OAuth (B17/B19) & Streamable HTTP MCP

    public static func parsePluginOAuthCallbackURL(_ url: URL) -> ParsedPluginOAuthCallback? {
        let scheme = url.scheme?.lowercased() ?? ""
        let host = url.host?.lowercased() ?? ""
        let path = url.path.lowercased()
        let isMobileBotCallback = (scheme == "eigna-bots" && host == "oauth" && path == "/callback")
        let isEignaPluginCallback = (scheme == "eigna" && host == "plugin-oauth" && path == "/callback")
        guard isMobileBotCallback || isEignaPluginCallback,
              let components = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return nil
        }
        let items = components.queryItems ?? []
        func val(_ name: String) -> String? {
            items.first(where: { $0.name == name })?.value?.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        let provider = val("provider")?.lowercased()
        if let error = val("error"), !error.isEmpty {
            return .error(error: error, provider: provider)
        }
        guard let code = val("handoff_code"), !code.isEmpty else { return nil }
        return .handoff(handoffCode: code, provider: provider ?? "plugin", account: val("account"))
    }

    public func fetchPluginOAuthProviders(auth: EignaAuthCredentials) async throws -> [PluginOAuthProviderInfo] {
        let req = try makeRequest(path: "/v1/plugins/oauth/providers", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        struct Wrapper: Codable { let providers: [PluginOAuthProviderInfo]? }
        return (try JSONDecoder().decode(Wrapper.self, from: data)).providers ?? []
    }

    public func startPluginOAuth(
        auth: EignaAuthCredentials,
        provider: String,
        accountLabel: String? = nil,
        redirectUri: String = EignaAPIClient.mobilePluginOAuthRedirectURI
    ) async throws -> PluginOAuthStartResponse {
        var payloadObj: [String: Any] = ["redirect_uri": redirectUri]
        if let label = accountLabel?.trimmingCharacters(in: .whitespacesAndNewlines), !label.isEmpty {
            payloadObj["account_label"] = label
        }
        let body = try JSONSerialization.data(withJSONObject: payloadObj)
        let slug = provider.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let req = try makeRequest(path: "/v1/plugins/oauth/\(slug)/start", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(PluginOAuthStartResponse.self, from: data)
    }

    public func exchangePluginOAuthHandoff(
        auth: EignaAuthCredentials,
        provider: String? = nil,
        handoffCode: String
    ) async throws -> PluginOAuthExchangeResponse {
        let body = try JSONSerialization.data(withJSONObject: ["handoff_code": handoffCode.trimmingCharacters(in: .whitespacesAndNewlines)])
        let path: String
        if let provider, !provider.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            path = "/v1/plugins/oauth/\(provider.lowercased())/exchange"
        } else {
            path = "/v1/plugins/oauth/exchange"
        }
        let req = try makeRequest(path: path, method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(PluginOAuthExchangeResponse.self, from: data)
    }

    public func refreshPluginOAuthToken(
        auth: EignaAuthCredentials,
        provider: String,
        refreshToken: String,
        accountEmail: String? = nil,
        accountLabel: String? = nil
    ) async throws -> PluginOAuthRefreshResponse {
        var obj: [String: Any] = ["refresh_token": refreshToken]
        if let accountEmail { obj["account_email"] = accountEmail }
        if let accountLabel { obj["account_label"] = accountLabel }
        let body = try JSONSerialization.data(withJSONObject: obj)
        let req = try makeRequest(path: "/v1/plugins/oauth/\(provider.lowercased())/refresh", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(PluginOAuthRefreshResponse.self, from: data)
    }

    /// Discovers tools from a Streamable HTTP MCP server (`MCP 2025-03-26`).
    public func discoverMCPTools(endpointUrl: String, bearerToken: String? = nil) async throws -> [MCPToolDescriptor] {
        var headers: [String: String] = ["MCP-Protocol-Version": Self.mcpProtocolVersion]
        if let bearerToken, !bearerToken.isEmpty {
            headers["Authorization"] = "Bearer \(bearerToken)"
        }
        let initBody = try JSONSerialization.data(withJSONObject: [
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": [
                "protocolVersion": Self.mcpProtocolVersion,
                "capabilities": [String: Any](),
                "clientInfo": ["name": "eigna-bots-ios", "version": WhatsNewStore.currentAppVersion],
            ],
        ])
        let initReq = try makeRequest(path: endpointUrl, method: "POST", body: initBody, accept: "application/json, text/event-stream", extraHeaders: headers)
        let (_, initHttp) = try await execute(initReq)
        guard (200...299).contains(initHttp.statusCode) else {
            throw EignaAPIError.httpError(status: initHttp.statusCode, code: "mcp_init_failed", message: "MCP server returned HTTP \(initHttp.statusCode).")
        }
        if let sessionId = initHttp.value(forHTTPHeaderField: "Mcp-Session-Id") {
            headers["Mcp-Session-Id"] = sessionId
        }
        let listBody = try JSONSerialization.data(withJSONObject: [
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": [String: Any](),
        ])
        let listReq = try makeRequest(path: endpointUrl, method: "POST", body: listBody, accept: "application/json, text/event-stream", extraHeaders: headers)
        let (listData, listHttp) = try await execute(listReq)
        guard (200...299).contains(listHttp.statusCode) else {
            throw EignaAPIError.httpError(status: listHttp.statusCode, code: "mcp_list_failed", message: "MCP tools/list returned HTTP \(listHttp.statusCode).")
        }
        return Self.parseMCPToolsList(from: listData)
    }

    public static func parseMCPToolsList(from data: Data) -> [MCPToolDescriptor] {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let result = root["result"] as? [String: Any],
              let tools = result["tools"] as? [[String: Any]] else {
            return []
        }
        return tools.compactMap { item in
            guard let name = item["name"] as? String, !name.isEmpty else { return nil }
            let desc = item["description"] as? String ?? ""
            let annotations = item["annotations"] as? [String: Any]
            let destructive = (annotations?["destructiveHint"] as? Bool) ?? false
            return MCPToolDescriptor(name: name, description: desc, destructiveHint: destructive)
        }
    }

    // MARK: - Org Brand Theme (`/v1/settings/theme`)

    public func fetchOrgTheme(auth: EignaAuthCredentials) async throws -> OrgThemeState {
        let req = try makeRequest(path: "/v1/settings/theme", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(OrgThemeState.self, from: data)
    }

    public func updateOrgTheme(
        auth: EignaAuthCredentials,
        theme: BrandThemePalette?,
        expected: BrandThemePalette?
    ) async throws -> OrgThemeState {
        struct Payload: Encodable {
            let theme: BrandThemePalette?
            let expected: BrandThemePalette?
        }
        let body = try JSONEncoder().encode(Payload(theme: theme, expected: expected))
        let req = try makeRequest(path: "/v1/settings/theme", method: "PUT", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(OrgThemeState.self, from: data)
    }

    // MARK: - Voice (`kata-voice-duplex-v1` & Voice Cloning)

    public func fetchBotVoices(auth: EignaAuthCredentials) async throws -> [BotVoiceProfile] {
        let req = try makeRequest(path: "/v1/bots/voices", method: "GET", auth: auth)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        struct Wrapper: Codable { let voices: [BotVoiceProfile]? }
        let decoded = try JSONDecoder().decode(Wrapper.self, from: data)
        return (decoded.voices?.isEmpty == false) ? decoded.voices! : BotVoiceProfile.builtIn
    }

    public func synthesizeSpeech(auth: EignaAuthCredentials, text: String, voiceId: String) async throws -> BotSpeechResponse {
        let body = try JSONSerialization.data(withJSONObject: [
            "text": String(text.prefix(1200)),
            "voice_id": voiceId,
        ])
        let req = try makeRequest(path: "/v1/bots/voice/speech", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(BotSpeechResponse.self, from: data)
    }

    public func runDuplexVoiceTurn(
        auth: EignaAuthCredentials,
        botName: String,
        voiceId: String,
        messages: [ChatMessage]
    ) async throws -> DuplexVoiceTurnResponse {
        let wireMsgs = messages.suffix(12).compactMap { msg -> [String: String]? in
            guard msg.role == "user" || msg.role == "assistant", !msg.content.isEmpty else { return nil }
            return ["role": msg.role, "content": String(msg.content.prefix(4000))]
        }
        let body = try JSONSerialization.data(withJSONObject: [
            "bot_name": botName,
            "voice_id": voiceId,
            "messages": wireMsgs,
        ])
        let req = try makeRequest(path: "/v1/bots/voice/duplex", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(DuplexVoiceTurnResponse.self, from: data)
    }

    public func cloneVoice(auth: EignaAuthCredentials, name: String, audioBase64: String) async throws -> BotVoiceProfile {
        let body = try JSONSerialization.data(withJSONObject: [
            "name": String(name.prefix(64)),
            "audio_b64": audioBase64,
        ])
        let req = try makeRequest(path: "/v1/bots/voices/clone", method: "POST", auth: auth, body: body)
        let (data, http) = try await execute(req)
        guard http.statusCode == 200 || http.statusCode == 201 else {
            throw parseHTTPError(status: http.statusCode, data: data)
        }
        return try JSONDecoder().decode(BotVoiceProfile.self, from: data)
    }
}
