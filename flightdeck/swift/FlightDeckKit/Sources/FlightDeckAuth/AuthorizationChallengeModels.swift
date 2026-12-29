import CryptoKit
import Foundation
import Security

/// URLs derived from a Rauthy issuer (`https://<auth-domain>/auth/v1`).
public struct AuthorizationChallengeEndpoints: Equatable, Sendable {
    public let issuer: URL
    public let authorizeChallenge: URL
    public let token: URL
    public let revoke: URL
    public let pow: URL
    /// The passkeys of the signed-in account, see `PasskeyManagementClient`.
    public let passkeysBase: URL
    public let sessionsBase: URL

    public init(issuer: URL) {
        self.issuer = Self.trimmedIssuer(issuer)
        self.authorizeChallenge = self.issuer.appendingPathComponent("oidc/authorize_challenge")
        self.token = self.issuer.appendingPathComponent("oidc/token")
        self.revoke = self.issuer.appendingPathComponent("oidc/revoke")
        self.pow = self.issuer.appendingPathComponent("pow")
        self.passkeysBase = self.issuer.appendingPathComponent("oidc/authorize_challenge/passkeys")
        self.sessionsBase = self.issuer.appendingPathComponent("oidc/authorize_challenge/sessions")
    }

    private static func trimmedIssuer(_ url: URL) -> URL {
        guard var components = URLComponents(url: url, resolvingAgainstBaseURL: false) else {
            return url
        }
        while components.path.count > 1 && components.path.hasSuffix("/") {
            components.path.removeLast()
        }
        return components.url ?? url
    }
}

/// Unpadded base64url helpers required by PKCE and WebAuthn `PublicKeyCredential.toJSON()`.
public enum AuthorizationChallengeBase64URL {
    public static func encode(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    public static func decode(_ string: String) -> Data? {
        var b64 = string
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "-", with: "+")
            .replacingOccurrences(of: "_", with: "/")
        let remainder = b64.count % 4
        if remainder == 1 {
            return nil
        }
        if remainder > 0 {
            b64 += String(repeating: "=", count: 4 - remainder)
        }
        return Data(base64Encoded: b64)
    }
}

/// Strict `application/x-www-form-urlencoded` encoder preserving exact unreserved characters.
public enum AuthorizationChallengeFormEncoder {
    private static let unreserved: CharacterSet = {
        var set = CharacterSet()
        set.insert(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
        return set
    }()

    public static func encodeString(_ parameters: [(String, String)]) -> String {
        parameters.map { key, value in
            let encodedKey = key.addingPercentEncoding(withAllowedCharacters: unreserved) ?? ""
            let encodedValue = value.addingPercentEncoding(withAllowedCharacters: unreserved) ?? ""
            return "\(encodedKey)=\(encodedValue)"
        }
        .joined(separator: "&")
    }

    public static func encode(_ parameters: [(String, String)]) -> Data {
        Data(encodeString(parameters).utf8)
    }
}

/// Per-attempt PKCE S256 verifier/challenge and OIDC nonce.
public struct AuthorizationChallengePKCE: Equatable, Sendable {
    public let codeVerifier: String
    public let codeChallenge: String
    public let nonce: String

    public init(codeVerifier: String, codeChallenge: String, nonce: String) {
        self.codeVerifier = codeVerifier
        self.codeChallenge = codeChallenge
        self.nonce = nonce
    }

    public static func generate() -> AuthorizationChallengePKCE {
        let verifier = randomUrlSafe(byteCount: 32)
        let challenge = AuthorizationChallengeBase64URL.encode(Data(SHA256.hash(data: Data(verifier.utf8))))
        let nonce = randomUrlSafe(byteCount: 16)
        return AuthorizationChallengePKCE(codeVerifier: verifier, codeChallenge: challenge, nonce: nonce)
    }

