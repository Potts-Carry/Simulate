import AuthgateKit
import Foundation
import Security

public protocol PendingRevocationStore: Sendable {
    func loadPendingToken(for settings: OidcSettings) -> String?
    func savePendingToken(_ token: String?, for settings: OidcSettings)
}

/// Stores only an offline-queued refresh token in the device Keychain so revocation can be
/// retried on the next launch without retaining access/ID tokens or user claims.
public final class KeychainPendingRevocationStore: PendingRevocationStore, @unchecked Sendable {
    private static let service = "com.sokolysystems.flightdeck.oidc-pending-revocation"

    public init() {}

    public func loadPendingToken(for settings: OidcSettings) -> String? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: Self.accountKey(for: settings),
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var result: AnyObject?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess,
              let data = result as? Data
        else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    public func savePendingToken(_ token: String?, for settings: OidcSettings) {
        let account = Self.accountKey(for: settings)
        let deleteQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: account,
        ]
        SecItemDelete(deleteQuery as CFDictionary)
        guard let token, !token.isEmpty else { return }
        let item: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: account,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            kSecValueData as String: Data(token.utf8),
        ]
        SecItemAdd(item as CFDictionary, nil)
    }

    static func accountKey(for settings: OidcSettings) -> String {
        "\(settings.issuer.absoluteString)|\(settings.clientId)"
    }
}

public enum OidcRevocationOutcome: Equatable, Sendable {
    case revoked
    case endpointNotFound
    case queuedOffline
    case noToken
    case serverRejected(status: Int)
}

/// Canonical OIDC sign-out service:
/// - Always deletes local tokens and marks `signedOutByUser`.
/// - Revokes ONLY this device's refresh token via `POST {issuer}/oidc/revoke` (never `/oidc/logout`).
/// - Treats 404 as "nothing to do" while the endpoint is rolling out.
/// - Queues ONLY the refresh token in Keychain if offline and retries on next launch.
public struct OidcSignOutService: Sendable {
    private let http: @Sendable (URLRequest) async throws -> (Data, URLResponse)
    private let userAgent: String
    private let pendingStore: any PendingRevocationStore
    private let stateStore: OidcSignInStateStore
    private let identityStore: OidcAccountIdentityStore

    public init(
        http: @escaping @Sendable (URLRequest) async throws -> (Data, URLResponse) = { try await URLSession.shared.data(for: $0) },
        userAgent: String = AuthorizationChallengeClient.defaultUserAgent,
        pendingStore: any PendingRevocationStore = KeychainPendingRevocationStore(),
        stateStore: OidcSignInStateStore = OidcSignInStateStore(),
        identityStore: OidcAccountIdentityStore = OidcAccountIdentityStore()
    ) {
        self.http = http
        let trimmedUA = userAgent.trimmingCharacters(in: .whitespacesAndNewlines)
        self.userAgent = trimmedUA.isEmpty ? AuthorizationChallengeClient.defaultUserAgent : trimmedUA
        self.pendingStore = pendingStore
        self.stateStore = stateStore
        self.identityStore = identityStore
    }

    /// Single sign-out entry point for all EFB sign-out paths.
    @discardableResult
    public func signOut(
        settings: OidcSettings,
        session: OidcSession?,
        readRefreshToken: (@Sendable () -> String?)? = nil,
        clearLocalSession: (@Sendable () async -> Void)? = nil
    ) async -> OidcRevocationOutcome {
        let refreshToken = readRefreshToken?() ?? Self.defaultReadRefreshToken(for: settings)
        stateStore.markSignedOutByUser(for: settings)
        identityStore.clear(for: settings)
        if let clearLocalSession {
            await clearLocalSession()
        } else {
            await session?.signOut()
        }

        guard let refreshToken, !refreshToken.isEmpty else {
            pendingStore.savePendingToken(nil, for: settings)
            return .noToken
        }

        return await sendRevocation(token: refreshToken, settings: settings, persistOnTransportFailure: true)
    }

    /// Retries any offline-queued refresh token revocation saved at a previous sign-out.
    @discardableResult
    public func retryPendingRevocation(for settings: OidcSettings) async -> OidcRevocationOutcome {
        guard let pendingToken = pendingStore.loadPendingToken(for: settings),
              !pendingToken.isEmpty
        else {
            return .noToken
        }
        return await sendRevocation(token: pendingToken, settings: settings, persistOnTransportFailure: true)
    }

    private func sendRevocation(
        token: String,
        settings: OidcSettings,
        persistOnTransportFailure: Bool
    ) async -> OidcRevocationOutcome {
        let endpoint = AuthorizationChallengeEndpoints(issuer: settings.issuer).revoke
        var req = URLRequest(url: endpoint)
        req.httpMethod = "POST"
        req.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        req.setValue(userAgent, forHTTPHeaderField: "User-Agent")
        req.httpBody = AuthorizationChallengeFormEncoder.encode([
            ("token", token),
            ("token_type_hint", "refresh_token"),
            ("client_id", settings.clientId),
        ])
        req.timeoutInterval = 10

        do {
            let (_, response) = try await http(req)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            pendingStore.savePendingToken(nil, for: settings)
            if (200...299).contains(status) {
                return .revoked
            }
            if status == 404 {
                return .endpointNotFound
            }
            return .serverRejected(status: status)
        } catch {
            if persistOnTransportFailure {
                pendingStore.savePendingToken(token, for: settings)
            }
            return .queuedOffline
        }
    }

    private static func defaultReadRefreshToken(for settings: OidcSettings) -> String? {
        let store = KeychainRefreshTokenStore(service: "authgate." + settings.clientId)
        return store.loadSnapshot()?.refreshToken ?? store.load()
    }
}
