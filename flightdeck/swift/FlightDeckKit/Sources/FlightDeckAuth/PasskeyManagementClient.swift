import AuthgateKit
import Foundation

/// Lists, adds and deletes the passkeys of the signed-in account, without a web page.
///
/// The access token is enough to read the list. Every change also needs an answer from a passkey the
/// account already has, for a challenge that is good for this one change.
public struct PasskeyManagementClient: Sendable {
    public typealias Confirm = @Sendable (WebAuthnRequestOptions) async throws -> WebAuthnAssertionPayload
    public typealias Create = @Sendable (WebAuthnCreationOptions) async throws -> WebAuthnRegistrationPayload

    private let base: URL
    private let userAgent: String
    private let accessToken: @Sendable () async throws -> String
    private let http: @Sendable (URLRequest) async throws -> (Data, URLResponse)

    public init(
        settings: OidcSettings,
        userAgent: String = AuthorizationChallengeClient.defaultUserAgent,
        accessToken: @escaping @Sendable () async throws -> String,
        http: @escaping @Sendable (URLRequest) async throws -> (Data, URLResponse) = { try await URLSession.shared.data(for: $0) }
    ) {
        self.base = AuthorizationChallengeEndpoints(issuer: settings.issuer).passkeysBase
        self.userAgent = userAgent
        self.accessToken = accessToken
        self.http = http
    }

    public func passkeys() async throws -> [AccountPasskey] {
        try await Self.list(from: send(path: nil, body: nil))
    }

    /// Adds a passkey on this device, another one, or whatever else `create` offers the pilot.
    ///
    /// A passkey that was created but is not on the server opens nothing, so it is given to
    /// `reportUnknownCredential`, but only when the server has said that it does not have it.
    public func add(
        name typedName: String,
        confirm: Confirm,
        create: Create,
        reportUnknownCredential: (@Sendable (String, Data) async -> Void)? = nil
    ) async throws -> AddedPasskey {
        let name = PasskeyName.final(typedName)
        // Asked before the pilot answers two prompts for nothing.
        guard try await !passkeys().contains(where: { $0.name == name }) else {
            throw PasskeyManagementError.nameTaken
        }
        let stepUp = try await stepUp(StepUpRequest(operation: "add", passkeyName: nil))
        let assertion = try await confirm(stepUp.options)
        let start = try Self.decode(
            AddStart.self,
            from: await send(path: "add", body: AddRequest(stepUp: stepUp.id, response: assertion.wire))
        )
        let registration = try await create(start.options)
        do {
            let passkeys = try await save(
                AddFinishRequest(registration: start.registration, name: name, response: registration.wire)
            )
            return AddedPasskey(passkeys: passkeys, credentialID: registration.credentialID)
        } catch {
            if let error = error as? PasskeyManagementError, error != .outcomeUnknown {
                await reportUnknownCredential?(start.options.rp.id, registration.credentialID)
            }
            throw error
        }
    }

    /// Deletes a passkey, which also signs out every other device of the account.
    ///
    /// Returns the passkeys that are left. The server keeps the last one.
    public func delete(name: String, confirm: Confirm) async throws -> [AccountPasskey] {
        let stepUp = try await stepUp(StepUpRequest(operation: "delete", passkeyName: name))
        let assertion = try await confirm(stepUp.options)
        do {
            return try await Self.list(
                from: send(
                    path: "delete", body: DeleteRequest(stepUp: stepUp.id, name: name, response: assertion.wire)
                )
            )
        } catch where Self.leavesOutcomeOpen(error) {
            // The server finishes a deletion whose caller has gone.
            guard let left = try? await passkeys(), !left.contains(where: { $0.name == name }) else { throw error }
            return left
        }
    }

    /// Saves the new passkey. An answer that was lost is asked for again: the server refuses the
    /// second request because the name is taken, and the list then has the passkey.
    private func save(_ request: AddFinishRequest) async throws -> [AccountPasskey] {
        do {
            return try await Self.list(from: send(path: "add/finish", body: request))
        } catch where Self.leavesOutcomeOpen(error) {
            do {
                return try await Self.list(from: send(path: "add/finish", body: request))
            } catch {
                guard let present = try? await passkeys() else { throw PasskeyManagementError.outcomeUnknown }
                guard present.contains(where: { $0.name == request.name }) else {
                    throw PasskeyManagementError.refused
                }
                return present
            }
        } catch let PasskeyManagementError.server(status, _) where status == 400 {
            // The one thing about this request that the server can object to is the name.
            throw PasskeyManagementError.nameTaken
        }
    }

