import Foundation
import Network

/// A user's Mac or Windows computer running Eigna Bots with Remote Mobile Access (Tailscale) enabled.
public struct ConnectedComputer: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var name: String
    public var hostPort: String
    public var token: String
    public var isOnline: Bool
    public var lastStatus: String?

    public init(
        id: String = UUID().uuidString,
        name: String,
        hostPort: String,
        token: String,
        isOnline: Bool = false,
        lastStatus: String? = nil
    ) {
        self.id = id
        self.name = name
        self.hostPort = hostPort
        self.token = token
        self.isOnline = isOnline
        self.lastStatus = lastStatus
    }
}

public enum RemoteComputerError: Error, LocalizedError, Equatable, Sendable {
    case invalidEndpoint(String)
    case connectionFailed(String)
    case unauthorized
    case protocolError(String)
    case timeout

    public var errorDescription: String? {
        switch self {
        case .invalidEndpoint(let ep):
            return "Invalid host:port '\(ep)'. Example: 100.64.0.10:17945"
        case .connectionFailed(let msg):
            return "Could not connect to computer: \(msg)"
        case .unauthorized:
            return "ACP token rejected by your computer. Copy the latest token from Desktop Settings."
        case .protocolError(let msg):
            return msg
        case .timeout:
            return "Connection timed out. Check Tailscale and Remote Mobile Access in Desktop Settings."
        }
    }
}

public struct RemoteComputerReply: Equatable, Sendable {
    public let reply: String
    public let reasoningContent: String?
    public let modelId: String?
}

