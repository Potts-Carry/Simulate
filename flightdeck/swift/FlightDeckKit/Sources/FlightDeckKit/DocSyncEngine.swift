import Foundation
import flightdeck_ffiFFI

/// Thread-safe RAII token removing a `NotificationCenter` observer on deallocation.
final class DocSyncObserverToken: @unchecked Sendable {
    private let token: NSObjectProtocol

    init(_ token: NSObjectProtocol) {
        self.token = token
    }

    deinit {
        NotificationCenter.default.removeObserver(token)
    }
}

/// Sync action emitted by Rust `DocSyncPlanner` (`flightdeck_session_doc_sync_plan_json`).
public struct DocSyncPlannedAction: Decodable, Equatable, Sendable {
    public let docId: String
    public let mode: String
    public let ifNoneMatch: String?
    public let includeCompactSnapshot: Bool

    enum CodingKeys: String, CodingKey {
        case docId = "doc_id"
        case mode
        case ifNoneMatch = "if_none_match"
        case includeCompactSnapshot = "include_compact_snapshot"
    }
}

/// Result returned by Rust `flightdeck_session_doc_sync_apply_response_json`.
public struct DocSyncApplyOutcome: Decodable, Equatable, Sendable {
    public let changed: Bool
    public let docId: String
    public let status: String
    public let actionRequired: String?
    public let remoteKeyId: String?

    enum CodingKeys: String, CodingKey {
        case changed
        case docId = "doc_id"
        case status
        case actionRequired = "action_required"
        case remoteKeyId = "remote_key_id"
    }
}

/// Raw HTTP exchange returned by `DocSyncTransport` (status `0` indicates network failure).
public struct DocSyncHttpResult: Sendable {
    public let statusCode: Int
    public let body: String
    public let etag: String?
    public let retryAfterSeconds: Int64?

    public init(statusCode: Int, body: String, etag: String? = nil, retryAfterSeconds: Int64? = nil) {
        self.statusCode = statusCode
        self.body = body
        self.etag = etag
        self.retryAfterSeconds = retryAfterSeconds
    }
}

/// Thin stateless HTTP pipe for `POST {baseURL}/v1/sync/docs/{doc_id}`.
/// Zero CRDT, encryption, debounce, or backoff logic lives here — everything lives in Rust.
public actor DocSyncTransport {
    public typealias SendHandler = @Sendable (
        _ baseURL: URL,
        _ docId: String,
        _ body: Data,
        _ ifNoneMatch: String?,
        _ authorizationHeader: String
    ) async -> DocSyncHttpResult

    private let handler: SendHandler

    public init(handler: @escaping SendHandler) {
        self.handler = handler
    }

    public init() {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 30
        config.httpShouldSetCookies = false
        config.urlCredentialStorage = nil
        let session = URLSession(configuration: config)
        self.handler = { baseURL, docId, body, ifNoneMatch, authHeader in
            guard let encodedDoc = docId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
                  let url = URL(string: "/v1/sync/docs/\(encodedDoc)", relativeTo: baseURL)?.absoluteURL else {
                return DocSyncHttpResult(statusCode: 0, body: "")
            }
            var request = URLRequest(url: url)
            request.httpMethod = "POST"
            request.httpBody = body
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.setValue(authHeader, forHTTPHeaderField: "Authorization")
            if let ifNoneMatch, !ifNoneMatch.isEmpty {
                request.setValue(ifNoneMatch, forHTTPHeaderField: "If-None-Match")
            }
            do {
                let (data, response) = try await session.data(for: request)
                guard let http = response as? HTTPURLResponse else {
                    return DocSyncHttpResult(statusCode: 0, body: "")
                }
                let retryAfter = http.value(forHTTPHeaderField: "Retry-After").flatMap { Int64($0.trimmingCharacters(in: .whitespaces)) }
                let etag = http.value(forHTTPHeaderField: "ETag")
                return DocSyncHttpResult(
                    statusCode: http.statusCode,
                    body: String(data: data, encoding: .utf8) ?? "",
                    etag: etag,
                    retryAfterSeconds: retryAfter
                )
            } catch {
                return DocSyncHttpResult(statusCode: 0, body: "")
            }
        }
    }

    public func post(
        baseURL: URL,
        docId: String,
        body: Data,
        ifNoneMatch: String?,
        authorizationHeader: String
    ) async -> DocSyncHttpResult {
        await handler(baseURL, docId, body, ifNoneMatch, authorizationHeader)
    }
}

