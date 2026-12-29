import AuthgateKit
import Foundation

public struct AuthorizationChallengeClock: Sendable {
    public let now: @Sendable () -> Date

    public init(now: @escaping @Sendable () -> Date = Date.init) {
        self.now = now
    }

    public static let system = AuthorizationChallengeClock()
}

/// First-party native passkey sign-in and account creation client for Rauthy's
/// `/oidc/authorize_challenge` endpoint (RFC draft-ietf-oauth-first-party-apps-04, `webauthn` profile).
public struct AuthorizationChallengeClient: Sendable {
    public static let defaultUserAgent = "FlightDeck/1.0 (Apple; iPadOS; OIDC)"

    public let settings: OidcSettings
    public let relyingPartyId: String
    public let endpoints: AuthorizationChallengeEndpoints
    public let userAgent: String
    public let authSessionLifetime: TimeInterval
    private let clock: AuthorizationChallengeClock
    private let http: @Sendable (URLRequest) async throws -> (Data, URLResponse)

    public init(
        settings: OidcSettings,
        relyingPartyId: String? = nil,
        userAgent: String = AuthorizationChallengeClient.defaultUserAgent,
        authSessionLifetime: TimeInterval = 5 * 60,
        clock: AuthorizationChallengeClock = .system,
        http: @escaping @Sendable (URLRequest) async throws -> (Data, URLResponse) = { try await URLSession.shared.data(for: $0) }
    ) {
        self.settings = settings
        self.relyingPartyId = relyingPartyId ?? settings.issuer.host ?? ""
        self.endpoints = AuthorizationChallengeEndpoints(issuer: settings.issuer)
        let trimmedUA = userAgent.trimmingCharacters(in: .whitespacesAndNewlines)
        self.userAgent = trimmedUA.isEmpty ? Self.defaultUserAgent : trimmedUA
        self.authSessionLifetime = authSessionLifetime
        self.clock = clock
        self.http = http
    }

    // MARK: - Sign-In & Account Creation Flows

    /// Runs the full `/oidc/authorize_challenge` sign-in flow:
    /// 1. Start (`POST /oidc/authorize_challenge` -> 403 `insufficient_authorization`)
    /// 2. Platform / cross-device WebAuthn assertion
    /// 3. Finish (`POST /oidc/authorize_challenge` -> 200 `authorization_code`)
    /// 4. Token redemption (`POST /oidc/token`, without `redirect_uri`)
    ///
    /// Retries once from Step 1 silently if Step 3 returns `400 invalid_session`.
    /// Reports the credential ID as unknown if Step 3 returns `400 access_denied`.
    ///
    /// The pilot can pick a passkey of any account. With `subject`, one of another account is refused
    /// with `otherAccount`, and what the server issued for it is given back.
    public func signIn(
        subject: String? = nil,
        now: Date? = nil,
        reportUnknownCredential: (@Sendable (String, Data) async -> Void)? = nil,
        performAssertion: @escaping @Sendable (WebAuthnRequestOptions) async throws -> WebAuthnAssertionPayload
    ) async throws -> OidcTokens {
        var retriedInvalidSession = false
        while true {
            let pkce = AuthorizationChallengePKCE.generate()
            let start = try await startSignIn(pkce: pkce)

            let assertion = try await performAssertion(start.requestOptions)
            do {
                let code = try await finishSignIn(authSession: start.authSession, assertion: assertion)
                let tokens = try await exchangeCode(code, pkce: pkce, now: now ?? clock.now())
                guard let subject else { return tokens }
                let claims = OidcJwtDecoder.decodeClaims(
                    from: tokens.accessToken, fallbackIssuer: settings.issuer.absoluteString
                )
                guard claims?.subject == subject else {
                    await giveBack(tokens)
                    throw AuthorizationChallengeError.otherAccount
                }
                return tokens
            } catch AuthorizationChallengeError.invalidSession where !retriedInvalidSession {
                retriedInvalidSession = true
                continue
            } catch let AuthorizationChallengeError.accessDenied(description, _, _) {
                await reportUnknownCredential?(start.requestOptions.rpId, assertion.credentialID)
                throw AuthorizationChallengeError.accessDenied(
                    description: description,
                    relyingPartyId: start.requestOptions.rpId,
                    credentialID: assertion.credentialID
                )
            }
        }
    }

    private func giveBack(_ tokens: OidcTokens) async {
        guard let refreshToken = tokens.refreshToken else { return }
        // A token that could not be given back is in nobody's hands and expires on the server.
        _ = try? await postForm(
            url: endpoints.revoke,
            parameters: [
                ("client_id", settings.clientId), ("token", refreshToken), ("token_type_hint", "refresh_token"),
            ]
        )
    }