    private static func randomUrlSafe(byteCount: Int) -> String {
        var data = Data(count: byteCount)
        data.withUnsafeMutableBytes { ptr in
            if let base = ptr.baseAddress {
                _ = SecRandomCopyBytes(kSecRandomDefault, byteCount, base)
            }
        }
        return AuthorizationChallengeBase64URL.encode(data)
    }
}

public struct WebAuthnCredentialDescriptor: Codable, Equatable, Sendable {
    public let id: String
    public let type: String
    public let transports: [String]?

    public init(id: String, type: String = "public-key", transports: [String]? = nil) {
        self.id = id
        self.type = type
        self.transports = transports
    }
}

public struct WebAuthnRequestOptions: Codable, Equatable, Sendable {
    public let challenge: String
    public let rpId: String
    public let timeout: Int?
    public let allowCredentials: [WebAuthnCredentialDescriptor]
    public let userVerification: String?

    public init(
        challenge: String,
        rpId: String,
        timeout: Int? = nil,
        allowCredentials: [WebAuthnCredentialDescriptor] = [],
        userVerification: String? = nil
    ) {
        self.challenge = challenge
        self.rpId = rpId
        self.timeout = timeout
        self.allowCredentials = allowCredentials
        self.userVerification = userVerification
    }

    private enum CodingKeys: String, CodingKey {
        case challenge
        case rpId
        case timeout
        case allowCredentials
        case userVerification
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        challenge = try container.decode(String.self, forKey: .challenge)
        rpId = try container.decode(String.self, forKey: .rpId)
        timeout = try container.decodeIfPresent(Int.self, forKey: .timeout)
        allowCredentials = try container.decodeIfPresent([WebAuthnCredentialDescriptor].self, forKey: .allowCredentials) ?? []
        userVerification = try container.decodeIfPresent(String.self, forKey: .userVerification)
    }
}

public struct WebAuthnRelyingParty: Codable, Equatable, Sendable {
    public let id: String
    public let name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
    }
}

public struct WebAuthnUserEntity: Codable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let displayName: String

    public init(id: String, name: String, displayName: String) {
        self.id = id
        self.name = name
        self.displayName = displayName
    }
}

public struct WebAuthnPubKeyCredParam: Codable, Equatable, Sendable {
    public let type: String
    public let alg: Int

    public init(type: String = "public-key", alg: Int) {
        self.type = type
        self.alg = alg
    }
}

public struct WebAuthnAuthenticatorSelection: Codable, Equatable, Sendable {
    public let authenticatorAttachment: String?
    public let residentKey: String?
    public let userVerification: String?

    public init(
        authenticatorAttachment: String? = nil,
        residentKey: String? = nil,
        userVerification: String? = nil
    ) {
        self.authenticatorAttachment = authenticatorAttachment
        self.residentKey = residentKey
        self.userVerification = userVerification
    }
}

public struct WebAuthnCreationOptions: Codable, Equatable, Sendable {
    public let rp: WebAuthnRelyingParty
    public let user: WebAuthnUserEntity
    public let challenge: String
    public let pubKeyCredParams: [WebAuthnPubKeyCredParam]
    public let timeout: Int?
    public let excludeCredentials: [WebAuthnCredentialDescriptor]
    public let attestation: String?
    public let authenticatorSelection: WebAuthnAuthenticatorSelection?

    public init(
        rp: WebAuthnRelyingParty,
        user: WebAuthnUserEntity,
        challenge: String,
        pubKeyCredParams: [WebAuthnPubKeyCredParam],
        timeout: Int? = nil,
        excludeCredentials: [WebAuthnCredentialDescriptor] = [],
        attestation: String? = nil,
        authenticatorSelection: WebAuthnAuthenticatorSelection? = nil
    ) {
        self.rp = rp
        self.user = user
        self.challenge = challenge
        self.pubKeyCredParams = pubKeyCredParams
        self.timeout = timeout
        self.excludeCredentials = excludeCredentials
        self.attestation = attestation
        self.authenticatorSelection = authenticatorSelection
    }

