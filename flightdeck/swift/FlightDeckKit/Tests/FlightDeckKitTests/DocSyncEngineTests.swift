import Foundation
import Testing
@testable import FlightDeckKit

private final class StubOidcAuthorizer: RelayAuthorizationProvider, @unchecked Sendable {
    func authorize(_ request: inout URLRequest) async throws {
        request.setValue("Bearer stub-oidc-token", forHTTPHeaderField: "Authorization")
    }
}

private actor InMemoryDocSyncServer {
    private var ops: [String: [[String: Any]]] = [:]
    private var seqs: [String: Int] = [:]
    private var keyWraps: [String: DocSyncKeyWrapRecord] = [:]
    private(set) var probeCount = 0

    func post(docId: String, body: Data) -> DocSyncHttpResult {
        guard let req = (try? JSONSerialization.jsonObject(with: body)) as? [String: Any] else {
            return DocSyncHttpResult(statusCode: 400, body: "{}")
        }
        let sinceSeq = (req["since_seq"] as? Int) ?? 0
        let incoming = (req["ops"] as? [[String: Any]]) ?? []
        if sinceSeq == 0 && incoming.isEmpty {
            probeCount += 1
        }
        var list = ops[docId] ?? []
        var head = seqs[docId] ?? 0
        for item in incoming {
            guard let opId = item["op_id"] as? String,
                  let payload = item["payload_b64"] as? String else { continue }
            if !list.contains(where: { ($0["op_id"] as? String) == opId }) {
                head += 1
                list.append(["server_seq": head, "op_id": opId, "payload_b64": payload])
            }
        }
        ops[docId] = list
        seqs[docId] = head
        let delta = list.filter { (($0["server_seq"] as? Int) ?? 0) > sinceSeq }
        let etag = "W/\"sync-\(docId)-\(head)\""
        let resp: [String: Any] = [
            "doc_id": docId,
            "server_seq": head,
            "ops": delta,
            "etag": etag,
        ]
        let outData = (try? JSONSerialization.data(withJSONObject: resp)) ?? Data()
        return DocSyncHttpResult(
            statusCode: 200,
            body: String(data: outData, encoding: .utf8) ?? "{}",
            etag: etag
        )
    }

    func listWraps() -> DocSyncHttpResult {
        let wraps = Array(keyWraps.values)
        let payload = ["wraps": wraps]
        let data = (try? JSONEncoder().encode(payload)) ?? Data()
        return DocSyncHttpResult(statusCode: 200, body: String(data: data, encoding: .utf8) ?? "{\"wraps\":[]}")
    }

    func putWrap(credentialId: String, body: Data) -> DocSyncHttpResult {
        guard let upload = try? JSONDecoder().decode(DocSyncKeyWrapUpload.self, from: body) else {
            return DocSyncHttpResult(statusCode: 400, body: "{}")
        }
        keyWraps[credentialId] = DocSyncKeyWrapRecord(
            credentialId: credentialId,
            keyId: upload.keyId,
            prfSaltB64: upload.prfSaltB64,
            wrappedSmkB64: upload.wrappedSmkB64,
            kdfVersion: upload.kdfVersion,
            updatedUtc: "2026-12-19T00:00:00Z"
        )
        return DocSyncHttpResult(statusCode: 200, body: "{\"status\":\"ok\"}")
    }
}