    /// Runs native passkey account creation:
    /// 1. `POST /pow` -> solve SHA-256 PoW off the main thread
    /// 2. `POST /oidc/authorize_challenge` with `prompt=create` + `pow` + `given_name` -> 403 `webauthn_creation_options`
    /// 3. Platform passkey registration
    /// 4. `POST /oidc/authorize_challenge` with `webauthn_registration_response` -> 200 `authorization_code`
    ///    - Retries Step 4 once if a network error occurs within `authSessionLifetime`.
    ///    - If Step 4 still fails (network, `invalid_session`, etc.), reports the orphaned credential
    ///      as unknown to the system and throws `orphanedPasskey`.
    /// 5. `POST /oidc/token` without `redirect_uri`
    public func createAccount(
        givenName: String? = nil,
        familyName: String? = nil,
        now: Date? = nil,
        onPhaseChange: (@Sendable (AccountCreationPhase) async -> Void)? = nil,
        reportUnknownCredential: (@Sendable (String, Data) async -> Void)? = nil,
        performRegistration: @escaping @Sendable (WebAuthnCreationOptions) async throws -> WebAuthnRegistrationPayload
    ) async throws -> OidcTokens {
        await onPhaseChange?(.preparing)
        let pkce = AuthorizationChallengePKCE.generate()
        let powChallenge = try await fetchPowChallenge()
        try Task.checkCancellation()
        let solvedPow = try await RauthyPowSolver.solveAsync(powChallenge)
        try Task.checkCancellation()

        let start = try await startAccountCreation(
            pkce: pkce,
            solvedPow: solvedPow,
            givenName: givenName,
            familyName: familyName
        )
        let sessionStartedAt = clock.now()

        await onPhaseChange?(.awaitingPasskey)
        let registration = try await performRegistration(start.creationOptions)

        await onPhaseChange?(.finishing)
        let authorizationCode = try await finishAccountCreationWithRecovery(
            authSession: start.authSession,
            relyingPartyId: start.creationOptions.rp.id,
            registration: registration,
            sessionStartedAt: sessionStartedAt,
            reportUnknownCredential: reportUnknownCredential
        )
        return try await exchangeCode(authorizationCode, pkce: pkce, now: now ?? clock.now())
    }

    private func finishAccountCreationWithRecovery(
        authSession: String,
        relyingPartyId: String,
        registration: WebAuthnRegistrationPayload,
        sessionStartedAt: Date,
        reportUnknownCredential: (@Sendable (String, Data) async -> Void)?
    ) async throws -> String {
        var retriedNetworkError = false
        while true {
            do {
                return try await finishAccountCreation(
                    authSession: authSession,
                    registration: registration
                )
            } catch {
                if Self.isRetryableNetworkError(error),
                   !retriedNetworkError,
                   clock.now().timeIntervalSince(sessionStartedAt) < authSessionLifetime
                {
                    retriedNetworkError = true
                    continue
                }
                if error is CancellationError {
                    throw error
                }
                await reportUnknownCredential?(relyingPartyId, registration.credentialID)
                throw AuthorizationChallengeError.orphanedPasskey(
                    relyingPartyId: relyingPartyId,
                    credentialID: registration.credentialID
                )
            }
        }
    }

    private static func isRetryableNetworkError(_ error: Error) -> Bool {
        if let urlError = error as? URLError {
            return urlError.code != .cancelled
        }
        let nsError = error as NSError
        return nsError.domain == NSURLErrorDomain && nsError.code != NSURLErrorCancelled
    }

    // MARK: - Wire Primitives

    public func fetchPowChallenge() async throws -> String {
        var req = URLRequest(url: endpoints.pow)
        req.httpMethod = "POST"
        req.setValue(userAgent, forHTTPHeaderField: "User-Agent")
        req.timeoutInterval = 20

        let (data, response) = try await http(req)
        let httpResponse = response as? HTTPURLResponse
        let status = httpResponse?.statusCode ?? 0
        guard (200...299).contains(status) else {
            throw Self.decodeHttpError(data: data, response: httpResponse, status: status)
        }
        guard let text = String(data: data, encoding: .utf8)?
            .trimmingCharacters(in: .whitespacesAndNewlines),
              !text.isEmpty
        else {
            throw AuthorizationChallengeError.invalidPowChallenge("Empty response from /pow endpoint.")
        }
        return text
    }

    public func startSignIn(pkce: AuthorizationChallengePKCE) async throws -> AuthorizationChallengeSignInStart {
        let params: [(String, String)] = [
            ("response_type", "code"),
            ("client_id", settings.clientId),
            ("code_challenge", pkce.codeChallenge),
            ("code_challenge_method", "S256"),
            ("scope", settings.scopes.joined(separator: " ")),
            ("nonce", pkce.nonce),
        ]
        let (data, response) = try await postForm(url: endpoints.authorizeChallenge, parameters: params)
        return try Self.parseSignInChallengeResponse(data: data, response: response)
    }