    private enum CodingKeys: String, CodingKey {
        case rp
        case user
        case challenge
        case pubKeyCredParams
        case timeout
        case excludeCredentials
        case attestation
        case authenticatorSelection
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        rp = try container.decode(WebAuthnRelyingParty.self, forKey: .rp)
        user = try container.decode(WebAuthnUserEntity.self, forKey: .user)
        challenge = try container.decode(String.self, forKey: .challenge)
        pubKeyCredParams = try container.decodeIfPresent([WebAuthnPubKeyCredParam].self, forKey: .pubKeyCredParams) ?? []
        timeout = try container.decodeIfPresent(Int.self, forKey: .timeout)
        excludeCredentials = try container.decodeIfPresent([WebAuthnCredentialDescriptor].self, forKey: .excludeCredentials) ?? []
        attestation = try container.decodeIfPresent(String.self, forKey: .attestation)
        authenticatorSelection = try container.decodeIfPresent(WebAuthnAuthenticatorSelection.self, forKey: .authenticatorSelection)
    }
}

/// WebAuthn `AuthenticationResponseJSON` matching `PublicKeyCredential.toJSON()`.
public struct WebAuthnAssertionPayload: Equatable, Sendable {
    public let credentialID: Data
    public let authenticatorData: Data
    public let clientDataJSON: Data
    public let signature: Data
    public let userHandle: Data?

    public init(
        credentialID: Data,
        authenticatorData: Data,
        clientDataJSON: Data,
        signature: Data,
        userHandle: Data? = nil
    ) {
        self.credentialID = credentialID
        self.authenticatorData = authenticatorData
        self.clientDataJSON = clientDataJSON
        self.signature = signature
        self.userHandle = userHandle
    }

    /// The `PublicKeyCredential.toJSON()` as a value, for a request with a JSON body.
    var wire: AssertionWireJSON {
        let encodedID = AuthorizationChallengeBase64URL.encode(credentialID)
        let response = AssertionResponseJSON(
            authenticatorData: AuthorizationChallengeBase64URL.encode(authenticatorData),
            clientDataJSON: AuthorizationChallengeBase64URL.encode(clientDataJSON),
            signature: AuthorizationChallengeBase64URL.encode(signature),
            userHandle: userHandle.flatMap { $0.isEmpty ? nil : AuthorizationChallengeBase64URL.encode($0) }
        )
        return AssertionWireJSON(
            id: encodedID,
            rawId: encodedID,
            type: "public-key",
            response: response,
            clientExtensionResults: [:]
        )
    }

    public func toJSONString() throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        let data = try encoder.encode(wire)
        guard let json = String(data: data, encoding: .utf8) else {
            throw AuthorizationChallengeError.invalidResponse("Failed to encode WebAuthn assertion JSON.")
        }
        return json
    }
}

struct AssertionWireJSON: Encodable {
    let id: String
    let rawId: String
    let type: String
    let response: AssertionResponseJSON
    let clientExtensionResults: [String: String]
}

struct AssertionResponseJSON: Encodable {
    let authenticatorData: String
    let clientDataJSON: String
    let signature: String
    let userHandle: String?
}

/// WebAuthn `RegistrationResponseJSON` matching `PublicKeyCredential.toJSON()`.
public struct WebAuthnRegistrationPayload: Equatable, Sendable {
    public let credentialID: Data
    public let attestationObject: Data
    public let clientDataJSON: Data
    public let transports: [String]?

    public init(
        credentialID: Data,
        attestationObject: Data,
        clientDataJSON: Data,
        transports: [String]? = nil
    ) {
        self.credentialID = credentialID
        self.attestationObject = attestationObject
        self.clientDataJSON = clientDataJSON
        self.transports = transports
    }