/// Pure Swift `Network.framework` TCP JSON-RPC 2.0 client talking directly to Desktop's ACP v1
/// TCP endpoint over Tailscale/LAN with the 256-bit ACP bearer token (Herdr-style bridge).
public enum RemoteComputerClient {
    public static func parseHostPort(_ raw: String) -> (host: String, port: UInt16)? {
        let trimmed = raw
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "tcp://", with: "")
            .replacingOccurrences(of: "http://", with: "")
            .replacingOccurrences(of: "https://", with: "")
        guard let colonIdx = trimmed.lastIndex(of: ":") else {
            return nil
        }
        let host = String(trimmed[..<colonIdx]).trimmingCharacters(in: .whitespacesAndNewlines)
        let portStr = String(trimmed[trimmed.index(after: colonIdx)...]).trimmingCharacters(in: .whitespacesAndNewlines)
        guard !host.isEmpty, let port = UInt16(portStr), port > 0 else {
            return nil
        }
        return (host, port)
    }

    public static func testConnection(computer: ConnectedComputer) async throws -> String {
        let resp = try await sendRPC(
            hostPort: computer.hostPort,
            token: computer.token,
            method: "initialize",
            params: ["authToken": computer.token]
        )
        let agentInfo = resp["agentInfo"] as? [String: Any]
        let version = (agentInfo?["version"] as? String) ?? "ACP v1"
        return "Connected · Eigna Bots v\(version)"
    }

    public static func listBots(computer: ConnectedComputer) async throws -> [BotProfile] {
        let resp = try await sendRPC(
            hostPort: computer.hostPort,
            token: computer.token,
            method: "bots.list",
            params: ["authToken": computer.token]
        )
        let rawList = (resp["topLevelBots"] as? [[String: Any]]) ?? []
        return rawList.compactMap { item -> BotProfile? in
            guard let id = (item["id"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !id.isEmpty,
                  let name = (item["name"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !name.isEmpty else { return nil }
            let role = (item["role"] as? String) ?? "Computer Bot"
            let status = (item["status"] as? String) ?? "idle"
            let modelId = (item["modelId"] as? String) ?? "eigna-base"
            let isOrch = (item["isOrchestrator"] as? Bool) ?? false
            return BotProfile(
                id: "remote:\(computer.id):\(id)",
                name: name,
                role: role,
                status: status,
                modelId: modelId,
                systemPrompt: "",
                runtimeMode: .local,
                cloudVMState: "remote",
                isOrchestrator: isOrch,
                pinned: false,
                unreadCount: 0,
                voiceId: "eigna-aria",
                reasoningEffort: .medium,
                skills: [],
                avatarSymbol: "desktopcomputer",
                parentBotId: nil,
                remoteComputerId: computer.id,
                remoteComputerName: computer.name,
                remoteBotId: id
            )
        }
    }

    public static func sendMessage(
        computer: ConnectedComputer,
        remoteBotId: String,
        text: String
    ) async throws -> RemoteComputerReply {
        let resp = try await sendRPC(
            hostPort: computer.hostPort,
            token: computer.token,
            method: "chat.send",
            params: [
                "authToken": computer.token,
                "botId": remoteBotId,
                "text": text,
            ],
            timeoutSeconds: 90
        )
        let reply = (resp["reply"] as? String) ?? ""
        let thinking = resp["thinking"] as? String
        let modelId = resp["modelId"] as? String
        return RemoteComputerReply(reply: reply, reasoningContent: thinking, modelId: modelId)
    }

    // MARK: - Low-level JSON-RPC over TCP

    private static func sendRPC(
        hostPort: String,
        token: String,
        method: String,
        params: [String: Any],
        timeoutSeconds: UInt64 = 12
    ) async throws -> [String: Any] {
        guard let (host, portNum) = parseHostPort(hostPort),
              let nwPort = NWEndpoint.Port(rawValue: portNum) else {
            throw RemoteComputerError.invalidEndpoint(hostPort)
        }
        let cleanToken = token.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanToken.isEmpty else {
            throw RemoteComputerError.unauthorized
        }

        let reqObj: [String: Any] = [
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        ]
        let reqData = try JSONSerialization.data(withJSONObject: reqObj)
        var wire = Data("X-Eigna-Acp-Token: \(cleanToken)\n".utf8)
        wire.append(reqData)
        wire.append(0x0A)
        let immutablePayload = wire

        let resultData = try await withThrowingTaskGroup(of: Data.self) { group in
            group.addTask {
                try await performTCPExchange(host: host, port: nwPort, payload: immutablePayload)
            }
            group.addTask {
                try await Task.sleep(nanoseconds: timeoutSeconds * 1_000_000_000)
                throw RemoteComputerError.timeout
            }
            let first = try await group.next()!
            group.cancelAll()
            return first
        }
        guard let obj = try JSONSerialization.jsonObject(with: resultData) as? [String: Any] else {
            throw RemoteComputerError.protocolError("Invalid JSON response from computer.")
        }
        return obj
    }

    private static func performTCPExchange(
        host: String,
        port: NWEndpoint.Port,
        payload: Data
    ) async throws -> Data {
        let queue = DispatchQueue(label: "ai.eigna.bots.remote-acp.\(UUID().uuidString)")
        let connection = NWConnection(host: NWEndpoint.Host(host), port: port, using: .tcp)

        return try await withCheckedThrowingContinuation { continuation in
            let stateBox = ExchangeStateBox(continuation: continuation, connection: connection)

            connection.stateUpdateHandler = { state in
                switch state {
                case .ready:
                    connection.send(content: payload, completion: .contentProcessed { err in
                        if let err {
                            stateBox.finish(with: .failure(RemoteComputerError.connectionFailed(err.localizedDescription)))
                            return
                        }
                        receiveNextLine(connection: connection, stateBox: stateBox)
                    })
                case .failed(let err):
                    stateBox.finish(with: .failure(RemoteComputerError.connectionFailed(err.localizedDescription)))
                case .cancelled:
                    stateBox.finish(with: .failure(RemoteComputerError.connectionFailed("Connection cancelled.")))
                default:
                    break
                }
            }
            connection.start(queue: queue)
        }
    }

    private static func receiveNextLine(connection: NWConnection, stateBox: ExchangeStateBox) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65536) { data, _, isComplete, err in
            if let err {
                stateBox.finish(with: .failure(RemoteComputerError.connectionFailed(err.localizedDescription)))
                return
            }
            if let data, !data.isEmpty {
                stateBox.append(data)
                while let line = stateBox.popLine() {
                    let trimmed = line.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !trimmed.isEmpty,
                          let lineData = trimmed.data(using: .utf8),
                          let obj = try? JSONSerialization.jsonObject(with: lineData) as? [String: Any] else {
                        continue
                    }
                    // Skip server notifications (no "id" or has "method") and wait for the JSON-RPC response.
                    if obj["method"] != nil && obj["result"] == nil && obj["error"] == nil {
                        continue
                    }
                    if let errObj = obj["error"] as? [String: Any] {
                        let code = errObj["code"] as? Int ?? -32603
                        let msg = errObj["message"] as? String ?? "Remote computer returned an error."
                        if code == -32001 {
                            stateBox.finish(with: .failure(RemoteComputerError.unauthorized))
                        } else {
                            stateBox.finish(with: .failure(RemoteComputerError.protocolError(msg)))
                        }
                        return
                    }
                    if let result = obj["result"] as? [String: Any],
                       let encoded = try? JSONSerialization.data(withJSONObject: result) {
                        stateBox.finish(with: .success(encoded))
                        return
                    }
                }
            }
            if isComplete {
                stateBox.finish(with: .failure(RemoteComputerError.protocolError("Connection closed before response.")))
            } else {
                receiveNextLine(connection: connection, stateBox: stateBox)
            }
        }
    }
}

private final class ExchangeStateBox: @unchecked Sendable {
    private let lock = NSLock()
    private var finished = false
    private var buffer = Data()
    private let continuation: CheckedContinuation<Data, Error>
    private let connection: NWConnection

    init(continuation: CheckedContinuation<Data, Error>, connection: NWConnection) {
        self.continuation = continuation
        self.connection = connection
    }

    func append(_ data: Data) {
        lock.lock()
        buffer.append(data)
        lock.unlock()
    }

    func popLine() -> String? {
        lock.lock()
        defer { lock.unlock() }
        guard let nlIdx = buffer.firstIndex(of: 0x0A) else { return nil }
        let lineData = buffer.subdata(in: buffer.startIndex..<nlIdx)
        buffer.removeSubrange(buffer.startIndex...nlIdx)
        return String(data: lineData, encoding: .utf8)
    }

    func finish(with result: Result<Data, Error>) {
        lock.lock()
        guard !finished else {
            lock.unlock()
            return
        }
        finished = true
        lock.unlock()
        connection.cancel()
        continuation.resume(with: result)
    }
}
