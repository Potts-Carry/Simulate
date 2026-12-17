import AuthenticationServices
import AuthgateKit
import Foundation
import Testing
@testable import FlightDeckAuth

struct PasskeyFollowUpTests {
    private static let testIssuer = URL(string: "https://auth-staging.sokoly.systems/auth/v1/")!
    private static let testSettings = OidcSettings(
        issuer: testIssuer,
        clientId: "flightdeck-ipad",
        redirectUri: URL(string: "flightdeck://oauth/callback")!,
        scopes: ["openid", "email"]
    )
    private static let prodSettings = OidcSettings(
        issuer: URL(string: "https://auth.sokoly.systems/auth/v1/")!,
        clientId: "flightdeck-ipad",
        redirectUri: URL(string: "flightdeck://oauth/callback")!,
        scopes: ["openid", "email"]
    )

    // MARK: - Requirement 1: One outcome for "no result"

    @Test("All no-credential and dismissal results collapse into one showSignInScreen outcome")
    func oneOutcomeForNoResult() {
        let canceled = ASAuthorizationError(.canceled)
        let notInteractive = ASAuthorizationError(.notInteractive)
        let unknown = ASAuthorizationError(.unknown)

        let expected = PasskeyImmediateAssertionOutcome.showSignInScreen(
            initialError: nil,
            showBrowserFallback: false
        )

        #expect(PasskeyLaunchPolicy.outcomeForNoCredentialResult() == expected)
        #expect(
            PasskeyLaunchPolicy.outcomeForLaunchError(canceled, isNoCredentialError: { $0 is ASAuthorizationError })
                == expected
        )
        #expect(
            PasskeyLaunchPolicy.outcomeForLaunchError(notInteractive, isNoCredentialError: { $0 is ASAuthorizationError })
                == expected
        )
        #expect(
            PasskeyLaunchPolicy.outcomeForLaunchError(unknown, isNoCredentialError: { $0 is ASAuthorizationError })
                == expected
        )
    }

    // MARK: - Requirement 2: "signed out by user" flag persistence & cold start policy

    @Test("signedOutByUser persists across store instances, scopes per issuer, and clears on sign-in")
    func signedOutByUserFlagPersistence() {
        let suiteName = "PasskeyFollowUpTests.signedOutFlag.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        let storeA = OidcSignInStateStore(defaults: defaults, defaultsPrefix: "test.v1")
        #expect(!storeA.hasSignedOutByUser(for: Self.testSettings))
        #expect(
            PasskeyLaunchPolicy.coldStartDecision(
                isSignedIn: false,
                signedOutByUser: storeA.hasSignedOutByUser(for: Self.testSettings)
            ) == .attemptImmediatePasskey
        )

        storeA.markSignedOutByUser(for: Self.testSettings)

        // Fresh store instance (simulating cold launch) reads the persisted flag.
        let storeB = OidcSignInStateStore(defaults: defaults, defaultsPrefix: "test.v1")
        #expect(storeB.hasSignedOutByUser(for: Self.testSettings))
        #expect(!storeB.hasSignedOutByUser(for: Self.prodSettings))
        #expect(
            PasskeyLaunchPolicy.coldStartDecision(
                isSignedIn: false,
                signedOutByUser: storeB.hasSignedOutByUser(for: Self.testSettings)
            ) == .showSignInScreen
        )

        // Next successful sign-in clears the flag.
        storeB.clearSignedOutByUser(for: Self.testSettings)
        let storeC = OidcSignInStateStore(defaults: defaults, defaultsPrefix: "test.v1")
        #expect(!storeC.hasSignedOutByUser(for: Self.testSettings))
        #expect(
            PasskeyLaunchPolicy.coldStartDecision(
                isSignedIn: false,
                signedOutByUser: storeC.hasSignedOutByUser(for: Self.testSettings)
            ) == .attemptImmediatePasskey
        )
        #expect(
            PasskeyLaunchPolicy.coldStartDecision(
                isSignedIn: true,
                signedOutByUser: true
            ) == .alreadySignedIn
        )
    }

    // MARK: - Requirements 4 & 5: Display name max 32 chars & PoW cancellation

    @Test("Display name given_name is trimmed and capped at 32 characters")
    func displayNameCappedAt32Chars() async throws {
        let log = MockRequestLog()
        let client = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            log.append(path: req.url?.path ?? "", body: body)
            switch req.url?.path {
            case "/auth/v1/pow":
                return okPowResponse(url: req.url!)
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
                    return creationOptionsResponse(url: req.url!)
                }
                return httpResponse(url: req.url!, status: 200, body: #"{"authorization_code":"c1"}"#)
            case "/auth/v1/oidc/token":
                return httpResponse(url: req.url!, status: 200, body: #"{"access_token":"at1","expires_in":300}"#)
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        let fortyChars = "  " + String(repeating: "A", count: 40) + "  "
        let phases = PhaseLog()
        _ = try await client.createAccount(
            givenName: fortyChars,
            familyName: nil,
            onPhaseChange: { phase in phases.append(phase) }
        ) { _ in sampleRegistration() }

        let startCall = log.all().first { $0.path == "/auth/v1/oidc/authorize_challenge" }!
        let params = parseFormBody(startCall.body)
        #expect(params["given_name"] == String(repeating: "A", count: 32))
        #expect(params["family_name"] == nil)
        #expect(phases.all() == [.preparing, .awaitingPasskey, .finishing])
    }

    @Test("PoW solver cancels promptly when the calling Task is cancelled")
    func powSolverSupportsCancellation() async {
        // Difficulty 30 requires ~2^30 hashes on average, giving plenty of time for cancel.
        let hardChallenge = "1:30:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:"
        let task = Task {
            try await RauthyPowSolver.solveAsync(hardChallenge)
        }
        try? await Task.sleep(for: .milliseconds(25))
        task.cancel()
        await #expect(throws: CancellationError.self) {
            _ = try await task.value
        }
    }

    // MARK: - Requirement 6: Orphaned passkey state machine & access_denied

    @Test("Account creation retries request 2 once on network error within 5 minutes and succeeds")
    func orphanedRecoveryRetriesNetworkOnceAndSucceeds() async throws {
        let nowBox = LockedBox(Date(timeIntervalSince1970: 1_000))
        let finishAttempts = LockedBox(0)
        let startAttempts = LockedBox(0)
        let regPrompts = LockedBox(0)
        let reportedUnknown = UnknownCredentialLog()

        let client = AuthorizationChallengeClient(
            settings: Self.testSettings,
            authSessionLifetime: 300,
            clock: AuthorizationChallengeClock { nowBox.get() }
        ) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            switch req.url?.path {
            case "/auth/v1/pow":
                return okPowResponse(url: req.url!)
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
                    startAttempts.set(startAttempts.get() + 1)
                    return creationOptionsResponse(url: req.url!)
                }
                let attempt = finishAttempts.get() + 1
                finishAttempts.set(attempt)
                if attempt == 1 {
                    nowBox.set(Date(timeIntervalSince1970: 1_120))
                    throw URLError(.timedOut)
                }
                return httpResponse(url: req.url!, status: 200, body: #"{"authorization_code":"recovered-code"}"#)
            case "/auth/v1/oidc/token":
                return httpResponse(url: req.url!, status: 200, body: #"{"access_token":"recovered-at","expires_in":300}"#)
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        let tokens = try await client.createAccount(
            givenName: "Alex",
            reportUnknownCredential: { rpId, credId in
                reportedUnknown.append(rpId: rpId, credentialID: credId)
            }
        ) { _ in
            regPrompts.set(regPrompts.get() + 1)
            return sampleRegistration()
        }

        #expect(tokens.accessToken == "recovered-at")
        #expect(startAttempts.get() == 1)
        #expect(regPrompts.get() == 1)
        #expect(finishAttempts.get() == 2)
        #expect(reportedUnknown.all().isEmpty)
    }

    @Test("Account creation reports unknown credential and throws orphanedPasskey after retry or expired lifetime")
    func orphanedPasskeyAfterFailedRetryAndAfterLifetime() async throws {
        // Case A: network retry also fails -> reports unknown credential
        let retryFailFinishCount = LockedBox(0)
        let retryFailReported = UnknownCredentialLog()
        let retryFailClient = AuthorizationChallengeClient(
            settings: Self.testSettings,
            authSessionLifetime: 300,
            clock: AuthorizationChallengeClock { Date(timeIntervalSince1970: 2_000) }
        ) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            switch req.url?.path {
            case "/auth/v1/pow":
                return okPowResponse(url: req.url!)
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
                    return creationOptionsResponse(url: req.url!)
                }
                retryFailFinishCount.set(retryFailFinishCount.get() + 1)
                throw URLError(.notConnectedToInternet)
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        await #expect(
            throws: AuthorizationChallengeError.orphanedPasskey(
                relyingPartyId: "auth-staging.sokoly.systems",
                credentialID: Data([0x11, 0x22])
            )
        ) {
            try await retryFailClient.createAccount(
                givenName: "Alex",
                reportUnknownCredential: { rpId, credId in
                    retryFailReported.append(rpId: rpId, credentialID: credId)
                }
            ) { _ in sampleRegistration() }
        }
        #expect(retryFailFinishCount.get() == 2)
        #expect(retryFailReported.all().count == 1)
        #expect(retryFailReported.all().first?.rpId == "auth-staging.sokoly.systems")
        #expect(retryFailReported.all().first?.credentialID == Data([0x11, 0x22]))

        // Case B: 5-minute session lifetime elapsed before finish fails -> NO retry, reports unknown immediately
        let clockBox = LockedBox(Date(timeIntervalSince1970: 5_000))
        let expiredFinishCount = LockedBox(0)
        let expiredReported = UnknownCredentialLog()
        let expiredClient = AuthorizationChallengeClient(
            settings: Self.testSettings,
            authSessionLifetime: 300,
            clock: AuthorizationChallengeClock { clockBox.get() }
        ) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            switch req.url?.path {
            case "/auth/v1/pow":
                return okPowResponse(url: req.url!)
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
                    return creationOptionsResponse(url: req.url!)
                }
                expiredFinishCount.set(expiredFinishCount.get() + 1)
                throw URLError(.timedOut)
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        await #expect(
            throws: AuthorizationChallengeError.orphanedPasskey(
                relyingPartyId: "auth-staging.sokoly.systems",
                credentialID: Data([0x11, 0x22])
            )
        ) {
            try await expiredClient.createAccount(
                givenName: "Alex",
                reportUnknownCredential: { rpId, credId in
                    expiredReported.append(rpId: rpId, credentialID: credId)
                }
            ) { _ in
                clockBox.set(Date(timeIntervalSince1970: 5_301))
                return sampleRegistration()
            }
        }
        #expect(expiredFinishCount.get() == 1)
        #expect(expiredReported.all().count == 1)
        #expect(
            AuthorizationChallengeError.orphanedPasskey(
                relyingPartyId: "auth-staging.sokoly.systems",
                credentialID: Data([0x11, 0x22])
            ).localizedDescription == "This passkey was not registered. Create the account again."
        )

        // Case C: invalid_session on Request 2 during account creation -> reports unknown immediately
        let invalidSessionReported = UnknownCredentialLog()
        let invalidSessionClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            switch req.url?.path {
            case "/auth/v1/pow":
                return okPowResponse(url: req.url!)
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
                    return creationOptionsResponse(url: req.url!)
                }
                return httpResponse(url: req.url!, status: 400, body: #"{"error":"invalid_session"}"#)
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }
        await #expect(
            throws: AuthorizationChallengeError.orphanedPasskey(
                relyingPartyId: "auth-staging.sokoly.systems",
                credentialID: Data([0x11, 0x22])
            )
        ) {
            try await invalidSessionClient.createAccount(
                givenName: "Alex",
                reportUnknownCredential: { rpId, credId in
                    invalidSessionReported.append(rpId: rpId, credentialID: credId)
                }
            ) { _ in sampleRegistration() }
        }
        #expect(invalidSessionReported.all().count == 1)
    }

    @Test("Sign-in access_denied reports unknown credential and formats required message")
    func signInAccessDeniedReportsUnknownCredential() async throws {
        let reported = UnknownCredentialLog()
        let client = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            let params = parseFormBody(body)
            if params["auth_session"] == nil {
                return httpResponse(
                    url: req.url!,
                    status: 403,
                    body: #"{"error":"insufficient_authorization","auth_session":"s1","webauthn_request_options":{"challenge":"AQI","rpId":"auth-staging.sokoly.systems"}}"#
                )
            }
            return httpResponse(url: req.url!, status: 400, body: #"{"error":"access_denied"}"#)
        }

        do {
            _ = try await client.signIn(
                reportUnknownCredential: { rpId, credId in
                    reported.append(rpId: rpId, credentialID: credId)
                }
            ) { _ in sampleAssertion() }
            Issue.record("Expected accessDenied to be thrown")
        } catch let error as AuthorizationChallengeError {
            #expect(error.localizedDescription == "This passkey is not known to the server")
        }
        #expect(reported.all().count == 1)
        #expect(reported.all().first?.rpId == "auth-staging.sokoly.systems")
        #expect(reported.all().first?.credentialID == Data([0x01, 0x02]))
    }

    // MARK: - Requirement 7: Server sign-out revocation & offline pending retry

    @Test("Sign-out hits POST /oidc/revoke, deletes local tokens, handles 404, and retries offline pending token")
    func signOutRevocationAndPendingRetry() async throws {
        let suiteName = "PasskeyFollowUpTests.signOut.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        let stateStore = OidcSignInStateStore(defaults: defaults, defaultsPrefix: "signout.state")
        let identityStore = OidcAccountIdentityStore(defaults: defaults, defaultsPrefix: "signout.id", useKeychain: false)
        let pendingStore = InMemoryPendingRevocationStore()
        let log = MockRequestLog()

        // 1. Online 200: revokes refresh token, clears local state, never uses /oidc/logout
        let localCleared1 = LockedBox(false)
        let onlineClient = OidcSignOutService(
            http: { req in
                let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
                log.append(path: req.url?.path ?? "", body: body)
                return httpResponse(url: req.url!, status: 200, body: "")
            },
            pendingStore: pendingStore,
            stateStore: stateStore,
            identityStore: identityStore
        )
        identityStore.save(OidcIdentityClaims(subject: "sub-1", issuer: Self.testIssuer.absoluteString), for: Self.testSettings)
        let outcome1 = await onlineClient.signOut(
            settings: Self.testSettings,
            session: nil,
            readRefreshToken: { "rt-online-1" },
            clearLocalSession: { localCleared1.set(true) }
        )
        #expect(outcome1 == .revoked)
        #expect(localCleared1.get())
        #expect(stateStore.hasSignedOutByUser(for: Self.testSettings))
        #expect(identityStore.load(for: Self.testSettings) == nil)
        #expect(pendingStore.loadPendingToken(for: Self.testSettings) == nil)
        let req1 = try #require(log.all().first)
        #expect(req1.path == "/auth/v1/oidc/revoke")
        let body1 = parseFormBody(req1.body)
        #expect(body1["token"] == "rt-online-1")
        #expect(body1["token_type_hint"] == "refresh_token")
        #expect(body1["client_id"] == "flightdeck-ipad")

        // 2. Online 404: treated as "nothing to do", local tokens deleted, nothing queued
        let localCleared2 = LockedBox(false)
        let notFoundService = OidcSignOutService(
            http: { req in httpResponse(url: req.url!, status: 404, body: "") },
            pendingStore: pendingStore,
            stateStore: stateStore,
            identityStore: identityStore
        )
        let outcome2 = await notFoundService.signOut(
            settings: Self.testSettings,
            session: nil,
            readRefreshToken: { "rt-404" },
            clearLocalSession: { localCleared2.set(true) }
        )
        #expect(outcome2 == .endpointNotFound)
        #expect(localCleared2.get())
        #expect(pendingStore.loadPendingToken(for: Self.testSettings) == nil)

        // 3. Offline sign-out: local tokens deleted, ONLY refresh token queued, retried at next launch
        let localCleared3 = LockedBox(false)
        let offlineMode = LockedBox(true)
        let retryLog = MockRequestLog()
        let resilientService = OidcSignOutService(
            http: { req in
                let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
                retryLog.append(path: req.url?.path ?? "", body: body)
                if offlineMode.get() {
                    throw URLError(.notConnectedToInternet)
                }
                return httpResponse(url: req.url!, status: 200, body: "")
            },
            pendingStore: pendingStore,
            stateStore: stateStore,
            identityStore: identityStore
        )

        let outcome3 = await resilientService.signOut(
            settings: Self.testSettings,
            session: nil,
            readRefreshToken: { "rt-offline-secret" },
            clearLocalSession: { localCleared3.set(true) }
        )
        #expect(outcome3 == .queuedOffline)
        #expect(localCleared3.get())
        #expect(pendingStore.loadPendingToken(for: Self.testSettings) == "rt-offline-secret")

        // Next launch while still offline -> remains queued
        let retryWhileOffline = await resilientService.retryPendingRevocation(for: Self.testSettings)
        #expect(retryWhileOffline == .queuedOffline)
        #expect(pendingStore.loadPendingToken(for: Self.testSettings) == "rt-offline-secret")

        // Next launch back online -> revokes and deletes pending key
        offlineMode.set(false)
        let retryOnline = await resilientService.retryPendingRevocation(for: Self.testSettings)
        #expect(retryOnline == .revoked)
        #expect(pendingStore.loadPendingToken(for: Self.testSettings) == nil)
        #expect(retryLog.all().last?.path == "/auth/v1/oidc/revoke")
        #expect(parseFormBody(retryLog.all().last?.body ?? "")["token"] == "rt-offline-secret")
    }

    // MARK: - Requirement 9: 429 Retry-After formatting in minutes

    @Test("429 too_many_requests formats Retry-After in whole minutes")
    func rateLimitMessageFormatsMinutes() {
        #expect(
            AuthorizationChallengeError.tooManyRequests(retryAfterSeconds: 45, description: nil)
                .localizedDescription == "Too many attempts, try again in 1 minute"
        )
        #expect(
            AuthorizationChallengeError.tooManyRequests(retryAfterSeconds: 180, description: nil)
                .localizedDescription == "Too many attempts, try again in 3 minutes"
        )
    }
}