    /// The `PublicKeyCredential.toJSON()` as a value, for a request with a JSON body.
    var wire: RegistrationWireJSON {
        let encodedID = AuthorizationChallengeBase64URL.encode(credentialID)
        let nonEmptyTransports = transports?.filter { !$0.isEmpty }
        let response = RegistrationResponseWireJSON(
            attestationObject: AuthorizationChallengeBase64URL.encode(attestationObject),
            clientDataJSON: AuthorizationChallengeBase64URL.encode(clientDataJSON),
            transports: (nonEmptyTransports?.isEmpty == false) ? nonEmptyTransports : nil
        )
        return RegistrationWireJSON(
            id: encodedID,
            rawId: encodedID,
            type: "public-key",
            response: response,
            clientExtensionResults: [:]
        )
    }

    public func toJSONString() throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        let data = try encoder.encode(wire)
        guard let json = String(data: data, encoding: .utf8) else {
            throw AuthorizationChallengeError.invalidResponse("Failed to encode WebAuthn registration JSON.")
        }
        return json
    }
}

struct RegistrationWireJSON: Encodable {
    let id: String
    let rawId: String
    let type: String
    let response: RegistrationResponseWireJSON
    let clientExtensionResults: [String: String]
}

struct RegistrationResponseWireJSON: Encodable {
    let attestationObject: String
    let clientDataJSON: String
    let transports: [String]?
}

public struct AuthorizationChallengeSignInStart: Equatable, Sendable {
    public let authSession: String
    public let requestOptions: WebAuthnRequestOptions

    public init(authSession: String, requestOptions: WebAuthnRequestOptions) {
        self.authSession = authSession
        self.requestOptions = requestOptions
    }
}

public struct AuthorizationChallengeCreateStart: Equatable, Sendable {
    public let authSession: String
    public let creationOptions: WebAuthnCreationOptions

    public init(authSession: String, creationOptions: WebAuthnCreationOptions) {
        self.authSession = authSession
        self.creationOptions = creationOptions
    }
}

public enum AccountCreationPhase: Equatable, Sendable {
    case preparing
    case awaitingPasskey
    case finishing
}

public enum AuthorizationChallengeError: Error, LocalizedError, Equatable, Sendable {
    case redirectToWeb(description: String?)
    case invalidSession(description: String?)
    case accessDenied(description: String?, relyingPartyId: String? = nil, credentialID: Data? = nil)
    case orphanedPasskey(relyingPartyId: String, credentialID: Data)
    /// The passkey opened another account than the one that is signed in.
    case otherAccount
    case tooManyRequests(retryAfterSeconds: Int?, description: String?)
    case endpointNotAvailable
    case invalidPowChallenge(String)
    case invalidResponse(String)
    case serverError(status: Int, error: String?, description: String?)

    public var errorDescription: String? {
        switch self {
        case let .redirectToWeb(description):
            return description ?? "Sign-in requires completing verification in the browser."
        case let .invalidSession(description):
            return description ?? "Your sign-in session expired or was invalid. Please try again."
        case .accessDenied:
            return "This passkey is not known to the server"
        case .orphanedPasskey:
            return "This passkey was not registered. Create the account again."
        case .otherAccount:
            return "That passkey belongs to another account. Use one of the account that is signed in."
        case let .tooManyRequests(retryAfterSeconds, _):
            if let retryAfterSeconds, retryAfterSeconds > 0 {
                let minutes = max(1, (retryAfterSeconds + 59) / 60)
                return minutes == 1
                    ? "Too many attempts, try again in 1 minute"
                    : "Too many attempts, try again in \(minutes) minutes"
            }
            return "Too many attempts, try again in a few minutes"
        case .endpointNotAvailable:
            return "Sign-in is currently unavailable on this server. You can sign in using the browser."
        case let .invalidPowChallenge(message):
            return "Invalid proof-of-work challenge: \(message)"
        case let .invalidResponse(message):
            return "Unexpected authorization server response: \(message)"
        case let .serverError(status, error, description):
            if let description, !description.isEmpty {
                return description
            }
            if let error, !error.isEmpty {
                return "Sign-in failed (\(status): \(error))."
            }
            return "Sign-in server returned HTTP \(status)."
        }
    }
}
