import Foundation
import flightdeck_ffiFFI

/// Concise end-to-end encrypted cloud sync status displayed on the Account page.
public enum DocSyncUiState: Equatable, Sendable {
    case signedOut
    case syncing
    case synced(Date)
    case offline
    case needsPasskeyUnlock
}

/// Ephemeral WebAuthn Passkey PRF assertion output held strictly in volatile memory.
public struct PasskeyPrfAssertionMaterial: Sendable {
    public let credentialId: String
    public var prfSecret: Data
    public let prfSalt: Data

    public init(credentialId: String, prfSecret: Data, prfSalt: Data) {
        self.credentialId = credentialId
        self.prfSecret = prfSecret
        self.prfSalt = prfSalt
    }

    /// Best-effort zeroization of the ephemeral PRF secret bytes in memory.
    public mutating func zeroize() {
        prfSecret.resetBytes(in: 0..<prfSecret.count)
        prfSecret = Data()
    }
}

/// Thread-safe one-shot handoff passing a fresh Passkey PRF output from sign-in to `DocSyncEngine`.
public final class PasskeyPrfHandoffStore: @unchecked Sendable {
    public static let shared = PasskeyPrfHandoffStore()

    private let lock = NSLock()
    private var pending: PasskeyPrfAssertionMaterial?

    public init() {}

    public var hasPending: Bool {
        lock.withLock { pending != nil }
    }

    public func store(_ material: PasskeyPrfAssertionMaterial) {
        lock.withLock {
            pending?.zeroize()
            pending = material
        }
    }

    public func take() -> PasskeyPrfAssertionMaterial? {
        lock.withLock {
            let value = pending
            pending = nil
            return value
        }
    }

    public func clear() {
        lock.withLock {
            pending?.zeroize()
            pending = nil
        }
    }
}

/// Encrypted key-wrap record returned by `GET /v1/sync/keywraps`.
public struct DocSyncKeyWrapRecord: Codable, Equatable, Sendable {
    public let credentialId: String
    public let keyId: String
    public let prfSaltB64: String
    public let wrappedSmkB64: String
    public let kdfVersion: UInt32
    public let updatedUtc: String

    public init(
        credentialId: String,
        keyId: String,
        prfSaltB64: String,
        wrappedSmkB64: String,
        kdfVersion: UInt32 = 1,
        updatedUtc: String = ""
    ) {
        self.credentialId = credentialId
        self.keyId = keyId
        self.prfSaltB64 = prfSaltB64
        self.wrappedSmkB64 = wrappedSmkB64
        self.kdfVersion = kdfVersion
        self.updatedUtc = updatedUtc
    }

    enum CodingKeys: String, CodingKey {
        case credentialId = "credential_id"
        case keyId = "key_id"
        case prfSaltB64 = "prf_salt_b64"
        case wrappedSmkB64 = "wrapped_smk_b64"
        case kdfVersion = "kdf_version"
        case updatedUtc = "updated_utc"
    }
}

/// JSON payload emitted by Rust `flightdeck_doc_sync_wrap_smk_json` and sent via `PUT`.
public struct DocSyncKeyWrapUpload: Codable, Equatable, Sendable {
    public let keyId: String
    public let prfSaltB64: String
    public let wrappedSmkB64: String
    public let kdfVersion: UInt32

    public init(keyId: String, prfSaltB64: String, wrappedSmkB64: String, kdfVersion: UInt32 = 1) {
        self.keyId = keyId
        self.prfSaltB64 = prfSaltB64
        self.wrappedSmkB64 = wrappedSmkB64
        self.kdfVersion = kdfVersion
    }

    enum CodingKeys: String, CodingKey {
        case keyId = "key_id"
        case prfSaltB64 = "prf_salt_b64"
        case wrappedSmkB64 = "wrapped_smk_b64"
        case kdfVersion = "kdf_version"
    }
}

private struct ListKeyWrapsEnvelope: Decodable {
    let wraps: [DocSyncKeyWrapRecord]
}

/// Thin Swift wrapper over Rust `flightdeck_doc_sync_{prf_salt,wrap_smk_json,unwrap_smk}`.
public enum DocSyncCrypto {
    /// Application-wide 32-byte WebAuthn PRF evaluation input (`eval.first`).
    public static func globalPrfSalt() -> Data {
        prfSalt(userId: nil)
    }