extension FlightDeckController {
    /// Installs the per-`sub` SMK from `keyProvider` into volatile Rust memory without resetting
    /// an active `NeedsKeyImport` state on unchanged accounts (prevents infinite probe storms).
    @discardableResult
    public func syncDocSyncKeyToRust(
        keyProvider: any DocSyncKeyProvider = ICloudKeychainDocSyncKeyProvider()
    ) -> Bool {
        let uid = activeUserId
        let accountChanged = (docSyncLoadedUserId != uid)
        if let existing = keyProvider.loadKey(for: uid), existing.count == ICloudKeychainDocSyncKeyProvider.keyLength {
            if !accountChanged, docSyncLoadedKeyData == existing {
                return true
            }
            let installed = sessionHandle.withSession { session in
                existing.withUnsafeBytes { raw in
                    flightdeck_session_doc_sync_set_key(
                        session,
                        raw.bindMemory(to: UInt8.self).baseAddress,
                        existing.count
                    )
                }
            } ?? false
            if installed {
                docSyncLoadedUserId = uid
                docSyncLoadedKeyData = existing
                docSyncNeedsKeyImport = false
                docSyncRemoteKeyId = nil
                configureCockpitFeedSession()
            }
            return installed
        }
        // Only clear Rust session when the user changed or we previously had a loaded key.
        // Never wipe `NeedsKeyImport` repeatedly on the same account without a new SMK.
        if accountChanged || docSyncLoadedKeyData != nil {
            _ = sessionHandle.withSession { session in
                flightdeck_session_doc_sync_clear_key(session)
            }
            docSyncLoadedUserId = uid
            docSyncLoadedKeyData = nil
            if accountChanged {
                docSyncNeedsKeyImport = false
                docSyncRemoteKeyId = nil
            }
        }
        return false
    }

    /// Clears volatile SMK, cancels pending sync tasks, and reloads user-partitioned FPL state
    /// on OIDC sign-out or account switch to prevent any cross-account leakage.
    public func handleOidcSessionChanged() {
        let signedIn = briefingSettingsStore.makeDocSyncAuthorizer(for: briefingSettings) != nil
        docSyncDebounceTask?.cancel()
        docSyncDebounceTask = nil
        docSyncNeedsTrailingRun = false
        docSyncLoadedUserId = nil
        docSyncLoadedKeyData = nil
        docSyncNeedsKeyImport = false
        docSyncRemoteKeyId = nil
        // Preserve freshly captured Passkey PRF material on sign-in so the upcoming sync cycle
        // can unwrap/upload the SMK; wipe it immediately on sign-out.
        if !signedIn {
            PasskeyPrfHandoffStore.shared.clear()
        }
        _ = sessionHandle.withSession { session in
            flightdeck_session_doc_sync_clear_key(session)
        }
        docSyncUiState = signedIn ? .syncing : .signedOut
        configureCockpitFeedSession()
        reloadUserFilingStore(allowLegacyFleetMigration: false)
    }

    /// Marks a CRDT document dirty in Rust and schedules a debounced background sync pass.
    public func markDocSyncDirty(_ docId: String) {
        let nowS = Int64(Date().timeIntervalSince1970)
        _ = sessionHandle.withSession { session in
            docId.withCString { cDoc in
                flightdeck_session_doc_sync_mark_dirty(session, cDoc, nowS)
            }
        }
        guard !ProcessInfo.processInfo.arguments.contains("--offline"),
              !ProcessInfo.processInfo.arguments.contains("--skip-background-sync"),
              briefingSettingsStore.makeDocSyncAuthorizer(for: briefingSettings) != nil else {
            return
        }
        docSyncDebounceTask?.cancel()
        docSyncDebounceTask = Task { @MainActor [weak self] in
            do {
                try await Task.sleep(for: .milliseconds(2500))
            } catch { return }
            guard let self, !Task.isCancelled else { return }
            _ = await self.runDocSyncCycle(online: true)
        }
    }