// MARK: - Helpers

private func sampleAssertion() -> WebAuthnAssertionPayload {
    WebAuthnAssertionPayload(
        credentialID: Data([0x01, 0x02]),
        authenticatorData: Data([0x03, 0x04]),
        clientDataJSON: Data(#"{"type":"webauthn.get"}"#.utf8),
        signature: Data([0x05, 0x06]),
        userHandle: nil
    )
}

private func sampleRegistration() -> WebAuthnRegistrationPayload {
    WebAuthnRegistrationPayload(
        credentialID: Data([0x11, 0x22]),
        attestationObject: Data([0x33, 0x44]),
        clientDataJSON: Data(#"{"type":"webauthn.create"}"#.utf8)
    )
}

private func okPowResponse(url: URL) -> (Data, URLResponse) {
    httpResponse(
        url: url,
        status: 200,
        contentType: "text/plain",
        body: "1:8:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:"
    )
}

private func creationOptionsResponse(url: URL) -> (Data, URLResponse) {
    let json = """
    {
      "error": "insufficient_authorization",
      "auth_session": "create-sess-1",
      "webauthn_creation_options": {
        "rp": { "id": "auth-staging.sokoly.systems", "name": "Sokoly" },
        "user": { "id": "AQIDBA", "name": "Alex", "displayName": "Alex" },
        "challenge": "BAUG",
        "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }],
        "timeout": 60000,
        "attestation": "none",
        "authenticatorSelection": { "residentKey": "required", "userVerification": "required" }
      }
    }
    """
    return httpResponse(url: url, status: 403, body: json)
}

private func parseFormBody(_ raw: String) -> [String: String] {
    var out: [String: String] = [:]
    for pair in raw.split(separator: "&") {
        let pieces = pair.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false)
        guard let rawKey = pieces.first else { continue }
        let key = String(rawKey).removingPercentEncoding ?? String(rawKey)
        let val = pieces.count > 1 ? (String(pieces[1]).removingPercentEncoding ?? String(pieces[1])) : ""
        out[key] = val
    }
    return out
}

private func httpResponse(
    url: URL,
    status: Int,
    contentType: String = "application/json",
    headers: [String: String]? = nil,
    body: String
) -> (Data, URLResponse) {
    var merged = headers ?? [:]
    if merged["Content-Type"] == nil {
        merged["Content-Type"] = contentType
    }
    let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: merged)!
    return (Data(body.utf8), response)
}