    /// Deterministic 32-byte PRF salt (global when `userId` is nil/empty, per-user otherwise).
    public static func prfSalt(userId: String?) -> Data {
        var out = Data(count: 32)
        let ok = out.withUnsafeMutableBytes { raw -> Bool in
            guard let ptr = raw.bindMemory(to: UInt8.self).baseAddress else { return false }
            if let userId, !userId.isEmpty {
                return userId.withCString { cUid in flightdeck_doc_sync_prf_salt(cUid, ptr) }
            }
            return flightdeck_doc_sync_prf_salt(nil, ptr)
        }
        return ok ? out : Data()
    }

    /// Wraps a 32-byte SMK using the Passkey PRF secret inside Rust (`XChaCha20-Poly1305`).
    public static func wrapSmk(
        smk: Data,
        prfSecret: Data,
        prfSalt: Data?,
        userId: String,
        credentialId: String
    ) -> DocSyncKeyWrapUpload? {
        guard smk.count == 32, prfSecret.count == 32, !userId.isEmpty, !credentialId.isEmpty else {
            return nil
        }
        let buf: FlightDeckByteBuffer = smk.withUnsafeBytes { smkRaw in
            prfSecret.withUnsafeBytes { prfRaw in
                userId.withCString { cUid in
                    credentialId.withCString { cCred in
                        guard let smkPtr = smkRaw.bindMemory(to: UInt8.self).baseAddress,
                              let prfPtr = prfRaw.bindMemory(to: UInt8.self).baseAddress else {
                            return FlightDeckByteBuffer(ptr: nil, len: 0, cap: 0)
                        }
                        if let prfSalt, prfSalt.count == 32 {
                            return prfSalt.withUnsafeBytes { saltRaw in
                                flightdeck_doc_sync_wrap_smk_json(
                                    smkPtr, smk.count, prfPtr, prfSecret.count,
                                    saltRaw.bindMemory(to: UInt8.self).baseAddress, prfSalt.count,
                                    cUid, cCred
                                )
                            }
                        }
                        return flightdeck_doc_sync_wrap_smk_json(
                            smkPtr, smk.count, prfPtr, prfSecret.count, nil, 0, cUid, cCred
                        )
                    }
                }
            }
        }
        defer { flightdeck_byte_buffer_free(buf) }
        guard let ptr = buf.ptr, buf.len > 0 else { return nil }
        return try? JSONDecoder().decode(DocSyncKeyWrapUpload.self, from: Data(bytes: ptr, count: buf.len))
    }

    /// Unwraps an encrypted key-wrap envelope inside Rust, verifying AAD and `expectedKeyId`.
    public static func unwrapSmk(
        wrappedSmkB64: String,
        prfSecret: Data,
        userId: String,
        credentialId: String,
        expectedKeyId: String
    ) -> Data? {
        guard prfSecret.count == 32, !wrappedSmkB64.isEmpty, !userId.isEmpty, !credentialId.isEmpty else {
            return nil
        }
        var out = Data(count: 32)
        let ok = wrappedSmkB64.withCString { cB64 in
            prfSecret.withUnsafeBytes { prfRaw in
                userId.withCString { cUid in
                    credentialId.withCString { cCred in
                        expectedKeyId.withCString { cKeyId in
                            out.withUnsafeMutableBytes { outRaw in
                                guard let prfPtr = prfRaw.bindMemory(to: UInt8.self).baseAddress,
                                      let outPtr = outRaw.bindMemory(to: UInt8.self).baseAddress else {
                                    return false
                                }
                                return flightdeck_doc_sync_unwrap_smk(
                                    cB64, prfPtr, prfSecret.count, cUid, cCred, cKeyId, outPtr
                                )
                            }
                        }
                    }
                }
            }
        }
        return ok ? out : nil
    }
}