    /// Clears pull cooldowns when returning to foreground or regaining connectivity.
    public func notifyDocSyncForeground() {
        _ = sessionHandle.withSession { session in
            flightdeck_session_doc_sync_notify_foreground(session)
        }
    }

    /// Periodic background loop driving Rust `DocSyncPlanner` while the scene is active.
    public func monitorDocSync(online: Bool) async {
        guard online else {
            if briefingSettingsStore.makeDocSyncAuthorizer(for: briefingSettings) != nil {
                docSyncUiState = .offline
            } else {
                docSyncUiState = .signedOut
            }
            return
        }
        while !Task.isCancelled {
            _ = await runDocSyncCycle(online: true)
            do {
                try await Task.sleep(for: .seconds(15))
            } catch { return }
        }
    }

    /// Runs one single-flight Rust-planned E2EE sync cycle (including automatic Passkey PRF
    /// key-wrap unwrap/upload when fresh PRF material is available).
    @discardableResult
    public func runDocSyncCycle(
        online: Bool,
        transport: DocSyncTransport = DocSyncTransport(),
        keyWrapTransport: DocSyncKeyWrapTransport = DocSyncKeyWrapTransport(),
        keyProvider: any DocSyncKeyProvider = ICloudKeychainDocSyncKeyProvider(),
        authorizerOverride: (any RelayAuthorizationProvider)? = nil,
        prfMaterialOverride: PasskeyPrfAssertionMaterial? = nil,
        nowUtcS: Int64 = Int64(Date().timeIntervalSince1970)
    ) async -> Bool {
        if isDocSyncCycleInFlight {
            docSyncNeedsTrailingRun = true
            return false
        }
        isDocSyncCycleInFlight = true
        defer { isDocSyncCycleInFlight = false }

        var anyChanged = false
        var runAgain = true
        var passIndex = 0
        var pendingPrf = prfMaterialOverride ?? PasskeyPrfHandoffStore.shared.take()
        defer { pendingPrf?.zeroize() }

        while runAgain, passIndex < 2, !Task.isCancelled {
            runAgain = false
            docSyncNeedsTrailingRun = false
            passIndex += 1

            let passChanged = await runSingleDocSyncPass(
                online: online,
                transport: transport,
                keyWrapTransport: keyWrapTransport,
                keyProvider: keyProvider,
                authorizerOverride: authorizerOverride,
                prfMaterial: pendingPrf,
                nowUtcS: nowUtcS
            )
            pendingPrf?.zeroize()
            pendingPrf = nil
            anyChanged = anyChanged || passChanged
            if docSyncNeedsTrailingRun {
                runAgain = true
            }
        }
        return anyChanged
    }

