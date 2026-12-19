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

    func post(docId: String, body: Data) -> DocSyncHttpResult {
        guard let req = (try? JSONSerialization.jsonObject(with: body)) as? [String: Any] else {
            return DocSyncHttpResult(statusCode: 400, body: "{}")
        }
        let sinceSeq = (req["since_seq"] as? Int) ?? 0
        let incoming = (req["ops"] as? [[String: Any]]) ?? []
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
}

@MainActor
@Suite("DocSyncEngine E2EE end-to-end")
struct DocSyncEngineTests {
    @Test("Bootstrap probes empty cloud, creates SMK, encrypts fleet, and blocks split-brain device")
    func bootstrapSyncAndSplitBrainProtection() async throws {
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
        let transport = DocSyncTransport { _, docId, body, _, _ in
            await server.post(docId: docId, body: body)
        }
        let defaultsA = try #require(UserDefaults(suiteName: "sync-a-\(UUID().uuidString)"))
        let defaultsB = try #require(UserDefaults(suiteName: "sync-b-\(UUID().uuidString)"))
        let defaultsC = try #require(UserDefaults(suiteName: "sync-c-\(UUID().uuidString)"))
        let storeA = AeroDataPackStore(storeDirectory: rootA.appendingPathComponent("packs"), subscriptionDefaults: defaultsA)
        let storeB = AeroDataPackStore(storeDirectory: rootB.appendingPathComponent("packs"), subscriptionDefaults: defaultsB)
        let storeC = AeroDataPackStore(storeDirectory: rootC.appendingPathComponent("packs"), subscriptionDefaults: defaultsC)

        let brfA = BriefingSettingsStore(defaults: defaultsA, settingsKey: "brf", useKeychain: false, environment: .staging)
        let brfB = BriefingSettingsStore(defaults: defaultsB, settingsKey: "brf", useKeychain: false, environment: .staging)
        let brfC = BriefingSettingsStore(defaults: defaultsC, settingsKey: "brf", useKeychain: false, environment: .staging)
        let relay = BriefingRelaySettings(baseURLString: "https://api-test.sokoly.systems")
        brfA.saveSettings(relay)
        brfB.saveSettings(relay)
        brfC.saveSettings(relay)

        let devA = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: storeA,
            briefingSettingsStore: brfA,
            fplStoreBaseDir: rootA.appendingPathComponent("fpl").path
        )
        let devB = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: storeB,
            briefingSettingsStore: brfB,
            fplStoreBaseDir: rootB.appendingPathComponent("fpl").path
        )
        let devC = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: storeC,
            briefingSettingsStore: brfC,
            fplStoreBaseDir: rootC.appendingPathComponent("fpl").path
        )

        let auth = StubOidcAuthorizer()
        let keysA = InMemoryDocSyncKeyProvider()
        let uid = devA.activeUserId

        // 1. Device A probes empty cloud -> creates SMK automatically.
        let baseNow = Int64(Date().timeIntervalSince1970)
        _ = await devA.runDocSyncCycle(online: true, transport: transport, keyProvider: keysA, authorizerOverride: auth, nowUtcS: baseNow)
        let smk = try #require(keysA.loadKey(for: uid))
        #expect(smk.count == 32)
        #expect(!devA.docSyncNeedsKeyImport)

        // 2. Device A adds a vehicle and syncs encrypted payload after debounce.
        var vehicle = devA.selectedUserVehicle
        vehicle.id = "veh-e2ee-1"
        vehicle.identity.registration = "N738EC"
        vehicle.displayName = "Skyhawk E2EE"
        try devA.upsertUserVehicle(vehicle)
        let pushNow = max(baseNow, Int64(Date().timeIntervalSince1970))
        _ = await devA.runDocSyncCycle(online: true, transport: transport, keyProvider: keysA, authorizerOverride: auth, nowUtcS: pushNow + 10)

        // 3. Device B with same SMK pulls and populates `userVehicles`.
        let keysB = InMemoryDocSyncKeyProvider(initialKeys: [uid: smk])
        let changedB = await devB.runDocSyncCycle(online: true, transport: transport, keyProvider: keysB, authorizerOverride: auth, nowUtcS: pushNow + 20)
        #expect(changedB)
        #expect(devB.userVehicles.contains(where: { $0.identity.registration == "N738EC" }))

        // 4. Device C without SMK probes non-empty cloud -> MUST refuse to generate a split-brain key.
        let keysC = InMemoryDocSyncKeyProvider()
        _ = await devC.runDocSyncCycle(online: true, transport: transport, keyProvider: keysC, authorizerOverride: auth, nowUtcS: pushNow + 30)
        #expect(devC.docSyncNeedsKeyImport)
        #expect(devC.docSyncRemoteKeyId?.count == 16)
        #expect(keysC.loadKey(for: uid) == nil)
    }
}