/// Thin stateless HTTP pipe for `GET /v1/sync/keywraps` and `PUT /v1/sync/keywraps/{credential_id}`.
public actor DocSyncKeyWrapTransport {
    public typealias ListHandler = @Sendable (_ baseURL: URL, _ authorizationHeader: String) async -> DocSyncHttpResult
    public typealias PutHandler = @Sendable (_ baseURL: URL, _ credentialId: String, _ body: Data, _ authorizationHeader: String) async -> DocSyncHttpResult

    private let listHandler: ListHandler
    private let putHandler: PutHandler

    public init(listHandler: @escaping ListHandler, putHandler: @escaping PutHandler) {
        self.listHandler = listHandler
        self.putHandler = putHandler
    }

    public init() {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 30
        config.httpShouldSetCookies = false
        config.urlCredentialStorage = nil
        let session = URLSession(configuration: config)
        self.listHandler = { baseURL, authHeader in
            guard let url = URL(string: "/v1/sync/keywraps", relativeTo: baseURL)?.absoluteURL else {
                return DocSyncHttpResult(statusCode: 0, body: "")
            }
            var request = URLRequest(url: url)
            request.httpMethod = "GET"
            request.setValue("no-store", forHTTPHeaderField: "Cache-Control")
            request.setValue(authHeader, forHTTPHeaderField: "Authorization")
            return await Self.execute(session: session, request: request)
        }
        self.putHandler = { baseURL, credentialId, body, authHeader in
            guard let encoded = credentialId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
                  let url = URL(string: "/v1/sync/keywraps/\(encoded)", relativeTo: baseURL)?.absoluteURL else {
                return DocSyncHttpResult(statusCode: 0, body: "")
            }
            var request = URLRequest(url: url)
            request.httpMethod = "PUT"
            request.httpBody = body
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.setValue("no-store", forHTTPHeaderField: "Cache-Control")
            request.setValue(authHeader, forHTTPHeaderField: "Authorization")
            return await Self.execute(session: session, request: request)
        }
    }

    private static func execute(session: URLSession, request: URLRequest) async -> DocSyncHttpResult {
        do {
            let (data, response) = try await session.data(for: request)
            guard let http = response as? HTTPURLResponse else {
                return DocSyncHttpResult(statusCode: 0, body: "")
            }
            return DocSyncHttpResult(
                statusCode: http.statusCode,
                body: String(data: data, encoding: .utf8) ?? ""
            )
        } catch {
            return DocSyncHttpResult(statusCode: 0, body: "")
        }
    }

    public func listWraps(
        baseURL: URL,
        authorizer: any RelayAuthorizationProvider
    ) async -> [DocSyncKeyWrapRecord]? {
        guard let url = URL(string: "/v1/sync/keywraps", relativeTo: baseURL)?.absoluteURL else { return nil }
        var authReq = URLRequest(url: url)
        authReq.httpMethod = "GET"
        do {
            try await authorizer.authorize(&authReq)
        } catch { return nil }
        let authHeader = authReq.value(forHTTPHeaderField: "Authorization") ?? ""
        let res = await listHandler(baseURL, authHeader)
        if res.statusCode == 401 {
            await authorizer.didReceiveUnauthorized()
            return nil
        }
        guard res.statusCode == 200,
              let data = res.body.data(using: .utf8),
              let decoded = try? JSONDecoder().decode(ListKeyWrapsEnvelope.self, from: data) else {
            return nil
        }
        return decoded.wraps
    }

    @discardableResult
    public func putWrap(
        baseURL: URL,
        credentialId: String,
        upload: DocSyncKeyWrapUpload,
        authorizer: any RelayAuthorizationProvider
    ) async -> Bool {
        guard let encoded = credentialId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
              let url = URL(string: "/v1/sync/keywraps/\(encoded)", relativeTo: baseURL)?.absoluteURL,
              let body = try? JSONEncoder().encode(upload) else { return false }
        var authReq = URLRequest(url: url)
        authReq.httpMethod = "PUT"
        do {
            try await authorizer.authorize(&authReq)
        } catch { return false }
        let authHeader = authReq.value(forHTTPHeaderField: "Authorization") ?? ""
        let res = await putHandler(baseURL, credentialId, body, authHeader)
        if res.statusCode == 401 {
            await authorizer.didReceiveUnauthorized()
            return false
        }
        return (200...299).contains(res.statusCode)
    }
}