@MainActor
@Suite("DocSyncEngine E2EE end-to-end")
struct DocSyncEngineTests {
    private static func makeController(root: URL, suitePrefix: String) throws -> FlightDeckController {
        let defaults = try #require(UserDefaults(suiteName: "\(suitePrefix)-\(UUID().uuidString)"))
        let store = AeroDataPackStore(storeDirectory: root.appendingPathComponent("packs"), subscriptionDefaults: defaults)
        let brf = BriefingSettingsStore(defaults: defaults, settingsKey: "brf", useKeychain: false, environment: .staging)
        brf.saveSettings(BriefingRelaySettings(baseURLString: "https://api-test.sokoly.systems"))
        return FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: store,
            fleetStore: AircraftFleetStore(defaults: defaults, storageKey: "fleet"),
            briefingSettingsStore: brf,
            fplStoreBaseDir: root.appendingPathComponent("fpl").path
        )
    }

    private static func makeTransports(server: InMemoryDocSyncServer) -> (DocSyncTransport, DocSyncKeyWrapTransport) {
        let syncTransport = DocSyncTransport { _, docId, body, _, _ in
            await server.post(docId: docId, body: body)
        }
        let wrapTransport = DocSyncKeyWrapTransport(
            listHandler: { _, _ in await server.listWraps() },
            putHandler: { _, credId, body, _ in await server.putWrap(credentialId: credId, body: body) }
        )
        return (syncTransport, wrapTransport)
    }

    @Test("Zero-manual-key Passkey PRF wrap syncs profile/fleet/plans and blocks split-brain loop")
    func prfKeyWrapCrossDeviceAndNoProbeLoop() async throws {
        let fm = FileManager.default
        let rootA = fm.temporaryDirectory.appendingPathComponent("fd-sync-a-\(UUID().uuidString)", isDirectory: true)
        let rootB = fm.temporaryDirectory.appendingPathComponent("fd-sync-b-\(UUID().uuidString)", isDirectory: true)
        let rootC = fm.temporaryDirectory.appendingPathComponent("fd-sync-c-\(UUID().uuidString)", isDirectory: true)
        defer {
            try? fm.removeItem(at: rootA)
            try? fm.removeItem(at: rootB)
            try? fm.removeItem(at: rootC)
        }

        let server = InMemoryDocSyncServer()
        let (transport, wrapTransport) = Self.makeTransports(server: server)
        let devA = try Self.makeController(root: rootA, suitePrefix: "sync-a")
        let devB = try Self.makeController(root: rootB, suitePrefix: "sync-b")
        let devC = try Self.makeController(root: rootC, suitePrefix: "sync-c")
        let auth = StubOidcAuthorizer()
        let keysA = InMemoryDocSyncKeyProvider()
        let uid = devA.activeUserId
        let prfSalt = DocSyncCrypto.globalPrfSalt()
        let prfSecret = Data(repeating: 0x5A, count: 32)
        let credId = "passkey_cred_alpha_01"

        // 1. Device A logs in with Passkey PRF, probes empty cloud, creates SMK, and uploads keywrap.
        let baseNow = Int64(Date().timeIntervalSince1970)
        _ = await devA.runDocSyncCycle(
            online: true,
            transport: transport,
            keyWrapTransport: wrapTransport,
            keyProvider: keysA,
            authorizerOverride: auth,
            prfMaterialOverride: PasskeyPrfAssertionMaterial(credentialId: credId, prfSecret: prfSecret, prfSalt: prfSalt),
            nowUtcS: baseNow
        )
        let smkA = try #require(keysA.loadKey(for: uid))
        #expect(smkA.count == 32)
        #expect(!devA.docSyncNeedsKeyImport)
        if case .synced = devA.docSyncUiState {} else {
            Issue.record("Expected synced state on Device A, got \(devA.docSyncUiState)")
        }

        // 2. Device A starts empty (no default fleet), adds profile/aircraft/plan draft, and syncs.
        #expect(devA.userVehicles.isEmpty)
        var pilot = devA.pilotProfile
        pilot.contact.fullName = "Ada Lovelace"
        pilot.contact.homeBase = "KCDW"
        try devA.savePilotProfile(pilot)
        var vehicle = devA.selectedUserVehicle
        vehicle.id = "veh-e2ee-1"
        vehicle.identity.registration = "N738EC"
        vehicle.identity.aircraftType = .icao("C172")
        vehicle.displayName = "Skyhawk E2EE"
        try devA.upsertUserVehicle(vehicle)
        let plan = try FplBridge.draftFromProfile(
            planId: "pln-e2ee-1",
            userId: uid,
            vehicle: vehicle,
            pilot: pilot,
            nowUnix: baseNow
        )
        try devA.saveFlightPlanRecord(plan)
        let pushNow = max(baseNow, Int64(Date().timeIntervalSince1970))
        _ = await devA.runDocSyncCycle(
            online: true,
            transport: transport,
            keyWrapTransport: wrapTransport,
            keyProvider: keysA,
            authorizerOverride: auth,
            nowUtcS: pushNow + 10
        )

        // 3. Device B starts with EMPTY iCloud Keychain and same Passkey PRF -> auto-unwraps SMK & syncs.
        let keysB = InMemoryDocSyncKeyProvider()
        let changedB = await devB.runDocSyncCycle(
            online: true,
            transport: transport,
            keyWrapTransport: wrapTransport,
            keyProvider: keysB,
            authorizerOverride: auth,
            prfMaterialOverride: PasskeyPrfAssertionMaterial(credentialId: credId, prfSecret: prfSecret, prfSalt: prfSalt),
            nowUtcS: pushNow + 20
        )
        #expect(changedB)
        #expect(keysB.loadKey(for: uid) == smkA)
        #expect(devB.pilotProfile.contact.fullName == "Ada Lovelace")
        #expect(devB.userVehicles.count == 1)
        #expect(devB.userVehicles.contains(where: { $0.identity.registration == "N738EC" }))
        #expect(devB.flightPlanRecords.contains(where: { $0.id == "pln-e2ee-1" }))

        // 4. Device C lacks both iCloud Keychain and PRF -> enters needsPasskeyUnlock and NEVER loops probes.
        let keysC = InMemoryDocSyncKeyProvider()
        _ = await devC.runDocSyncCycle(
            online: true,
            transport: transport,
            keyWrapTransport: wrapTransport,
            keyProvider: keysC,
            authorizerOverride: auth,
            nowUtcS: pushNow + 30
        )
        #expect(devC.docSyncNeedsKeyImport)
        #expect(devC.docSyncUiState == .needsPasskeyUnlock)
        #expect(devC.docSyncRemoteKeyId?.count == 16)
        #expect(keysC.loadKey(for: uid) == nil)
        let probesAfterFirst = await server.probeCount
        _ = await devC.runDocSyncCycle(
            online: true,
            transport: transport,
            keyWrapTransport: wrapTransport,
            keyProvider: keysC,
            authorizerOverride: auth,
            nowUtcS: pushNow + 45
        )
        #expect(await server.probeCount == probesAfterFirst)

        // 5. Sign-out cleanup clears volatile SMK state and resets UI status.
        devB.handleOidcSessionChanged()
        #expect(!devB.docSyncNeedsKeyImport)
        #expect(devB.docSyncRemoteKeyId == nil)
        #expect(devB.docSyncUiState == .signedOut)
    }

    @Test("Single-flight guard prevents concurrent runDocSyncCycle races")
    func concurrentSyncCyclesAreSerialized() async throws {
        let fm = FileManager.default
        let root = fm.temporaryDirectory.appendingPathComponent("fd-sync-race-\(UUID().uuidString)", isDirectory: true)
        defer { try? fm.removeItem(at: root) }

        let server = InMemoryDocSyncServer()
        let (transport, wrapTransport) = Self.makeTransports(server: server)
        let dev = try Self.makeController(root: root, suitePrefix: "sync-race")
        let auth = StubOidcAuthorizer()
        let keys = InMemoryDocSyncKeyProvider()
        let nowS = Int64(Date().timeIntervalSince1970)

        async let first = dev.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keys, authorizerOverride: auth, nowUtcS: nowS)
        async let second = dev.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keys, authorizerOverride: auth, nowUtcS: nowS)
        _ = await (first, second)

        let smk = try #require(keys.loadKey(for: dev.activeUserId))
        #expect(smk.count == 32)
        #expect(!dev.isDocSyncCycleInFlight)
    }

    @Test("Remote delete-all converges to empty and never resurrects from legacy UserDefaults fleet")
    func remoteDeleteAllVehiclesDoesNotResurrectFromLegacyFleetStore() async throws {
        let fm = FileManager.default
        let rootA = fm.temporaryDirectory.appendingPathComponent("fd-del-a-\(UUID().uuidString)", isDirectory: true)
        let rootB = fm.temporaryDirectory.appendingPathComponent("fd-del-b-\(UUID().uuidString)", isDirectory: true)
        let suiteB = "sync-del-b-\(UUID().uuidString)"
        let defaultsB = try #require(UserDefaults(suiteName: suiteB))
        defer {
            defaultsB.removePersistentDomain(forName: suiteB)
            try? fm.removeItem(at: rootA)
            try? fm.removeItem(at: rootB)
        }

        let server = InMemoryDocSyncServer()
        let (transport, wrapTransport) = Self.makeTransports(server: server)
        let devA = try Self.makeController(root: rootA, suitePrefix: "sync-del-a")
        let packStoreB = AeroDataPackStore(storeDirectory: rootB.appendingPathComponent("packs"), subscriptionDefaults: defaultsB)
        let brfB = BriefingSettingsStore(defaults: defaultsB, settingsKey: "brf", useKeychain: false, environment: .staging)
        brfB.saveSettings(BriefingRelaySettings(baseURLString: "https://api-test.sokoly.systems"))
        let fleetStoreB = AircraftFleetStore(defaults: defaultsB, storageKey: "fleet")
        let devB = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: packStoreB,
            fleetStore: fleetStoreB,
            briefingSettingsStore: brfB,
            fplStoreBaseDir: rootB.appendingPathComponent("fpl").path
        )
        let auth = StubOidcAuthorizer()
        let keysA = InMemoryDocSyncKeyProvider()
        let keysB = InMemoryDocSyncKeyProvider()
        let prf = PasskeyPrfAssertionMaterial(
            credentialId: "passkey_cred_del_01",
            prfSecret: Data(repeating: 0x33, count: 32),
            prfSalt: DocSyncCrypto.globalPrfSalt()
        )
        let nowS = Int64(Date().timeIntervalSince1970)

        _ = await devA.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysA, authorizerOverride: auth, prfMaterialOverride: prf, nowUtcS: nowS)
        var vehicle = devA.selectedUserVehicle
        vehicle.id = "veh-del-1"
        vehicle.identity.registration = "N918SK"
        vehicle.identity.aircraftType = .icao("C172")
        vehicle.displayName = "Skyhawk DeleteTest"
        try devA.upsertUserVehicle(vehicle)
        #expect(devA.userVehicles.count == 1)
        let pushNow = max(nowS, Int64(Date().timeIntervalSince1970))
        _ = await devA.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysA, authorizerOverride: auth, nowUtcS: pushNow + 10)

        let pullB1 = await devB.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysB, authorizerOverride: auth, prfMaterialOverride: prf, nowUtcS: pushNow + 20)
        #expect(pullB1)
        #expect(devB.userVehicles.count == 1)
        #expect(fleetStoreB.load().count == 1)

        try devA.deleteUserVehicle(id: vehicle.id)
        #expect(devA.userVehicles.isEmpty)
        let delNow = max(pushNow + 20, Int64(Date().timeIntervalSince1970))
        _ = await devA.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysA, authorizerOverride: auth, nowUtcS: delNow + 10)

        devB.notifyDocSyncForeground()
        _ = await devB.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysB, authorizerOverride: auth, nowUtcS: delNow + 20)
        #expect(devB.userVehicles.isEmpty)
        #expect(fleetStoreB.load().isEmpty)

        // Confirm another round-trip on both devices stays empty.
        devB.notifyDocSyncForeground()
        _ = await devB.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysB, authorizerOverride: auth, nowUtcS: delNow + 30)
        devA.notifyDocSyncForeground()
        _ = await devA.runDocSyncCycle(online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: keysA, authorizerOverride: auth, nowUtcS: delNow + 40)
        #expect(devA.userVehicles.isEmpty)
        #expect(devB.userVehicles.isEmpty)

        // Even with stale legacy data written back to UserDefaults, reopening devB must NOT resurrect it.
        fleetStoreB.save([UserAircraftProfile(tailNumber: "N172SP", icaoType: "C172", displayName: "Stale Legacy", isDefault: true)])
        let reopenedB = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: packStoreB,
            fleetStore: fleetStoreB,
            briefingSettingsStore: brfB,
            fplStoreBaseDir: rootB.appendingPathComponent("fpl").path
        )
        #expect(reopenedB.userVehicles.isEmpty)
        #expect(fleetStoreB.load().isEmpty)
    }

    @Test("A passkey added later opens the synced data on a device that has only that passkey")
    func addedPasskeyOpensSyncedData() async throws {
        let rootA = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let rootB = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer {
            try? FileManager.default.removeItem(at: rootA)
            try? FileManager.default.removeItem(at: rootB)
        }
        let server = InMemoryDocSyncServer()
        let (transport, wrapTransport) = Self.makeTransports(server: server)
        let ipad = try Self.makeController(root: rootA, suitePrefix: "sync-add-a")
        let phone = try Self.makeController(root: rootB, suitePrefix: "sync-add-b")
        let auth = StubOidcAuthorizer()
        let ipadKeys = InMemoryDocSyncKeyProvider()
        let phoneKeys = InMemoryDocSyncKeyProvider()
        let added = PasskeyPrfAssertionMaterial(
            credentialId: "added_passkey", prfSecret: Data(repeating: 0x44, count: 32),
            prfSalt: DocSyncCrypto.globalPrfSalt()
        )

        // A device without the key has nothing to share.
        #expect(await !ipad.shareDocSyncKey(
            with: added, keyWrapTransport: wrapTransport, keyProvider: ipadKeys, authorizerOverride: auth
        ))
        _ = await ipad.runDocSyncCycle(
            online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: ipadKeys,
            authorizerOverride: auth
        )
        #expect(await ipad.shareDocSyncKey(
            with: added, keyWrapTransport: wrapTransport, keyProvider: ipadKeys, authorizerOverride: auth
        ))

        _ = await phone.runDocSyncCycle(
            online: true, transport: transport, keyWrapTransport: wrapTransport, keyProvider: phoneKeys,
            authorizerOverride: auth, prfMaterialOverride: added
        )
        #expect(phoneKeys.loadKey(for: phone.activeUserId) == ipadKeys.loadKey(for: ipad.activeUserId))
        #expect(phoneKeys.loadKey(for: phone.activeUserId) != nil)
    }
}