    public func finishSignIn(authSession: String, assertion: WebAuthnAssertionPayload) async throws -> String {
        let webAuthnJson = try assertion.toJSONString()
        let params: [(String, String)] = [
            ("auth_session", authSession),
            ("webauthn_response", webAuthnJson),
        ]
        let (data, response) = try await postForm(url: endpoints.authorizeChallenge, parameters: params)
        return try Self.parseAuthorizationCodeResponse(data: data, response: response)
    }

    public func startAccountCreation(
        pkce: AuthorizationChallengePKCE,
        solvedPow: String,
        givenName: String? = nil,
        familyName: String? = nil
    ) async throws -> AuthorizationChallengeCreateStart {
        var params: [(String, String)] = [
            ("response_type", "code"),
            ("client_id", settings.clientId),
            ("code_challenge", pkce.codeChallenge),
            ("code_challenge_method", "S256"),
            ("scope", settings.scopes.joined(separator: " ")),
            ("nonce", pkce.nonce),
            ("prompt", "create"),
            ("pow", solvedPow),
        ]
        if let given = Self.cleanedOptionalName(givenName) {
            params.append(("given_name", given))
        }
        if let family = Self.cleanedOptionalName(familyName) {
            params.append(("family_name", family))
        }
        let (data, response) = try await postForm(url: endpoints.authorizeChallenge, parameters: params)
        return try Self.parseCreateChallengeResponse(data: data, response: response)
    }

    public func finishAccountCreation(
        authSession: String,
        registration: WebAuthnRegistrationPayload
    ) async throws -> String {
        let webAuthnJson = try registration.toJSONString()
        let params: [(String, String)] = [
            ("auth_session", authSession),
            ("webauthn_registration_response", webAuthnJson),
        ]
        let (data, response) = try await postForm(url: endpoints.authorizeChallenge, parameters: params)
        return try Self.parseAuthorizationCodeResponse(data: data, response: response)
    }

