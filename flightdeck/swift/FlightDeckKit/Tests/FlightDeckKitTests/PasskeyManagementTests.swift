import AuthgateKit
import Foundation
import Testing
@testable import FlightDeckAuth

struct PasskeyManagementTests {
    private static let settings = OidcSettings(
        issuer: URL(string: "https://auth-staging.sokoly.systems/auth/v1/")!,
        clientId: "flightdeck-ipad",
        redirectUri: URL(string: "flightdeck://oauth/callback")!,
        scopes: ["openid", "email"]
    )

    private static func client(_ server: PasskeyServer) -> PasskeyManagementClient {
        PasskeyManagementClient(settings: settings, accessToken: { "token-1" }, http: { try server.answer($0) })
    }

    private static let iCloud = WebAuthnAssertionPayload(
        credentialID: Data([0x01]), authenticatorData: Data([0x02]), clientDataJSON: Data("{}".utf8),
        signature: Data([0x03]), userHandle: Data([0x04])
    )
    private static let phone = WebAuthnRegistrationPayload(
        credentialID: Data([0x11, 0x22]), attestationObject: Data([0x33]), clientDataJSON: Data("{}".utf8)
    )

    @Test("The list is asked for with the app's token and sorted by age")
    func list() async throws {
        let server = PasskeyServer(names: ["iPad", "Backup"])
        let passkeys = try await Self.client(server).passkeys()

        #expect(passkeys.map(\.name) == ["iPad", "Backup"])
        #expect(passkeys.first?.registered == Date(timeIntervalSince1970: 1_000))
        let request = try #require(server.requests.first)
        #expect(request.url?.path == "/auth/v1/oidc/authorize_challenge/passkeys")
        #expect(request.httpMethod == "GET")
        #expect(request.value(forHTTPHeaderField: "Authorization") == "Bearer token-1")
        #expect(request.value(forHTTPHeaderField: "User-Agent")?.isEmpty == false)
    }

    @Test("Adding confirms with a passkey of the account, creates the new one and names it")
    func add() async throws {
        let server = PasskeyServer(names: ["iPad"])
        let excluded = Box<[String]>([])
        let added = try await Self.client(server).add(
            name: " Android phone ",
            confirm: { options in
                #expect(options.userVerification == "required")
                return Self.iCloud
            },
            create: { options in
                excluded.value = options.excludeCredentials.map(\.id)
                return Self.phone
            }
        )

        #expect(added.passkeys.map(\.name) == ["iPad", "Android phone"])
        #expect(added.credentialID == Self.phone.credentialID)
        #expect(excluded.value == ["AQ"])
        // The server takes JSON with the credential as an object, not as a text.
        let body = try #require(server.body(of: "add/finish"))
        let credential = try #require(body["webauthn_registration_response"] as? [String: Any])
        #expect(credential["id"] as? String == "ESI")
        #expect(credential["type"] as? String == "public-key")
        #expect(body["passkey_name"] as? String == "Android phone")
        #expect((server.body(of: "add")?["webauthn_response"] as? [String: Any])?["id"] as? String == "AQ")
        #expect(server.body(of: "step_up")?["passkey_name"] == nil)
    }