    private func runSingleDocSyncPass(
        online: Bool,
        transport: DocSyncTransport,
        keyWrapTransport: DocSyncKeyWrapTransport,
        keyProvider: any DocSyncKeyProvider,
        authorizerOverride: (any RelayAuthorizationProvider)?,
        prfMaterial: PasskeyPrfAssertionMaterial?,
        nowUtcS: Int64
    ) async -> Bool {
        guard let baseURL = briefingSettings.normalizedBaseURL,
              let authorizer = authorizerOverride ?? briefingSettingsStore.makeDocSyncAuthorizer(for: briefingSettings) else {
            docSyncUiState = .signedOut
            return false
        }
        guard online else {
            docSyncUiState = .offline
            return false
        }
        if case .synced = docSyncUiState {
            // Keep prior timestamp visible during silent background refreshes.
        } else {
            docSyncUiState = .syncing
        }
        let uid = activeUserId
        var uploadedWrapForCred = false

        if let prf = prfMaterial {
            uploadedWrapForCred = await bootstrapKeyWrapWithPrf(
                prf: prf,
                userId: uid,
                baseURL: baseURL,
                keyWrapTransport: keyWrapTransport,
                keyProvider: keyProvider,
                authorizer: authorizer
            )
        } else {
            _ = syncDocSyncKeyToRust(keyProvider: keyProvider)
        }

        let pass1 = await executePlannedDocSync(
            userId: uid,
            baseURL: baseURL,
            nowUtcS: nowUtcS,
            transport: transport,
            keyProvider: keyProvider,
            authorizer: authorizer
        )
        var anyChanged = pass1.changed
        var hadNetworkFailure = pass1.hadNetworkFailure
        if pass1.createdNewKey {
            if let prf = prfMaterial, !uploadedWrapForCred, let newSmk = keyProvider.loadKey(for: uid),
               let upload = DocSyncCrypto.wrapSmk(
                   smk: newSmk,
                   prfSecret: prf.prfSecret,
                   prfSalt: prf.prfSalt,
                   userId: uid,
                   credentialId: prf.credentialId
               ) {
                _ = await keyWrapTransport.putWrap(
                    baseURL: baseURL,
                    credentialId: prf.credentialId,
                    upload: upload,
                    authorizer: authorizer
                )
            }
            let pass2 = await executePlannedDocSync(
                userId: uid,
                baseURL: baseURL,
                nowUtcS: nowUtcS,
                transport: transport,
                keyProvider: keyProvider,
                authorizer: authorizer
            )
            anyChanged = anyChanged || pass2.changed
            hadNetworkFailure = hadNetworkFailure || pass2.hadNetworkFailure
        }
        if anyChanged {
            reloadUserFilingStore(allowLegacyFleetMigration: false)
        }
        if docSyncNeedsKeyImport {
            docSyncUiState = .needsPasskeyUnlock
        } else if hadNetworkFailure {
            docSyncUiState = .offline
        } else {
            docSyncUiState = .synced(Date(timeIntervalSince1970: TimeInterval(nowUtcS)))
        }
        return anyChanged
    }

    /// Lets the passkey of `material` open the synced data on a device that has no key yet, or opens
    /// it here if that passkey already can.
    ///
    /// Returns whether the passkey can open the data now. It cannot when this device has no key.
    public func shareDocSyncKey(
        with material: PasskeyPrfAssertionMaterial,
        keyWrapTransport: DocSyncKeyWrapTransport = DocSyncKeyWrapTransport(),
        keyProvider: any DocSyncKeyProvider = ICloudKeychainDocSyncKeyProvider(),
        authorizerOverride: (any RelayAuthorizationProvider)? = nil
    ) async -> Bool {
        var material = material
        defer { material.zeroize() }
        guard let baseURL = briefingSettings.normalizedBaseURL,
              let authorizer = authorizerOverride ?? briefingSettingsStore.makeDocSyncAuthorizer(for: briefingSettings)
        else { return false }
        return await bootstrapKeyWrapWithPrf(
            prf: material,
            userId: activeUserId,
            baseURL: baseURL,
            keyWrapTransport: keyWrapTransport,
            keyProvider: keyProvider,
            authorizer: authorizer
        )
    }

    private func bootstrapKeyWrapWithPrf(
        prf: PasskeyPrfAssertionMaterial,
        userId: String,
        baseURL: URL,
        keyWrapTransport: DocSyncKeyWrapTransport,
        keyProvider: any DocSyncKeyProvider,
        authorizer: any RelayAuthorizationProvider
    ) async -> Bool {
        if let wraps = await keyWrapTransport.listWraps(baseURL: baseURL, authorizer: authorizer),
           let match = wraps.first(where: { $0.credentialId == prf.credentialId }),
           let smk = DocSyncCrypto.unwrapSmk(
               wrappedSmkB64: match.wrappedSmkB64,
               prfSecret: prf.prfSecret,
               userId: userId,
               credentialId: prf.credentialId,
               expectedKeyId: match.keyId
           ) {
            _ = keyProvider.importKey(smk, for: userId)
            _ = syncDocSyncKeyToRust(keyProvider: keyProvider)
            return true
        }
        if let localSmk = keyProvider.loadKey(for: userId), localSmk.count == ICloudKeychainDocSyncKeyProvider.keyLength {
            _ = syncDocSyncKeyToRust(keyProvider: keyProvider)
            if let upload = DocSyncCrypto.wrapSmk(
                smk: localSmk,
                prfSecret: prf.prfSecret,
                prfSalt: prf.prfSalt,
                userId: userId,
                credentialId: prf.credentialId
            ) {
                return await keyWrapTransport.putWrap(
                    baseURL: baseURL,
                    credentialId: prf.credentialId,
                    upload: upload,
                    authorizer: authorizer
                )
            }
            return false
        }
        _ = syncDocSyncKeyToRust(keyProvider: keyProvider)
        return false
    }