    public func exchangeCode(
        _ code: String,
        pkce: AuthorizationChallengePKCE,
        now: Date = Date()
    ) async throws -> OidcTokens {
        let params: [(String, String)] = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", settings.clientId),
            ("code_verifier", pkce.codeVerifier),
        ]
        let (data, response) = try await postForm(url: endpoints.token, parameters: params)
        let status = response?.statusCode ?? 0
        guard (200...299).contains(status) else {
            throw Self.decodeHttpError(data: data, response: response, status: status)
        }
        guard let wire = try? JSONDecoder().decode(TokenWireResponse.self, from: data),
              !wire.accessToken.isEmpty
        else {
            throw AuthorizationChallengeError.invalidResponse("Token endpoint response missing access_token.")
        }
        let expiresIn = wire.expiresIn ?? 300
        return OidcTokens(
            accessToken: wire.accessToken,
            accessTokenExpiry: now.addingTimeInterval(expiresIn),
            refreshToken: wire.refreshToken,
            idToken: wire.idToken
        )
    }

    // MARK: - HTTP & Parsing Helpers

    private func postForm(url: URL, parameters: [(String, String)]) async throws -> (Data, HTTPURLResponse?) {
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        req.setValue(userAgent, forHTTPHeaderField: "User-Agent")
        req.httpBody = AuthorizationChallengeFormEncoder.encode(parameters)
        req.timeoutInterval = 20
        let (data, response) = try await http(req)
        return (data, response as? HTTPURLResponse)
    }

    private static func cleanedOptionalName(_ raw: String?) -> String? {
        guard let raw else { return nil }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        return String(trimmed.prefix(32))
    }

    private static func parseSignInChallengeResponse(
        data: Data,
        response: HTTPURLResponse?
    ) throws -> AuthorizationChallengeSignInStart {
        let status = response?.statusCode ?? 0
        if status == 404 {
            throw AuthorizationChallengeError.endpointNotAvailable
        }
        if status == 403,
           let wire = try? JSONDecoder().decode(StartChallengeWireResponse.self, from: data),
           wire.error == "insufficient_authorization"
        {
            guard let authSession = nonEmpty(wire.authSession),
                  let options = wire.webauthnRequestOptions,
                  !options.challenge.isEmpty,
                  AuthorizationChallengeBase64URL.decode(options.challenge) != nil,
                  !options.rpId.isEmpty
            else {
                throw AuthorizationChallengeError.invalidResponse(
                    "Missing auth_session or valid webauthn_request_options."
                )
            }
            return AuthorizationChallengeSignInStart(authSession: authSession, requestOptions: options)
        }
        throw decodeHttpError(data: data, response: response, status: status)
    }

    private static func parseCreateChallengeResponse(
        data: Data,
        response: HTTPURLResponse?
    ) throws -> AuthorizationChallengeCreateStart {
        let status = response?.statusCode ?? 0
        if status == 404 {
            throw AuthorizationChallengeError.endpointNotAvailable
        }
        if status == 403,
           let wire = try? JSONDecoder().decode(StartChallengeWireResponse.self, from: data),
           wire.error == "insufficient_authorization"
        {
            guard let authSession = nonEmpty(wire.authSession),
                  let options = wire.webauthnCreationOptions,
                  !options.challenge.isEmpty,
                  AuthorizationChallengeBase64URL.decode(options.challenge) != nil,
                  !options.rp.id.isEmpty,
                  AuthorizationChallengeBase64URL.decode(options.user.id) != nil
            else {
                throw AuthorizationChallengeError.invalidResponse(
                    "Missing auth_session or valid webauthn_creation_options."
                )
            }
            return AuthorizationChallengeCreateStart(authSession: authSession, creationOptions: options)
        }
        throw decodeHttpError(data: data, response: response, status: status)
    }

    private static func parseAuthorizationCodeResponse(
        data: Data,
        response: HTTPURLResponse?
    ) throws -> String {
        let status = response?.statusCode ?? 0
        guard (200...299).contains(status) else {
            throw decodeHttpError(data: data, response: response, status: status)
        }
        guard let wire = try? JSONDecoder().decode(FinishChallengeWireResponse.self, from: data),
              let code = nonEmpty(wire.authorizationCode)
        else {
            throw AuthorizationChallengeError.invalidResponse("Missing authorization_code.")
        }
        return code
    }

    static func decodeHttpError(
        data: Data,
        response: HTTPURLResponse?,
        status: Int
    ) -> AuthorizationChallengeError {
        if status == 404 {
            return .endpointNotAvailable
        }
        let wire = try? JSONDecoder().decode(ErrorWireResponse.self, from: data)
        let errorCode = nonEmpty(wire?.error)
        let description = nonEmpty(wire?.errorDescription) ?? nonEmpty(wire?.message)

        if status == 429 || errorCode == "too_many_requests" {
            let retryAfter = parseRetryAfterSeconds(from: response)
            return .tooManyRequests(retryAfterSeconds: retryAfter, description: description)
        }
        if status == 403 && errorCode == "redirect_to_web" {
            return .redirectToWeb(description: description)
        }
        if status == 400 && errorCode == "invalid_session" {
            return .invalidSession(description: description)
        }
        if status == 400 && errorCode == "access_denied" {
            return .accessDenied(description: description)
        }
        return .serverError(status: status, error: errorCode, description: description)
    }

    static func parseRetryAfterSeconds(from response: HTTPURLResponse?, now: Date = Date()) -> Int? {
        guard let raw = response?.value(forHTTPHeaderField: "Retry-After")?
            .trimmingCharacters(in: .whitespacesAndNewlines),
              !raw.isEmpty
        else {
            return nil
        }
        if let seconds = Int(raw) {
            return max(seconds, 0)
        }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(secondsFromGMT: 0)
        formatter.dateFormat = "EEE, dd MMM yyyy HH:mm:ss zzz"
        if let target = formatter.date(from: raw) {
            return max(Int(ceil(target.timeIntervalSince(now))), 0)
        }
        return nil
    }

    private static func nonEmpty(_ raw: String?) -> String? {
        guard let raw else { return nil }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}

private struct StartChallengeWireResponse: Decodable {
    let error: String?
    let errorDescription: String?
    let authSession: String?
    let webauthnRequestOptions: WebAuthnRequestOptions?
    let webauthnCreationOptions: WebAuthnCreationOptions?

    private enum CodingKeys: String, CodingKey {
        case error
        case errorDescription = "error_description"
        case authSession = "auth_session"
        case webauthnRequestOptions = "webauthn_request_options"
        case webauthnCreationOptions = "webauthn_creation_options"
    }
}

private struct FinishChallengeWireResponse: Decodable {
    let authorizationCode: String?

    private enum CodingKeys: String, CodingKey {
        case authorizationCode = "authorization_code"
    }
}

private struct TokenWireResponse: Decodable {
    let accessToken: String
    let expiresIn: Double?
    let refreshToken: String?
    let idToken: String?

    private enum CodingKeys: String, CodingKey {
        case accessToken = "access_token"
        case expiresIn = "expires_in"
        case refreshToken = "refresh_token"
        case idToken = "id_token"
    }
}

struct ErrorWireResponse: Decodable {
    let error: String?
    let errorDescription: String?
    let message: String?

    private enum CodingKeys: String, CodingKey {
        case error
        case errorDescription = "error_description"
        case message
    }
}
