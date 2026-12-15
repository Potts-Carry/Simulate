import Foundation

public enum CredentialInstallError: Error, LocalizedError, Equatable, Sendable {
    case notForThisDevice
    case expired(Date)

    public var errorDescription: String? {
        switch self {
        case .notForThisDevice:
            return "This credential was issued to a different device key. Send this device's key to the operator and ask for a new one."
        case let .expired(date):
            return "This credential expired on \(date.formatted(date: .abbreviated, time: .omitted))."
        }
    }
}

/// Device-key and credential operations for the registration flow: show the
/// device key, install the credential the operator issued, report status.
public struct DeviceCredentialManager: Sendable {
    private let credentials: CredentialStore
    private let bridge: any HolderBridge

    public init(credentials: CredentialStore = CredentialStore(), bridge: any HolderBridge = CHolderBridge()) {
        self.credentials = credentials
        self.bridge = bridge
    }

    /// This device's public key as a JWK, creating the key on first use.
    public func deviceKeyJwk() throws -> String {
        try DeviceSigningKey.loadOrCreate().publicJwkJson
    }

    /// Checks the credential is bound to this device and not expired, then stores it.
    @discardableResult
    public func install(_ credential: String, now: Date = Date()) throws -> CredentialInfo {
        let trimmed = credential.trimmingCharacters(in: .whitespacesAndNewlines)
        let info = try bridge.inspect(credential: trimmed, deviceJwkJson: deviceKeyJwk())
        guard info.boundToDevice == true else { throw CredentialInstallError.notForThisDevice }
        if let exp = info.expiresAt, exp <= now { throw CredentialInstallError.expired(exp) }
        try credentials.save(trimmed)
        return info
    }

    /// The stored credential's metadata, or `nil` if there is none (or it cannot be read).
    public func status() -> CredentialInfo? {
        guard let credential = credentials.load(),
              let jwk = try? DeviceSigningKey.loadOrCreate().publicJwkJson
        else { return nil }
        return try? bridge.inspect(credential: credential, deviceJwkJson: jwk)
    }

    public func removeCredential() {
        credentials.delete()
    }
}

/// What the credential page sends to the operator (`<label>.fdreq`): this device's public key and
/// a label. Public data only. `flightdeck-issuer issue --request <file>` reads it
/// (sokoly-cloud docs/design-aerocred-client.md §7.1).
public struct CredentialRequest: Sendable, Equatable {
    public static let fileExtension = "fdreq"
    /// Extension of the credential file the operator sends back.
    public static let credentialFileExtension = "fdcred"
    static let type = "flightdeck-credential-request"

    public let label: String
    public let holderJwkJson: String

    public init(label: String, holderJwkJson: String) {
        self.label = label
        self.holderJwkJson = holderJwkJson
    }

    /// `{"type":"flightdeck-credential-request","version":1,"label":…,"holder_jwk":{…}}`.
    public func fileData() throws -> Data {
        let jwk = try JSONSerialization.jsonObject(with: Data(holderJwkJson.utf8))
        let body: [String: Any] = [
            "type": Self.type,
            "version": 1,
            "label": label,
            "holder_jwk": jwk,
        ]
        return try JSONSerialization.data(withJSONObject: body, options: [.sortedKeys, .prettyPrinted])
    }

    /// A file name the operator can recognise: the label reduced to `[A-Za-z0-9-]`.
    public var fileName: String {
        let slug = label.unicodeScalars
            .map { CharacterSet.alphanumerics.contains($0) && $0.isASCII ? String($0) : "-" }
            .joined()
            .split(separator: "-", omittingEmptySubsequences: true)
            .joined(separator: "-")
        return "\(slug.isEmpty ? "flightdeck" : slug).\(Self.fileExtension)"
    }
}

extension DeviceCredentialManager {
    /// A credential request for this device (creating the device key on first use).
    public func makeRequest(label: String) throws -> CredentialRequest {
        let trimmed = label.trimmingCharacters(in: .whitespacesAndNewlines)
        return CredentialRequest(label: trimmed.isEmpty ? "flightdeck" : trimmed, holderJwkJson: try deviceKeyJwk())
    }

    /// Installs a credential from an opened `.fdcred` file.
    @discardableResult
    public func install(fileAt url: URL, now: Date = Date()) throws -> CredentialInfo {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let text = try String(contentsOf: url, encoding: .utf8)
        return try install(text, now: now)
    }
}