    private func executePlannedDocSync(
        userId: String,
        baseURL: URL,
        nowUtcS: Int64,
        transport: DocSyncTransport,
        keyProvider: any DocSyncKeyProvider,
        authorizer: any RelayAuthorizationProvider
    ) async -> (changed: Bool, createdNewKey: Bool, hadNetworkFailure: Bool) {
        let planData = takeSessionData { session in
            userId.withCString { cUid in
                flightdeck_session_doc_sync_plan_json(session, cUid, nowUtcS, true, true)
            }
        }
        guard let planData,
              let actions = try? JSONDecoder().decode([DocSyncPlannedAction].self, from: planData),
              !actions.isEmpty else {
            return (false, false, false)
        }
        var changed = false
        var createdKey = false
        var hadNetworkFailure = false
        for action in actions {
            guard !Task.isCancelled else { break }
            guard let reqData = takeSessionData({ session in
                userId.withCString { cUid in
                    action.docId.withCString { cDoc in
                        action.mode.withCString { cMode in
                            flightdeck_session_doc_sync_build_push_json(
                                session, cUid, cDoc, cMode, action.includeCompactSnapshot
                            )
                        }
                    }
                }
            }),
            let encodedDoc = action.docId.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
            let reqURL = URL(string: "/v1/sync/docs/\(encodedDoc)", relativeTo: baseURL)?.absoluteURL else {
                continue
            }
            var authRequest = URLRequest(url: reqURL)
            authRequest.httpMethod = "POST"
            do {
                try await authorizer.authorize(&authRequest)
            } catch {
                hadNetworkFailure = true
                continue
            }
            let authHeader = authRequest.value(forHTTPHeaderField: "Authorization") ?? ""
            let http = await transport.post(
                baseURL: baseURL,
                docId: action.docId,
                body: reqData,
                ifNoneMatch: action.ifNoneMatch,
                authorizationHeader: authHeader
            )
            if http.statusCode == 0 {
                hadNetworkFailure = true
            } else if http.statusCode == 401 {
                await authorizer.didReceiveUnauthorized()
            }
            let outcomeData = takeSessionData { session in
                userId.withCString { cUid in
                    action.docId.withCString { cDoc in
                        action.mode.withCString { cMode in
                            http.body.withCString { cBody in
                                (http.etag ?? "").withCString { cTag in
                                    flightdeck_session_doc_sync_apply_response_json(
                                        session, cUid, cDoc, cMode,
                                        UInt16(clamping: max(http.statusCode, 0)),
                                        cBody, http.etag == nil ? nil : cTag,
                                        http.retryAfterSeconds ?? -1, nowUtcS
                                    )
                                }
                            }
                        }
                    }
                }
            }
            guard let outcomeData,
                  let outcome = try? JSONDecoder().decode(DocSyncApplyOutcome.self, from: outcomeData) else {
                continue
            }
            if outcome.changed { changed = true }
            if action.docId == "fleet", (outcome.status == "synced" || outcome.changed) {
                markLegacyFleetMigrated(userId: userId)
            }
            if outcome.actionRequired == "create_smk" {
                if let newKey = keyProvider.createAndStoreNewKey(for: userId), syncDocSyncKeyToRust(keyProvider: keyProvider), !newKey.isEmpty {
                    createdKey = true
                }
            } else if outcome.actionRequired == "import_smk" {
                docSyncNeedsKeyImport = true
                docSyncRemoteKeyId = outcome.remoteKeyId
            }
        }
        return (changed, createdKey, hadNetworkFailure)
    }
}
