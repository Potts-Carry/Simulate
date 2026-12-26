import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Procedure points without a position")
struct MissingProcedurePointTests {
    /// A pilot whose current procedure data is the usual pack without the position of one leg.
    private struct Holed {
        let controller: FlightDeckController
        let procedure: CifpProcedureSummary
        let transition: String?
        let missing: String
        let directory: URL
    }

    private func holed(_ kind: CifpProcedureKind) throws -> Holed {
        let shared = CifpProcedureDatabase.shared
        let found = shared.procedures(forAirport: "KTEB", kind: kind).lazy.flatMap { procedure in
            procedure.transitions.map { (procedure, $0, shared.legs(for: $0).filter { !$0.isMissedApproach }) }
        }.first { _, transition, legs in
            transition.ident == (kind == .approach ? "" : legs.first?.fixIdent)
                && legs.count > 3 && legs.allSatisfy { $0.hasCoordinates && !$0.fixIdent.isEmpty }
        }
        let (procedure, transition, legs) = try #require(found)

        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("missing-point-test-\(UUID().uuidString)", isDirectory: true)
        let store = dir.appendingPathComponent("AeroDataStore", isDirectory: true)
        let file = store.appendingPathComponent("faa-cifp/2020-01-01/cifp_procedures.bin")
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        var pack = try Data(contentsOf: URL(fileURLWithPath: #require(shared.loadedFilePath)))
        // The legs end the pack, 32 bytes each. The first bit of the byte behind the name, the path
        // type and two others says whether the leg has a position.
        let legCount = pack[32..<36].enumerated().reduce(0) { $0 + Int($1.element) << (8 * $1.offset) }
        let leg = pack.count - 32 * (legCount - transition.firstLegIndex - 1)
        try #require(pack[leg..<leg + 8].prefix { $0 != 0 }.elementsEqual(legs[1].fixIdent.utf8))
        pack[leg + 12] &= 0xFE
        try pack.write(to: file)
        let installed = InstalledAeroPack(
            authority: .faaCifp, airacCode: shared.airacCode, effectiveDate: "2020-01-01", expiresDate: "2099-01-01",
            // Of the packs that are in effect, the one with the latest start is used.
            effectiveFromUtc: Date(timeIntervalSinceNow: -60),
            effectiveUntilUtc: Date(timeIntervalSinceNow: 86_400),
            sha256Hex: String(repeating: "0", count: 64), sizeBytes: Int64(pack.count), minZoom: 0, maxZoom: 0,
            bounds: [], filePath: file.path, isBundledSeed: false
        )
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        try encoder.encode([installed]).write(to: store.appendingPathComponent("store_index.json"))

        let controller = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: AeroDataPackStore(storeDirectory: store),
            fplStoreBaseDir: dir.appendingPathComponent("plans").path
        )
        controller.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        try #require(controller.activeCifpDatabase?.loadedFilePath != shared.loadedFilePath)
        return Holed(
            controller: controller,
            procedure: procedure,
            transition: transition.ident.isEmpty ? nil : transition.ident,
            missing: legs[1].fixIdent,
            directory: dir
        )
    }

    @Test("A pasted route names the point and is not sent without a look at it")
    func pastedArrival() throws {
        let holed = try holed(.star)
        defer { try? FileManager.default.removeItem(at: holed.directory) }
        let entry = try #require(holed.transition)
        let route = "KBOS \(entry) \(holed.procedure.procedureIdent) KTEB"
        let result = holed.controller.importExternalFlightPlan(textOrUrlString: route)
        let note = "STAR \(holed.procedure.procedureIdent) goes through \(holed.missing), which has no position"
        #expect(result.succeeded && !result.isComplete)
        #expect(result.unresolvedTokens.isEmpty)
        #expect(result.unresolvedNote.hasPrefix(note))
        #expect(result.message.contains(note))
        #expect(!holed.controller.flightPlanWaypoints.contains { $0.ident == holed.missing })
        #expect(holed.controller.compiledRoute(for: .active)?.missingPointsNote?.hasPrefix(note) == true)
        #expect(holed.controller.planRoute(route.split(separator: " ").map(String.init)).contains(note))
    }

    @Test("The plan keeps saying which point of its approach is missing")
    func approach() throws {
        let holed = try holed(.approach)
        defer { try? FileManager.default.removeItem(at: holed.directory) }
        let controller = holed.controller
        controller.setFlightPlanCodes(["KBOS", "KTEB"])
        #expect(controller.compiledRoute(for: .active)?.missingPointsNote == nil)
        #expect(controller.applyCifpProcedure(holed.procedure) > 0)
        let note = "goes through \(holed.missing), which has no position"
        #expect(controller.compiledRoute(for: .active)?.missingPointsNote?.contains(note) == true)
        controller.clearLoadedProcedure(kind: .approach)
        #expect(controller.compiledRoute(for: .active)?.missingPointsNote == nil)
    }
}