    @Test("A name that is taken is refused before the pilot is asked for a passkey")
    func takenName() async {
        let server = PasskeyServer(names: ["iPad"])
        await #expect(throws: PasskeyManagementError.nameTaken) {
            try await Self.client(server).add(
                name: "iPad",
                confirm: { _ in
                    Issue.record("asked for a passkey")
                    return Self.iCloud
                },
                create: { _ in Self.phone }
            )
        }
    }

    @Test("A sign-in that is too old needs a new one, before any prompt")
    func oldSignIn() async {
        let server = PasskeyServer(names: ["iPad"])
        server.acceptsToken = false
        await #expect(throws: PasskeyManagementError.signInNeeded) { try await Self.client(server).passkeys() }
        await #expect(throws: PasskeyManagementError.signInNeeded) {
            try await Self.client(server).add(name: "Phone", confirm: { _ in Self.iCloud }, create: { _ in Self.phone })
        }
        #expect(server.body(of: "step_up") == nil)
    }

    @Test("A passkey that was saved counts as added although the answer was lost", arguments: [1, 2])
    func lostAnswer(times: Int) async throws {
        let server = PasskeyServer(names: ["iPad"])
        server.lostAnswers = ["add/finish": times]
        let unknown = Box<[Data]>([])
        let added = try await Self.client(server).add(
            name: "Phone", confirm: { _ in Self.iCloud }, create: { _ in Self.phone },
            reportUnknownCredential: { _, id in unknown.value.append(id) }
        )
        #expect(added.passkeys.map(\.name) == ["iPad", "Phone"])
        #expect(unknown.value.isEmpty)
    }

    @Test("A passkey that never reached the server is removed only once the server says so")
    func lostRequest() async {
        let server = PasskeyServer(names: ["iPad"])
        server.lostRequests = ["add/finish": 2]
        let unknown = Box<[Data]>([])
        await #expect(throws: PasskeyManagementError.refused) {
            try await Self.client(server).add(
                name: "Phone", confirm: { _ in Self.iCloud }, create: { _ in Self.phone },
                reportUnknownCredential: { rpId, id in
                    #expect(rpId == "auth-staging.sokoly.systems")
                    unknown.value.append(id)
                }
            )
        }
        #expect(unknown.value == [Self.phone.credentialID])

        // Without a connection nobody knows, and a passkey that may be on the server has to stay.
        let offline = PasskeyServer(names: ["iPad"])
        unknown.value = []
        await #expect(throws: PasskeyManagementError.outcomeUnknown) {
            try await Self.client(offline).add(
                name: "Phone", confirm: { _ in Self.iCloud },
                create: { _ in
                    offline.isReachable = false
                    return Self.phone
                },
                reportUnknownCredential: { _, id in unknown.value.append(id) }
            )
        }
        #expect(unknown.value.isEmpty)
    }

    @Test("Deleting confirms for this passkey and returns what is left")
    func delete() async throws {
        let server = PasskeyServer(names: ["iPad", "Phone"])
        let left = try await Self.client(server).delete(name: "Phone") { _ in Self.iCloud }
        #expect(left.map(\.name) == ["iPad"])
        #expect(server.body(of: "step_up")?["operation"] as? String == "delete")
        #expect(server.body(of: "step_up")?["passkey_name"] as? String == "Phone")

        await #expect(throws: PasskeyManagementError.refused) {
            try await Self.client(server).delete(name: "iPad") { _ in Self.iCloud }
        }
    }

    @Test("A deletion counts although its answer was lost")
    func lostDeletion() async throws {
        let server = PasskeyServer(names: ["iPad", "Phone"])
        server.lostAnswers = ["delete": 1]
        #expect(try await Self.client(server).delete(name: "Phone") { _ in Self.iCloud }.map(\.name) == ["iPad"])
    }

    @Test("Answers of the server become what the pilot can do about them")
    func errors() async {
        let answers: [(Int, String, [String: String], PasskeyManagementError)] = [
            (404, "{}", [:], .notAvailable),
            (429, "<html>", ["Retry-After": "90"], .tooManyAttempts(retryAfterSeconds: 90)),
            (400, #"{"error":"invalid_session"}"#, [:], .expired),
            (500, #"{"error":"server_error","error_description":"Down"}"#, [:], .server(status: 500, description: "Down")),
        ]
        for (status, body, headers, expected) in answers {
            let client = PasskeyManagementClient(settings: Self.settings, accessToken: { "t" }) { request in
                httpAnswer(request, status, body, headers: headers)
            }
            await #expect(throws: expected) { try await client.passkeys() }
        }
        #expect(PasskeyManagementError.tooManyAttempts(retryAfterSeconds: 90).errorDescription?.contains("2 minutes") == true)
    }

    @Test("Names are what the server accepts")
    func names() {
        #expect(PasskeyName.corrected("Fang\u{2019}s iPad") == "Fang's iPad")
        #expect(PasskeyName.corrected("Yubi_Key (5C) \u{2013} blue") == "YubiKey 5C - blue")
        #expect(PasskeyName.corrected("手机 2") == "手机 2")
        #expect(PasskeyName.corrected("Phone ") == "Phone ")
        #expect(PasskeyName.final("  Phone ") == "Phone")
        #expect(PasskeyName.corrected(String(repeating: "a", count: 40)).count == 32)
        // 32 is a number of code points: an accent of its own is one, and is not torn from its letter.
        #expect(PasskeyName.corrected(String(repeating: "e\u{301}", count: 20)).unicodeScalars.count == 32)
        #expect(PasskeyName.corrected("a" + String(repeating: "e\u{301}", count: 20)).unicodeScalars.count == 31)
    }

    @Test("Confirming with a passkey of another account is refused and its sign-in given back")
    func otherAccount() async throws {
        let revoked = Box<[String]>([])
        let client = AuthorizationChallengeClient(settings: Self.settings) { request in
            let body = request.httpBody.map { String(decoding: $0, as: UTF8.self) } ?? ""
            switch request.url?.lastPathComponent {
            case "authorize_challenge" where body.contains("auth_session="):
                return httpAnswer(request, 200, #"{"authorization_code":"c"}"#)
            case "authorize_challenge":
                return httpAnswer(request, 403, """
                {"error":"insufficient_authorization","auth_session":"s",
                 "webauthn_request_options":{"challenge":"BAUG","rpId":"auth-staging.sokoly.systems"}}
                """)
            case "token":
                let claims = AuthorizationChallengeBase64URL.encode(Data(#"{"sub":"pilot-2"}"#.utf8))
                return httpAnswer(request, 200, #"{"access_token":"h.\#(claims).s","refresh_token":"r2","expires_in":600}"#)
            default:
                revoked.value.append(body)
                return httpAnswer(request, 200, "")
            }
        }

        await #expect(throws: AuthorizationChallengeError.otherAccount) {
            try await client.signIn(subject: "pilot-1") { _ in Self.iCloud }
        }
        #expect(revoked.value.count == 1)
        #expect(revoked.value.first?.contains("token=r2") == true)
        #expect(try await client.signIn(subject: "pilot-2") { _ in Self.iCloud }.refreshToken == "r2")
        #expect(revoked.value.count == 1)
    }
}

/// The passkey endpoints of the identity service, with its rules: a step-up is good for one request
/// of its operation, a name can be used once, and the last passkey stays.
private final class PasskeyServer: @unchecked Sendable {
    private let lock = NSLock()
    private var passkeys: [(name: String, registered: Int)]
    private var stepUps: [String: String] = [:]
    private var registrations: Set<String> = []
    private var issued = 0
    private(set) var requests: [URLRequest] = []
    var acceptsToken = true
    var isReachable = true
    /// How many requests of an endpoint never arrive.
    var lostRequests: [String: Int] = [:]
    /// How many requests of an endpoint are done without the app hearing of it.
    var lostAnswers: [String: Int] = [:]

    init(names: [String]) {
        passkeys = names.enumerated().map { ($1, ($0 + 1) * 1_000) }
    }

    func body(of path: String) -> [String: Any]? {
        lock.withLock { requests.last { Self.path(of: $0) == path } }.flatMap(Self.json)
    }

    func answer(_ request: URLRequest) throws -> (Data, URLResponse) {
        try lock.withLock {
            let path = Self.path(of: request)
            guard isReachable, !Self.take(&lostRequests, path) else { throw URLError(.notConnectedToInternet) }
            requests.append(request)
            let (status, body) = acceptsToken ? handle(path, Self.json(request) ?? [:]) : (401, ["error": "invalid_token"])
            if Self.take(&lostAnswers, path) { throw URLError(.networkConnectionLost) }
            let data = try JSONSerialization.data(withJSONObject: body)
            return httpAnswer(request, status, String(decoding: data, as: UTF8.self))
        }
    }

    private func handle(_ path: String, _ body: [String: Any]) -> (Int, [String: Any]) {
        let name = body["passkey_name"] as? String
        switch path {
        case "":
            return (200, list)
        case "step_up":
            stepUps[nextID()] = "\(body["operation"] ?? "") \(name ?? "")"
            return (200, ["step_up": "\(issued)", "expires_in": 300, "webauthn_request_options": [
                "challenge": "BAUG", "rpId": "auth-staging.sokoly.systems", "userVerification": "required",
                "allowCredentials": [["type": "public-key", "id": "AQ"]],
            ]])
        case "add":
            guard takeStepUp(body, for: "add ") else { return (400, ["error": "invalid_session"]) }
            registrations.insert(nextID())
            return (200, ["registration": "\(issued)", "expires_in": 300, "webauthn_creation_options": [
                "rp": ["id": "auth-staging.sokoly.systems", "name": "Sokoly"],
                "user": ["id": "BA", "name": "pilot", "displayName": "pilot"], "challenge": "BAUG",
                "pubKeyCredParams": [["type": "public-key", "alg": -7]],
                "excludeCredentials": [["type": "public-key", "id": "AQ"]],
            ]])
        case "add/finish":
            guard let name, !passkeys.contains(where: { $0.name == name }) else {
                return (400, ["error": "invalid_request", "error_description": "the name is taken"])
            }
            guard registrations.remove(body["registration"] as? String ?? "") != nil else {
                return (400, ["error": "invalid_session"])
            }
            passkeys.append((name, 9_000))
            return (201, list)
        case "delete":
            guard let name, takeStepUp(body, for: "delete \(name)") else { return (400, ["error": "invalid_session"]) }
            guard passkeys.count > 1 else { return (400, ["error": "access_denied"]) }
            passkeys.removeAll { $0.name == name }
            return (200, list)
        default:
            return (404, [:])
        }
    }

    private var list: [String: Any] {
        ["passkeys": passkeys.reversed().map {
            ["name": $0.name, "registered": $0.registered, "last_used": $0.registered, "description": NSNull()] as [String: Any]
        }]
    }

    private func nextID() -> String {
        issued += 1
        return "\(issued)"
    }

    private func takeStepUp(_ body: [String: Any], for operation: String) -> Bool {
        body["webauthn_response"] is [String: Any]
            && stepUps.removeValue(forKey: body["step_up"] as? String ?? "") == operation
    }

    private static func take(_ counts: inout [String: Int], _ path: String) -> Bool {
        guard let left = counts[path], left > 0 else { return false }
        counts[path] = left - 1
        return true
    }

    private static func path(of request: URLRequest) -> String {
        let parts = request.url?.path.components(separatedBy: "/authorize_challenge/passkeys") ?? []
        return parts.last?.trimmingCharacters(in: CharacterSet(charactersIn: "/")) ?? ""
    }

    private static func json(_ request: URLRequest) -> [String: Any]? {
        request.httpBody.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
    }
}

private func httpAnswer(
    _ request: URLRequest, _ status: Int, _ body: String, headers: [String: String] = [:]
) -> (Data, URLResponse) {
    let response = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: "HTTP/2", headerFields: headers)!
    return (Data(body.utf8), response)
}

private final class Box<Value: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var stored: Value

    init(_ value: Value) { stored = value }

    var value: Value {
        get { lock.withLock { stored } }
        set { lock.withLock { stored = newValue } }
    }
}