private final class MockRequestLog: @unchecked Sendable {
    private let lock = NSLock()
    private var entries: [(path: String, body: String)] = []

    func append(path: String, body: String) {
        lock.withLock { entries.append((path: path, body: body)) }
    }

    func all() -> [(path: String, body: String)] {
        lock.withLock { entries }
    }
}

private final class UnknownCredentialLog: @unchecked Sendable {
    private let lock = NSLock()
    private var entries: [(rpId: String, credentialID: Data)] = []

    func append(rpId: String, credentialID: Data) {
        lock.withLock { entries.append((rpId: rpId, credentialID: credentialID)) }
    }

    func all() -> [(rpId: String, credentialID: Data)] {
        lock.withLock { entries }
    }
}

private final class PhaseLog: @unchecked Sendable {
    private let lock = NSLock()
    private var phases: [AccountCreationPhase] = []

    func append(_ phase: AccountCreationPhase) {
        lock.withLock { phases.append(phase) }
    }

    func all() -> [AccountCreationPhase] {
        lock.withLock { phases }
    }
}

private final class InMemoryPendingRevocationStore: PendingRevocationStore, @unchecked Sendable {
    private let lock = NSLock()
    private var tokens: [String: String] = [:]

    func loadPendingToken(for settings: OidcSettings) -> String? {
        lock.withLock { tokens[KeychainPendingRevocationStore.accountKey(for: settings)] }
    }

    func savePendingToken(_ token: String?, for settings: OidcSettings) {
        let key = KeychainPendingRevocationStore.accountKey(for: settings)
        lock.withLock {
            if let token, !token.isEmpty {
                tokens[key] = token
            } else {
                tokens.removeValue(forKey: key)
            }
        }
    }
}

private final class LockedBox<T: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var value: T

    init(_ value: T) {
        self.value = value
    }

    func get() -> T {
        lock.withLock { value }
    }

    func set(_ next: T) {
        lock.withLock { value = next }
    }
}
