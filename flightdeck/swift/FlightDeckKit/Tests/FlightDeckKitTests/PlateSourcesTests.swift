import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Plate sources")
struct PlateSourcesTests {
    /// A provider that serves one approach plate at KDEN, standing in for a licensed source.
    private struct StubSource: PlateSource {
        let providerId: String
        let pdf: Data

        func plates(forAirport airportCode: String, kind: ProcedurePlateKind?) -> [ProcedurePlateDescriptor] {
            guard airportCode == "KDEN", kind == nil || kind == .approach else { return [] }
            return [descriptor]
        }

        func matchingPlate(for procedure: CifpProcedureSummary) -> ProcedurePlateDescriptor? { nil }

        func pdfData(for descriptor: ProcedurePlateDescriptor) -> Data? {
            descriptor.providerId == providerId ? pdf : nil
        }

        var descriptor: ProcedurePlateDescriptor {
            ProcedurePlateDescriptor(
                id: "\(providerId):KDEN:ILS16R", providerId: providerId, providerBadge: providerId,
                airportIdent: "KDEN", kind: .approach, title: "ILS RWY 16R", pdfName: "ILS16R.PDF",
                cifpIdent: "I16R", isOfficialPdf: true, supportsMapOverlay: true
            )
        }
    }

    private static let faa = StubSource(providerId: ChartProviderRegistry.faaAeroNavId, pdf: Data("faa".utf8))
    private static let jepp = StubSource(providerId: ChartProviderRegistry.jeppesenId, pdf: Data("jepp".utf8))

    @Test("A provider that is not enabled is left out")
    func disabledProviderIgnored() {
        let library = PlateLibrary(sources: [Self.jepp, Self.faa], registry: ChartProviderRegistry())
        #expect(library.sources.map(\.providerId) == [ChartProviderRegistry.faaAeroNavId])
        #expect(library.plates(forAirport: "KDEN").map(\.providerId) == [ChartProviderRegistry.faaAeroNavId])
    }

    @Test("The preferred provider's plates come first, and each PDF comes from the provider that listed it")
    func preferredFirstAndRouted() throws {
        var registry = ChartProviderRegistry()
        registry.selectPreferredProvider(ChartProviderRegistry.jeppesenId)
        let library = PlateLibrary(sources: [Self.faa, Self.jepp], registry: registry)
        let plates = library.plates(forAirport: "KDEN", kind: .approach)
        #expect(plates.map(\.providerId) == [ChartProviderRegistry.jeppesenId, ChartProviderRegistry.faaAeroNavId])
        let faaPlate = try #require(plates.last)
        #expect(library.pdfData(for: faaPlate) == Data("faa".utf8))
        #expect(library.pdfData(for: Self.jepp.descriptor) == Data("jepp".utf8))
    }

    @Test("Charts are grouped by provider, the preferred one first, whatever order they alternate in")
    func groupedBySource() {
        var registry = ChartProviderRegistry()
        registry.selectPreferredProvider(ChartProviderRegistry.jeppesenId)
        let library = PlateLibrary(sources: [Self.faa, Self.jepp], registry: registry)
        let charts = library.plates(forAirport: "KDEN")
        let groups = (charts + charts).groupedBySource()
        #expect(groups.map(\.providerId) == [ChartProviderRegistry.jeppesenId, ChartProviderRegistry.faaAeroNavId])
        #expect(groups.map(\.name) == groups.map(\.providerId))
        #expect(groups.map(\.charts) == charts.map { [$0, $0] })
        #expect([ProcedurePlateDescriptor]().groupedBySource().isEmpty)
    }

    @Test("The FAA d-TPP source lists a plate held by two packs once")
    func faaPacksDeduplicated() throws {
        let fixture = try Self.writePack()
        defer { try? FileManager.default.removeItem(at: fixture.deletingLastPathComponent()) }
        let one = DtppPlateArchive(fileUrl: fixture)
        let two = DtppPlateArchive(fileUrl: fixture)
        let source = FaaDtppPlateSource(archives: [one, two])
        let plates = source.plates(forAirport: "DEN", kind: nil)
        #expect(plates.count == 1)
        let plate = try #require(plates.first)
        #expect(source.pdfData(for: plate) == Data("%PDF-plate".utf8))
    }

    @Test(
        "A procedure finds its FAA plate, and the plate finds its procedure",
        arguments: [
            ("I04L", .approach, "ILS OR LOC RWY 04L"),
            ("DEEZZ6", .sid, "DEEZZ SIX (RNAV)"),
            ("R04LY", .approach, nil),
        ] as [(String, CifpProcedureKind, String?)]
    )
    func plateOfProcedure(ident: String, kind: CifpProcedureKind, title: String?) throws {
        let fixture = try Self.writePack(Self.kennedyPackData())
        defer { try? FileManager.default.removeItem(at: fixture.deletingLastPathComponent()) }
        let archive = DtppPlateArchive(fileUrl: fixture)
        let procedure = CifpProcedureSummary(
            airportIdent: "KJFK", procedureIdent: ident, kind: kind, routeType: 0, humanTitle: ident,
            shortBadge: ident, associatedRunwayDesignator: nil, transitions: []
        )
        let plate = archive.matchingPlate(for: procedure)
        #expect(plate?.title == title)
        if let plate {
            #expect(CifpRustBridge.procedure(shownOn: plate, in: [procedure]) == procedure)
        }
    }

    /// Plates as the FAA lists them: only departures carry a code, with their transition.
    private static func kennedyPackData() -> Data {
        let entries = [
            ("APD", "AIRPORT DIAGRAM", ""),
            ("IAP", "ILS OR LOC RWY 04L", ""),
            ("DP", "DEEZZ SIX (RNAV)", "DEEZZ6.DEEZZ"),
        ].map { code, title, ident in
            """
            {"airport_ident":"KJFK","faa_ident":"JFK","icao_ident":"KJFK","chart_code":"\(code)",
             "chart_name":"\(title)","pdf_name":"\(code).PDF","cifp_ident":"\(ident)",
             "rel_offset":0,"length":10,"sha256_hex":""}
            """
        }
        return packData(catalog: "[\(entries.joined(separator: ","))]", pdf: Data("%PDF-plate".utf8))
    }

    /// A one-plate FBDTPP01 pack.
    static func packData() -> Data {
        let pdf = Data("%PDF-plate".utf8)
        let catalog = """
        [{"airport_ident":"KDEN","faa_ident":"DEN","icao_ident":"KDEN","chart_code":"IAP",
          "chart_name":"ILS RWY 16R","pdf_name":"00001IL16R.PDF","cifp_ident":"I16R",
          "rel_offset":0,"length":\(pdf.count),"sha256_hex":""}]
        """
        return packData(catalog: catalog, pdf: pdf)
    }

    /// An FBDTPP01 pack: magic, catalog length, JSON catalog, then the PDF bytes.
    private static func packData(catalog: String, pdf: Data) -> Data {
        var data = Data("FBDTPP01".utf8)
        var length = UInt32(catalog.utf8.count).littleEndian
        data.append(Data(bytes: &length, count: 4))
        data.append(Data(catalog.utf8))
        data.append(pdf)
        return data
    }

    private static func writePack(_ data: Data = packData()) throws -> URL {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("plates-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let url = dir.appendingPathComponent("dtpp-test.bin")
        try data.write(to: url)
        return url
    }
}
