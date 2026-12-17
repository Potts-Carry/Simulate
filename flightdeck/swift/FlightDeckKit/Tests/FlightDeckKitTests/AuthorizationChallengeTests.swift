import CryptoKit
import Foundation
import Testing
@testable import FlightDeckAuth
@testable import FlightDeckKit

struct AuthorizationChallengeTests {
    private static let testIssuer = URL(string: "https://auth-staging.sokoly.systems/auth/v1/")!
    private static let testSettings = OidcSettings(
        issuer: testIssuer,
        clientId: "flightdeck-ipad",
        redirectUri: URL(string: "flightdeck://oauth/callback")!,
        scopes: ["openid", "email"]
    )

    // MARK: - Encoding & PoW Tests

    @Test("Base64url encoder omits padding and converts + / to - _")
    func base64UrlUnpadded() throws {
        // 0xfb, 0xff, 0x3f -> standard base64 "+/8/" -> base64url "-_8_"
        // 0x01, 0x02 -> standard base64 "AQI=" -> base64url "AQI"
        let bytes1 = Data([0xFB, 0xFF, 0x3F])
        let encoded1 = AuthorizationChallengeBase64URL.encode(bytes1)
        #expect(encoded1 == "-_8_")
        #expect(!encoded1.contains("="))

        let bytes2 = Data([0x01, 0x02])
        let encoded2 = AuthorizationChallengeBase64URL.encode(bytes2)
        #expect(encoded2 == "AQI")
        #expect(AuthorizationChallengeBase64URL.decode(encoded2) == bytes2)
        #expect(AuthorizationChallengeBase64URL.decode(encoded1) == bytes1)
    }