    private func stepUp(_ request: StepUpRequest) async throws -> StepUpStart {
        try Self.decode(StepUpStart.self, from: await send(path: "step_up", body: request))
    }

    private func send(path: String?, body: (any Encodable)?) async throws -> Data {
        var request = URLRequest(url: path.map(base.appendingPathComponent) ?? base)
        request.timeoutInterval = 20
        request.cachePolicy = .reloadIgnoringLocalCacheData
        request.setValue(userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue("Bearer \(try await accessToken())", forHTTPHeaderField: "Authorization")
        if let body {
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try JSONEncoder().encode(body)
        }
        let (data, response) = try await http(request)
        let answer = response as? HTTPURLResponse
        let status = answer?.statusCode ?? 0
        guard (200...299).contains(status) else { throw Self.error(status: status, data: data, response: answer) }
        return data
    }

    private static func error(status: Int, data: Data, response: HTTPURLResponse?) -> PasskeyManagementError {
        let wire = try? JSONDecoder().decode(ErrorWireResponse.self, from: data)
        return switch (status, wire?.error) {
        case (401, _): .signInNeeded
        case (404, _): .notAvailable
        case (429, _):
            .tooManyAttempts(
                retryAfterSeconds: AuthorizationChallengeClient.parseRetryAfterSeconds(from: response)
            )
        case (400, "invalid_session"): .expired
        case (400, "access_denied"): .refused
        default: .server(status: status, description: wire?.errorDescription)
        }
    }

    /// Whether the server may have done what was asked although it did not say so.
    private static func leavesOutcomeOpen(_ error: any Error) -> Bool {
        if let error = error as? URLError { return error.code != .cancelled }
        guard case let PasskeyManagementError.server(status, _) = error else { return false }
        return status >= 500
    }

    private static func list(from data: Data) throws -> [AccountPasskey] {
        try decode(PasskeyList.self, from: data).passkeys.sorted { ($0.registered, $0.name) < ($1.registered, $1.name) }
    }

    private static func decode<Value: Decodable>(_: Value.Type, from data: Data) throws -> Value {
        do {
            return try JSONDecoder().decode(Value.self, from: data)
        } catch {
            throw PasskeyManagementError.server(status: 200, description: "The server's answer could not be read.")
        }
    }
}

private struct PasskeyList: Decodable {
    let passkeys: [AccountPasskey]
}

private struct StepUpRequest: Encodable {
    let operation: String
    let passkeyName: String?

    enum CodingKeys: String, CodingKey {
        case operation
        case passkeyName = "passkey_name"
    }
}

private struct StepUpStart: Decodable {
    let id: String
    let options: WebAuthnRequestOptions

    enum CodingKeys: String, CodingKey {
        case id = "step_up"
        case options = "webauthn_request_options"
    }
}

private struct AddRequest: Encodable {
    let stepUp: String
    let response: AssertionWireJSON

    enum CodingKeys: String, CodingKey {
        case stepUp = "step_up"
        case response = "webauthn_response"
    }
}

private struct AddStart: Decodable {
    let registration: String
    let options: WebAuthnCreationOptions

    enum CodingKeys: String, CodingKey {
        case registration
        case options = "webauthn_creation_options"
    }
}

private struct AddFinishRequest: Encodable {
    let registration: String
    let name: String
    let response: RegistrationWireJSON

    enum CodingKeys: String, CodingKey {
        case registration
        case name = "passkey_name"
        case response = "webauthn_registration_response"
    }
}

private struct DeleteRequest: Encodable {
    let stepUp: String
    let name: String
    let response: AssertionWireJSON

    enum CodingKeys: String, CodingKey {
        case stepUp = "step_up"
        case name = "passkey_name"
        case response = "webauthn_response"
    }
}
