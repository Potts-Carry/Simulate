import Foundation
import Security

/// Abstraction storing the 32-byte E2EE Sync Master Key (SMK) strictly isolated per OIDC `sub`.
///
/// The SMK never leaves client-trusted storage and is never sent to `sokoly-cloud`.
/// Future Passkey PRF unwrap and Recovery Key import plug directly into `importKey(_:for:)`.
public protocol DocSyncKeyProvider: Sendable {
    func loadKey(for userId: String) -> Data?
    func createAndStoreNewKey(for userId: String) -> Data?
    @discardableResult
    func importKey(_ key: Data, for userId: String) -> Bool
}

/// iCloud Keychain implementation (`kSecAttrSynchronizable = true`, `account = "smk:<user_sub>"`).
///
/// Uses the shared `FlightDeckSyncKeychainGroup` when entitled (falling back gracefully to the
/// default app group or local keychain in unentitled simulator/test hosts).
public struct ICloudKeychainDocSyncKeyProvider: DocSyncKeyProvider, Sendable {
    public static let service = "systems.sokoly.flightdeck.doc-sync.smk.v1"
    public static let keyLength = 32
    public let accessGroup: String?

    public init(accessGroup: String? = Self.configuredAccessGroup()) {
        self.accessGroup = accessGroup
    }

    public static func configuredAccessGroup(in bundle: Bundle = .main) -> String? {
        guard let raw = bundle.object(forInfoDictionaryKey: "FlightDeckSyncKeychainGroup") as? String else {
            return nil
        }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !trimmed.contains("$(") else { return nil }
        return trimmed
    }

    public static func accountKey(for userId: String) -> String {
        "smk:\(userId.trimmingCharacters(in: .whitespacesAndNewlines))"
    }

    public func loadKey(for userId: String) -> Data? {
        let account = Self.accountKey(for: userId)
        for (sync, group) in searchPlan() {
            if let found = readItem(account: account, synchronizable: sync, accessGroup: group) {
                return found
            }
        }
        return nil
    }

    public func createAndStoreNewKey(for userId: String) -> Data? {
        var raw = Data(count: Self.keyLength)
        let rc = raw.withUnsafeMutableBytes { buf -> Int32 in
            guard let ptr = buf.baseAddress else { return errSecAllocate }
            return SecRandomCopyBytes(kSecRandomDefault, Self.keyLength, ptr)
        }
        guard rc == errSecSuccess else { return nil }

        let account = Self.accountKey(for: userId)
        for (sync, group) in writePlan() {
            let status = addItem(raw, account: account, synchronizable: sync, accessGroup: group)
            if status == errSecSuccess {
                return raw
            }
            if status == errSecDuplicateItem {
                // Another device synced a key concurrently; adopt it instead of splitting keys.
                return readItem(account: account, synchronizable: sync, accessGroup: group)
            }
            if status != errSecMissingEntitlement {
                return nil
            }
        }
        return nil
    }

    @discardableResult
    public func importKey(_ key: Data, for userId: String) -> Bool {
        guard key.count == Self.keyLength else { return false }
        let account = Self.accountKey(for: userId)
        for (sync, group) in writePlan() {
            deleteItem(account: account, synchronizable: sync, accessGroup: group)
            let status = addItem(key, account: account, synchronizable: sync, accessGroup: group)
            if status == errSecSuccess { return true }
            if status != errSecMissingEntitlement { return false }
        }
        return false
    }

    private func searchPlan() -> [(Bool, String?)] {
        if let accessGroup {
            return [(true, accessGroup), (true, nil), (false, accessGroup), (false, nil)]
        }
        return [(true, nil), (false, nil)]
    }

    private func writePlan() -> [(Bool, String?)] {
        if let accessGroup {
            return [(true, accessGroup), (true, nil), (false, nil)]
        }
        return [(true, nil), (false, nil)]
    }

    private func readItem(account: String, synchronizable: Bool, accessGroup: String?) -> Data? {
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: account,
            kSecAttrSynchronizable as String: synchronizable ? kCFBooleanTrue! : kCFBooleanFalse!,
            kSecReturnData as String: kCFBooleanTrue!,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        if let accessGroup { query[kSecAttrAccessGroup as String] = accessGroup }
        var result: AnyObject?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess,
              let data = result as? Data,
              data.count == Self.keyLength else {
            return nil
        }
        return data
    }

    private func addItem(_ key: Data, account: String, synchronizable: Bool, accessGroup: String?) -> OSStatus {
        var item: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: account,
            kSecAttrSynchronizable as String: synchronizable ? kCFBooleanTrue! : kCFBooleanFalse!,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlock,
            kSecValueData as String: key,
        ]
        if let accessGroup { item[kSecAttrAccessGroup as String] = accessGroup }
        return SecItemAdd(item as CFDictionary, nil)
    }

    private func deleteItem(account: String, synchronizable: Bool, accessGroup: String?) {
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: account,
            kSecAttrSynchronizable as String: synchronizable ? kCFBooleanTrue! : kCFBooleanFalse!,
        ]
        if let accessGroup { query[kSecAttrAccessGroup as String] = accessGroup }
        SecItemDelete(query as CFDictionary)
    }
}

/// Deterministic in-memory SMK provider used in automated tests (zero Keychain side effects).
public final class InMemoryDocSyncKeyProvider: DocSyncKeyProvider, @unchecked Sendable {
    private let lock = NSLock()
    private var keys: [String: Data] = [:]

    public init(initialKeys: [String: Data] = [:]) {
        self.keys = initialKeys
    }

    public func loadKey(for userId: String) -> Data? {
        lock.withLock { keys[userId] }
    }

    public func createAndStoreNewKey(for userId: String) -> Data? {
        lock.withLock {
            if let existing = keys[userId] { return existing }
            var raw = Data(count: ICloudKeychainDocSyncKeyProvider.keyLength)
            let rc = raw.withUnsafeMutableBytes { buf -> Int32 in
                guard let ptr = buf.baseAddress else { return errSecAllocate }
                return SecRandomCopyBytes(kSecRandomDefault, ICloudKeychainDocSyncKeyProvider.keyLength, ptr)
            }
            guard rc == errSecSuccess else { return nil }
            keys[userId] = raw
            return raw
        }
    }

    @discardableResult
    public func importKey(_ key: Data, for userId: String) -> Bool {
        guard key.count == ICloudKeychainDocSyncKeyProvider.keyLength else { return false }
        lock.withLock { keys[userId] = key }
        return true
    }
}