    @Test("Sign-in request 1 and 2 encode form bodies without redirect_uri or DPoP, and User-Agent is non-empty")
    func signInFormAndWebAuthnJsonEncoding() async throws {
        let log = MockRequestLog()
        let client = AuthorizationChallengeClient(
            settings: Self.testSettings,
            relyingPartyId: "auth-staging.sokoly.systems"
        ) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            log.append(
                method: req.httpMethod ?? "",
                url: req.url!,
                headers: req.allHTTPHeaderFields ?? [:],
                body: body
            )
            switch req.url?.path {
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
                    let json = """
                    {
                      "error": "insufficient_authorization",
                      "auth_session": "sess-abc-123",
                      "webauthn_request_options": {
                        "challenge": "AQI",
                        "timeout": 60000,
                        "rpId": "auth-staging.sokoly.systems",
                        "allowCredentials": [],
                        "userVerification": "required"
                      }
                    }
                    """
                    return httpResponse(url: req.url!, status: 403, body: json)
                } else {
                    return httpResponse(url: req.url!, status: 200, body: #"{"authorization_code":"code-xyz"}"#)
                }
            case "/auth/v1/oidc/token":
                return httpResponse(
                    url: req.url!,
                    status: 200,
                    body: #"{"access_token":"at-123","expires_in":600,"refresh_token":"rt-456","id_token":"id-789"}"#
                )
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        let capturedChallenge = LockedBox<WebAuthnRequestOptions?>(nil)
        let tokens = try await client.signIn { options in
            capturedChallenge.set(options)
            return WebAuthnAssertionPayload(
                credentialID: Data([0xFB, 0xFF, 0x3F]),
                authenticatorData: Data([0x01, 0x02, 0x03]),
                clientDataJSON: Data(#"{"type":"webauthn.get"}"#.utf8),
                signature: Data([0xAA, 0xBB]),
                userHandle: Data([0x10, 0x20])
            )
        }

        #expect(tokens.accessToken == "at-123")
        #expect(tokens.refreshToken == "rt-456")
        #expect(capturedChallenge.get()?.rpId == "auth-staging.sokoly.systems")
        #expect(capturedChallenge.get()?.challenge == "AQI")

        let calls = log.all()
        #expect(calls.count == 3)

        // Call 1: start authorize_challenge
        let r1 = calls[0]
        #expect(r1.method == "POST")
        #expect(r1.url.absoluteString == "https://auth-staging.sokoly.systems/auth/v1/oidc/authorize_challenge")
        #expect(r1.headers["Content-Type"] == "application/x-www-form-urlencoded")
        #expect(!(r1.headers["User-Agent"] ?? "").isEmpty)
        #expect(r1.headers["DPoP"] == nil)
        let p1 = parseFormBody(r1.body)
        #expect(p1["response_type"] == "code")
        #expect(p1["client_id"] == "flightdeck-ipad")
        #expect(p1["code_challenge_method"] == "S256")
        #expect(p1["scope"] == "openid email")
        #expect(!(p1["code_challenge"] ?? "").isEmpty)
        #expect(!(p1["nonce"] ?? "").isEmpty)
        #expect(p1["redirect_uri"] == nil)

        // Call 2: finish authorize_challenge
        let r2 = calls[1]
        #expect(r2.headers["Content-Type"] == "application/x-www-form-urlencoded")
        #expect(!(r2.headers["User-Agent"] ?? "").isEmpty)
        let p2 = parseFormBody(r2.body)
        #expect(p2["auth_session"] == "sess-abc-123")
        let assertionJson = try #require(p2["webauthn_response"])
        let assertionObj = try #require(
            JSONSerialization.jsonObject(with: Data(assertionJson.utf8)) as? [String: Any]
        )
        #expect(assertionObj["id"] as? String == "-_8_")
        #expect(assertionObj["rawId"] as? String == "-_8_")
        #expect(assertionObj["type"] as? String == "public-key")
        let assertionResp = try #require(assertionObj["response"] as? [String: Any])
        #expect(assertionResp["authenticatorData"] as? String == "AQID")
        #expect(assertionResp["signature"] as? String == "qrs")
        #expect(assertionResp["userHandle"] as? String == "ECA")
        let clientData = try #require(assertionResp["clientDataJSON"] as? String)
        #expect(!clientData.contains("="))

        // Call 3: token exchange (no redirect_uri)
        let r3 = calls[2]
        #expect(r3.url.absoluteString == "https://auth-staging.sokoly.systems/auth/v1/oidc/token")
        #expect(!(r3.headers["User-Agent"] ?? "").isEmpty)
        let p3 = parseFormBody(r3.body)
        #expect(p3["grant_type"] == "authorization_code")
        #expect(p3["code"] == "code-xyz")
        #expect(p3["client_id"] == "flightdeck-ipad")
        #expect(!(p3["code_verifier"] ?? "").isEmpty)
        #expect(p3["redirect_uri"] == nil)
    }

    @Test("PoW solver finds valid SHA-256 prefix zeros and rejects malformed inputs")
    func powSolverMatchesRauthyFormat() throws {
        let challenge = "1:8:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:"
        let solved = try RauthyPowSolver.solve(challenge)
        #expect(solved.hasPrefix(challenge))
        let suffix = String(solved.dropFirst(challenge.count))
        #expect(UInt64(suffix) != nil)

        let digest = SHA256.hash(data: Data(solved.utf8))
        #expect(RauthyPowSolver.hasLeadingZeroBits(digest, count: 8))

        #expect(throws: AuthorizationChallengeError.self) {
            try RauthyPowSolver.solve("2:8:1702684559:salt:chal:")
        }
        #expect(throws: AuthorizationChallengeError.self) {
            try RauthyPowSolver.solve("not-a-pow")
        }
    }

    @Test("Account creation fetches /pow, omits email, sends prompt=create and webauthn_registration_response")
    func accountCreationEncodingAndFlow() async throws {
        let log = MockRequestLog()
        let client = AuthorizationChallengeClient(
            settings: Self.testSettings,
            relyingPartyId: "auth-staging.sokoly.systems"
        ) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            log.append(
                method: req.httpMethod ?? "",
                url: req.url!,
                headers: req.allHTTPHeaderFields ?? [:],
                body: body
            )
            switch req.url?.path {
            case "/auth/v1/pow":
                return httpResponse(
                    url: req.url!,
                    status: 200,
                    contentType: "text/plain",
                    body: "1:8:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:"
                )
            case "/auth/v1/oidc/authorize_challenge":
                let params = parseFormBody(body)
                if params["auth_session"] == nil {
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
                    return httpResponse(url: req.url!, status: 403, body: json)
                } else {
                    return httpResponse(url: req.url!, status: 200, body: #"{"authorization_code":"reg-code-9"}"#)
                }
            case "/auth/v1/oidc/token":
                return httpResponse(
                    url: req.url!,
                    status: 200,
                    body: #"{"access_token":"new-acct-token","expires_in":300,"refresh_token":"new-rt"}"#
                )
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        let tokens = try await client.createAccount(givenName: "Alex", familyName: "Pilot") { options in
            #expect(options.rp.id == "auth-staging.sokoly.systems")
            #expect(options.user.name == "Alex")
            return WebAuthnRegistrationPayload(
                credentialID: Data([0x11, 0x22]),
                attestationObject: Data([0x33, 0x44, 0x55]),
                clientDataJSON: Data(#"{"type":"webauthn.create"}"#.utf8)
            )
        }

        #expect(tokens.accessToken == "new-acct-token")
        let calls = log.all()
        #expect(calls.count == 4)
        #expect(calls[0].url.path == "/auth/v1/pow")
        #expect(calls[0].body.isEmpty)

        let pStart = parseFormBody(calls[1].body)
        #expect(pStart["prompt"] == "create")
        #expect(pStart["given_name"] == "Alex")
        #expect(pStart["family_name"] == "Pilot")
        #expect(pStart["email"] == nil)
        #expect(pStart["redirect_uri"] == nil)
        let solvedPow = try #require(pStart["pow"])
        let powDigest = SHA256.hash(data: Data(solvedPow.utf8))
        #expect(RauthyPowSolver.hasLeadingZeroBits(powDigest, count: 8))

        let pFinish = parseFormBody(calls[2].body)
        #expect(pFinish["auth_session"] == "create-sess-1")
        let regJson = try #require(pFinish["webauthn_registration_response"])
        let regObj = try #require(JSONSerialization.jsonObject(with: Data(regJson.utf8)) as? [String: Any])
        #expect(regObj["id"] as? String == "ESI")
        #expect(regObj["rawId"] as? String == "ESI")
        let regResp = try #require(regObj["response"] as? [String: Any])
        #expect(regResp["attestationObject"] as? String == "M0RV")
        #expect(!((regResp["clientDataJSON"] as? String) ?? "").contains("="))
    }

    // MARK: - Error Mapping & Transition Tests

    @Test("Error mappings: redirect_to_web, invalid_session single retry, access_denied, too_many_requests Retry-After")
    func recordedErrorMappings() async throws {
        // 1. 403 redirect_to_web
        let redirectClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            httpResponse(
                url: req.url!,
                status: 403,
                body: #"{"error":"redirect_to_web","error_description":"Consent required"}"#
            )
        }
        await #expect(throws: AuthorizationChallengeError.redirectToWeb(description: "Consent required")) {
            try await redirectClient.startSignIn(pkce: .generate())
        }

        // 2. 400 access_denied on assertion finish
        let deniedClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            let params = parseFormBody(body)
            if params["auth_session"] == nil {
                return httpResponse(
                    url: req.url!,
                    status: 403,
                    body: #"{"error":"insufficient_authorization","auth_session":"s1","webauthn_request_options":{"challenge":"AQI","rpId":"auth-staging.sokoly.systems"}}"#
                )
            }
            return httpResponse(
                url: req.url!,
                status: 400,
                body: #"{"error":"access_denied","error_description":"Verification failed"}"#
            )
        }
        await #expect(
            throws: AuthorizationChallengeError.accessDenied(
                description: "Verification failed",
                relyingPartyId: "auth-staging.sokoly.systems",
                credentialID: Data([0x01, 0x02])
            )
        ) {
            try await deniedClient.signIn { _ in sampleAssertion() }
        }

        // 3. 400 invalid_session -> retries ONCE from Request 1 and succeeds on retry
        let attemptCounter = LockedBox(0)
        let invalidSessionSuccessClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            let params = parseFormBody(body)
            switch req.url?.path {
            case "/auth/v1/oidc/authorize_challenge":
                if params["auth_session"] == nil {
                    let next = attemptCounter.get() + 1
                    attemptCounter.set(next)
                    return httpResponse(
                        url: req.url!,
                        status: 403,
                        body: #"{"error":"insufficient_authorization","auth_session":"sess-\#(next)","webauthn_request_options":{"challenge":"AQI","rpId":"auth-staging.sokoly.systems"}}"#
                    )
                } else if params["auth_session"] == "sess-1" {
                    return httpResponse(url: req.url!, status: 400, body: #"{"error":"invalid_session"}"#)
                } else {
                    return httpResponse(url: req.url!, status: 200, body: #"{"authorization_code":"recovered-code"}"#)
                }
            case "/auth/v1/oidc/token":
                return httpResponse(url: req.url!, status: 200, body: #"{"access_token":"recovered-at","expires_in":300}"#)
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }
        let recoveredTokens = try await invalidSessionSuccessClient.signIn { _ in sampleAssertion() }
        #expect(recoveredTokens.accessToken == "recovered-at")
        #expect(attemptCounter.get() == 2)

        // 4. 400 invalid_session twice -> surfaces invalidSession without infinite loop
        let persistentAttempts = LockedBox(0)
        let persistentInvalidClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            let params = parseFormBody(body)
            if params["auth_session"] == nil {
                persistentAttempts.set(persistentAttempts.get() + 1)
                return httpResponse(
                    url: req.url!,
                    status: 403,
                    body: #"{"error":"insufficient_authorization","auth_session":"sess-loop","webauthn_request_options":{"challenge":"AQI","rpId":"auth-staging.sokoly.systems"}}"#
                )
            }
            return httpResponse(url: req.url!, status: 400, body: #"{"error":"invalid_session"}"#)
        }
        await #expect(throws: AuthorizationChallengeError.invalidSession(description: nil)) {
            try await persistentInvalidClient.signIn { _ in sampleAssertion() }
        }
        #expect(persistentAttempts.get() == 2)

        // 5. 429 too_many_requests respects Retry-After header
        let rateLimitedClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            httpResponse(
                url: req.url!,
                status: 429,
                headers: ["Retry-After": "45", "Content-Type": "application/json"],
                body: #"{"error":"too_many_requests","error_description":"Slow down"}"#
            )
        }
        await #expect(
            throws: AuthorizationChallengeError.tooManyRequests(retryAfterSeconds: 45, description: "Slow down")
        ) {
            try await rateLimitedClient.startSignIn(pkce: .generate())
        }
    }

    @Test("HTTP 404 on /oidc/authorize_challenge fails immediately with no retry and no legacy fallback")
    func http404OnAuthorizeChallengeFailsImmediatelyWithoutRetryOrFallback() async throws {
        let signInLog = MockRequestLog()
        let signInClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            signInLog.append(
                method: req.httpMethod ?? "",
                url: req.url!,
                headers: req.allHTTPHeaderFields ?? [:],
                body: body
            )
            return httpResponse(url: req.url!, status: 404, body: "{}")
        }

        await #expect(throws: AuthorizationChallengeError.endpointNotAvailable) {
            try await signInClient.signIn { _ in sampleAssertion() }
        }
        #expect(signInLog.all().map(\.url.path) == [
            "/auth/v1/oidc/authorize_challenge",
        ])

        let createLog = MockRequestLog()
        let createClient = AuthorizationChallengeClient(settings: Self.testSettings) { req in
            let body = req.httpBody.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            createLog.append(
                method: req.httpMethod ?? "",
                url: req.url!,
                headers: req.allHTTPHeaderFields ?? [:],
                body: body
            )
            switch req.url?.path {
            case "/auth/v1/pow":
                return httpResponse(
                    url: req.url!,
                    status: 200,
                    contentType: "text/plain",
                    body: "1:8:1702684559:OyYuEP70pUiTa3NK:KLk3tEG+Kn79ROObaRMLptwWzYs4OFSfm0FACdAgQ9g:"
                )
            default:
                return httpResponse(url: req.url!, status: 404, body: "{}")
            }
        }

        await #expect(throws: AuthorizationChallengeError.endpointNotAvailable) {
            try await createClient.createAccount { _ in
                WebAuthnRegistrationPayload(
                    credentialID: Data([0x01]),
                    attestationObject: Data([0x02]),
                    clientDataJSON: Data([0x03])
                )
            }
        }
        #expect(createLog.all().map(\.url.path) == [
            "/auth/v1/pow",
            "/auth/v1/oidc/authorize_challenge",
        ])
    }
}

// MARK: - Test Helpers

private func sampleAssertion() -> WebAuthnAssertionPayload {
    WebAuthnAssertionPayload(
        credentialID: Data([0x01, 0x02]),
        authenticatorData: Data([0x03, 0x04]),
        clientDataJSON: Data(#"{"type":"webauthn.get"}"#.utf8),
        signature: Data([0x05, 0x06]),
        userHandle: nil
    )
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
    var mergedHeaders = headers ?? [:]
    if mergedHeaders["Content-Type"] == nil {
        mergedHeaders["Content-Type"] = contentType
    }
    let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: mergedHeaders)!
    return (Data(body.utf8), response)
}

private struct RecordedCall: Sendable {
    let method: String
    let url: URL
    let headers: [String: String]
    let body: String
}

private final class MockRequestLog: @unchecked Sendable {
    private let lock = NSLock()
    private var calls: [RecordedCall] = []

    func append(method: String, url: URL, headers: [String: String], body: String) {
        lock.withLock {
            calls.append(RecordedCall(method: method, url: url, headers: headers, body: body))
        }
    }

    func all() -> [RecordedCall] {
        lock.withLock { calls }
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
