import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Airspace placement on FlightDeckPad")
struct AirspacePresentationTests {
    @Test("Chart and inspection styles carry the same translucent signals across the Apple bridge")
    func airspaceLayerBridge() throws {
        let layers = FlightDeckAeroStyleLayers.airspace(
            paper: false, ifr: false, high: false, labels: true,
            classG: false, transition: true, restricted: true, military: true, capEnabled: true
        )
        let inspected = FlightDeckAeroStyleLayers.inspectedAirspace()
        for (idx, stack) in [layers, inspected].enumerated() {
            let isTiled = idx == 0
            let json = try JSONSerialization.data(withJSONObject: stack)
            let parsed = try #require(JSONSerialization.jsonObject(with: json) as? [[String: Any]])
            let paints = parsed.compactMap { $0["paint"] as? [String: Any] }
            let unbounded = try #require(paints.first { $0["fill-extrusion-translucent-profile"] as? String == "fade-top" })
            #expect(unbounded["fill-extrusion-part"] as? String == "walls")
            #expect(unbounded["fill-extrusion-height"] as? Double == 100_000)
            if isTiled {
                let open = try #require(paints.first { $0["fill-extrusion-translucent-profile"] as? String == "open-density" })
                #expect(open["fill-extrusion-height"] as? Double == 100_000)
                #expect(paints.contains { $0["fill-extrusion-translucent-profile"] as? String == "density" })
                #expect(paints.contains { $0["fill-extrusion-floor-pattern"] as? String == "airspace-pattern:soft-hex" })
                #expect(paints.contains { $0["fill-extrusion-wall-pattern"] as? String == "airspace-pattern:soft-hex" })
                #expect(paints.contains { ($0["fill-extrusion-floor-pattern-lod"] as? [Double])?.first == 95 })
            } else {
                #expect(!paints.contains { $0["fill-extrusion-translucent-profile"] as? String == "density" })
                #expect(!paints.contains { $0["fill-extrusion-translucent-profile"] as? String == "open-density" })
                #expect(!paints.contains { $0["fill-extrusion-floor-pattern"] != nil })
                #expect(!paints.contains { $0["fill-extrusion-wall-pattern"] != nil })
            }
            #expect(paints.contains { $0["fill-extrusion-base-min-agl"] != nil && $0["fill-extrusion-height-min-agl"] != nil })
            #expect(paints.contains { $0["line-elevation-min-agl"] != nil })
        }
        let patterns = FlightDeckAeroStyleLayers.airspacePatterns()
        let softHex = try #require(patterns.first { $0.name == "airspace-pattern:soft-hex" })
        #expect(softHex.sdf && softHex.width == 256 && softHex.height == 444 && softHex.rgba.count == 256 * 444 * 4)
    }

    @Test("Cape Canaveral keeps continuous and intermittent NASR volumes distinct in map picks")
    func capeSectors() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = AeroDataPackStore(storeDirectory: dir)
        let seed = try #require(store.installedPacks.first { $0.authority == .faaNasrAirspace })
        guard ["2612", "2613"].contains(seed.airacCode) else { return }
        store.setReferenceUtcOverride(seed.effectiveFromUtc.addingTimeInterval(60))
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        let pad = controller.airspacesAtPoint(latitudeDeg: 28.608, longitudeDeg: -80.604)
        let lower = try #require(pad.first { $0.ident == "R-2932" })
        #expect(lower.lowerDatum == "sfc" && lower.upperDatum == "msl")
        #expect(lower.upperFt == 5000 && lower.upperExclusive)
        let north = controller.airspacesAtPoint(latitudeDeg: 28.765, longitudeDeg: -80.736)
        let west = controller.airspacesAtPoint(latitudeDeg: 28.795, longitudeDeg: -80.90)
        for (hits, ident, floor, datum) in [
            (pad, "R-2933", 5000, "msl"), (north, "R-2934", 0, "sfc"), (west, "R-2935", 11000, "msl")
        ] {
            let sector = try #require(hits.first { $0.ident == ident })
            #expect(sector.lowerFt == floor && sector.lowerDatum == datum)
            #expect(sector.upperDatum == "unl" && sector.altitudeSummary.hasSuffix("to unlimited"))
            #expect(sector.outlineGeoJson.contains("\"source_upper_datum\":\"unl\""))
        }
    }

    @Test("AIXM terrain limits and source disagreements survive iPad search and point selection")
    func specialUseLimits() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = AeroDataPackStore(storeDirectory: dir)
        let seed = try #require(store.installedPacks.first { $0.authority == .faaNasrAirspace })
        guard seed.airacCode == "2612" else { return }
        store.setReferenceUtcOverride(seed.effectiveFromUtc.addingTimeInterval(60))
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        let point = controller.airspacesAtPoint(latitudeDeg: 32.83313, longitudeDeg: -110.00849)
        for hits in [point, controller.searchAirspaces("JACKAL")] {
            let low = try #require(hits.first { $0.ident == "JACKAL LOW MOA" && $0.lowerFt == 100 })
            let high = try #require(hits.first { $0.ident == "JACKAL MOA" })
            #expect(low.upperMinAglFt == 3000)
            #expect(low.upperMinAglFt == high.lowerMinAglFt)
            #expect(low.upperFt == 11000 && high.lowerFt == 11000)
            #expect(low.upperExclusive && !high.lowerExclusive && high.upperExclusive)
            #expect(low.altitudeSummary == "100 ft AGL to below the higher of 11,000 ft MSL and 3,000 ft AGL")
            #expect(high.altitudeSummary == "The higher of 11,000 ft MSL and 3,000 ft AGL to below FL180")
            #expect(low.outlineGeoJson.contains("\"upper_min_agl_ft\":3000"))
            #expect(high.outlineGeoJson.contains("\"lower_min_agl_ft\":3000"))
        }
        let hudson = controller.airspacesAtPoint(latitudeDeg: 40.775, longitudeDeg: -73.999)
        let center = hudson.filter { $0.classCode == "ARTCC" && $0.ident == "KZNY" }
        #expect(center.map(\.altitudeSummary) == ["Low altitude sectors", "High altitude sectors"])
        #expect(center.allSatisfy { $0.categoryTitle == "ARTCC" })
        #expect(center.allSatisfy { $0.upperDatum == "unspecified" && !$0.outlineGeoJson.contains("upper_m") })
        #expect(Set(center.map(\.id)).count == 2)
        let occasional = try #require(controller.searchAirspaces("EGLIN A WEST").first)
        #expect(occasional.lowerFt == 1000 && occasional.lowerDatum == "agl")
        #expect(occasional.lowerMinAglFt == nil && occasional.remarks.contains("200 ft AGL"))
        let cape = controller.airspacesAtPoint(latitudeDeg: 28.4475, longitudeDeg: -80.690165)
        let unlimited = try #require(cape.first { $0.ident == "R-2934" })
        #expect(unlimited.categoryTitle == "RESTRICTED" && unlimited.compactCategoryTitle == "R")
        #expect(unlimited.altitudeSummary == "1,200 ft MSL to unlimited")
        #expect(unlimited.remarks.contains("1200 ft AGL"))
        let west = controller.airspacesAtPoint(latitudeDeg: 32.683889, longitudeDeg: -113.949855)
        let high = try #require(west.first { $0.ident == "R-2301W" })
        #expect(high.upperDatum == "msl" && high.upperFt == 80000 && high.remarks.contains("FL800"))
        let luke = try #require(controller.searchAirspaces("A-231").first { $0.lowerFt == 4000 })
        #expect(luke.categoryTitle == "ALERT" && luke.compactCategoryTitle == "ALERT")
        #expect(luke.lowerDatum == "msl" && luke.remarks.contains("4000 ft AGL"))
        let inner = controller.airspacesAtPoint(latitudeDeg: 31.2877775, longitudeDeg: -88.9125)
        let deSoto = inner.filter { $0.ident == "DE SOTO 1 MOA" }
        #expect(deSoto.map(\.altitudeSummary) == ["3,000 ft AGL to 10,000 ft MSL"])
    }

    @Test("Point and catalog inspection use the same active NASR cycle as the globe")
    func activeAirspacePack() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = AeroDataPackStore(storeDirectory: dir)
        let seed = try #require(store.installedPacks.first { $0.authority == .faaNasrAirspace })
        store.setReferenceUtcOverride(seed.effectiveFromUtc.addingTimeInterval(60))
        let active = try #require(store.resolvedPackSet().airspace)
        #expect(PmtilesArchiveReader.preservesAirspaceDatums(atPath: active.filePath))
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        if active.airacCode == "2612" {
            // Paired points roughly eight metres either side of the NASR Area K edges
            // catch coarse tiles that move a selected point to a different shelf.
            for (latitude, longitude, floor) in [
                (40.775, -74.015, 1800), (40.775, -73.999, 1300), (40.775, -73.989, 0),
                (40.775, -73.9918693, 1300), (40.775, -73.9916555, 0),
                (40.765, -74.0171196, 1800), (40.765, -74.0169058, 1300),
                (40.765, -73.9981479, 1300), (40.765, -73.9979341, 1500)
            ] {
                let hits = controller.airspacesAtPoint(latitudeDeg: latitude, longitudeDeg: longitude)
                let b = try #require(hits.first { $0.classCode == "B" })
                #expect(b.categoryTitle == "CLASS B" && b.compactCategoryTitle == "B")
                #expect(b.lowerFt == floor)
                #expect(b.upperFt == 7000)
                #expect(b.upperDatum == "msl")
            }
            for (latitude, longitude, bands) in [
                (32.9084778, -117.2972004, [[1800, 3200], [6800, 10000]]),
                (32.8637742, -117.1931751, [[0, 3200], [4800, 10000]]),
                (30.0556019, -90.3619259, [[0, 1000], [2000, 7000]]),
                (30.0616697, -90.3629430, [[600, 1000], [2000, 7000]])
            ] {
                let hits = controller.airspacesAtPoint(latitudeDeg: latitude, longitudeDeg: longitude)
                let shelves = hits.filter { $0.classCode == "B" }.sorted { $0.lowerFt < $1.lowerFt }
                #expect(shelves.map { [$0.lowerFt, $0.upperFt] } == bands)
                #expect(shelves.allSatisfy { $0.upperDatum == "msl" })
                #expect(Set(shelves.map(\.id)).count == 2)
            }
            let tinker = controller.airspacesAtPoint(latitudeDeg: 35.4183456, longitudeDeg: -97.3703442)
            #expect(tinker.contains { $0.classCode == "C" && $0.ident == "TIK" })
            for (ident, datum) in [("R-6604B", "unl"), ("W-155A", "fl"), ("R-2601D", "msl")] {
                let hit = try #require(controller.searchAirspaces(ident).first)
                #expect(hit.upperDatum == datum)
                let geo = try JSONSerialization.jsonObject(with: Data(hit.outlineGeoJson.utf8))
                let features = try #require((geo as? [String: Any])?["features"] as? [[String: Any]])
                let props = try #require(features.first?["properties"] as? [String: Any])
                #expect(props["source_upper_datum"] as? String == datum)
            }
            for (name, datum) in [("KOTZEBUE CLASS E2", "aa"), ("POINT LAY CLASS E5", "aa"),
                                  ("YUMA CLASS E2", "unspecified")] {
                let matches = controller.searchAirspaces(name)
                #expect(matches.contains { $0.upperDatum == datum })
            }
        }
        let expiry = seed.effectiveUntilUtc
        if let next = store.prefetchedUpcomingPack(for: .faaNasrAirspace) {
            #expect(next.effectiveFromUtc == expiry)
            store.setReferenceUtcOverride(expiry.addingTimeInterval(-1))
            #expect(store.resolvedPackSet().airspace == seed)
            store.setReferenceUtcOverride(expiry)
            #expect(store.resolvedPackSet().airspace == next)
            #expect(store.validity(for: .faaNasrWaypoints).activePack == nil)
            let hits = controller.airspacesAtPoint(latitudeDeg: 28.608, longitudeDeg: -80.604)
            if next.airacCode == "2613" {
                #expect(hits.contains { $0.ident == "R-2933" && $0.upperDatum == "unl" && $0.lowerFt == 5000 })
                #expect(controller.searchAirspaces("R-2934").contains { $0.upperDatum == "unl" })
            }
            store.setReferenceUtcOverride(next.effectiveUntilUtc)
        } else {
            store.setReferenceUtcOverride(expiry)
        }
        #expect(store.resolvedPackSet().airspace == nil)
        #expect(controller.searchAirspaces("R-6604B").isEmpty)
        #expect(controller.airspacesAtPoint(latitudeDeg: 40.775, longitudeDeg: -73.999).isEmpty)
    }

    @Test("An otherwise readable PMTiles file without published vertical references cannot supply airspace")
    func incompatibleArchive() throws {
        let fm = FileManager.default
        let dir = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? fm.removeItem(at: dir) }
        let resources = dir.appendingPathComponent("resources")
        try fm.createDirectory(at: resources, withIntermediateDirectories: true)
        let store = AeroDataPackStore(storeDirectory: dir.appendingPathComponent("seed"))
        let surface = try #require(store.installedPacks.first { $0.authority == .faaAirportSurface })
        let nasr = try #require(store.installedPacks.first { $0.authority == .faaNasrAirspace })
        let source = URL(fileURLWithPath: nasr.filePath).deletingLastPathComponent()
        let manifest = "flightbag_nasr_manifest.json"
        try fm.copyItem(at: source.appendingPathComponent(manifest), to: resources.appendingPathComponent(manifest))
        let file = resources.appendingPathComponent("airspace.pmtiles")
        try fm.createSymbolicLink(at: file, withDestinationURL: URL(fileURLWithPath: surface.filePath))
        #expect(PmtilesArchiveReader(filePath: file.path) != nil)
        let bad = AeroDataPackStore(storeDirectory: dir.appendingPathComponent("test"), resourceDirectoryOverride: resources)
        #expect(bad.installedPacks.contains { $0.filePath == file.path })
        #expect(bad.resolvedPackSet(at: nasr.effectiveFromUtc).airspace == nil)
    }

    @Test("Bundled airspace manifest with rebuilt_from_sha256_hex skips stripped upstream download; missing manifest hides seed")
    func rebuiltAirspaceManifestPreventsStrippedDownload() throws {
        let fm = FileManager.default
        let dir = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? fm.removeItem(at: dir) }
        let withManifest = dir.appendingPathComponent("with-manifest")
        let withoutManifest = dir.appendingPathComponent("without-manifest")
        try fm.createDirectory(at: withManifest, withIntermediateDirectories: true)
        try fm.createDirectory(at: withoutManifest, withIntermediateDirectories: true)

        let baseline = AeroDataPackStore(storeDirectory: dir.appendingPathComponent("seed"))
        let nasr = try #require(baseline.installedPacks.first { $0.authority == .faaNasrAirspace })
        let source = URL(fileURLWithPath: nasr.filePath).deletingLastPathComponent()
        let manifestName = "flightbag_nasr_manifest.json"
        let manifestSrc = source.appendingPathComponent(manifestName)
        let manifestData = try Data(contentsOf: manifestSrc)
        let manifestJson = try #require(try JSONSerialization.jsonObject(with: manifestData) as? [String: Any])
        let tileInfo = try #require(manifestJson["airspace_pmtiles"] as? [String: Any])
        let rebuiltFromSha = try #require(tileInfo["rebuilt_from_sha256_hex"] as? String)

        // With both airspace.pmtiles AND flightbag_nasr_manifest.json, the store discovers the
        // valid rebuilt seed and recognizes the stripped upstream release SHA-256 as satisfied.
        try fm.createSymbolicLink(
            at: withManifest.appendingPathComponent("airspace.pmtiles"),
            withDestinationURL: URL(fileURLWithPath: nasr.filePath)
        )
        try fm.copyItem(at: manifestSrc, to: withManifest.appendingPathComponent(manifestName))
        let goodStore = AeroDataPackStore(
            storeDirectory: dir.appendingPathComponent("good"),
            resourceDirectoryOverride: withManifest
        )
        goodStore.setReferenceUtcOverride(nasr.effectiveFromUtc.addingTimeInterval(60))
        #expect(goodStore.validity(for: .faaNasrAirspace).isValidForUse)
        let release = AeroDataPackStore.parseRemoteManifestEntries(Data("""
        [{"authority": "faa_nasr", "airac_code": "\(nasr.airacCode)", "effective_date": "\(nasr.effectiveDate)",
          "expires_date": "\(nasr.expiresDate)", "url": "file:///absent", "sha256_hex": "\(rebuiltFromSha)", "size_bytes": 1}]
        """.utf8))
        let choice = goodStore.choosePack(for: .faaNasrAirspace, listed: release)
        #expect(release.count == 1)
        #expect(choice.fetch == nil && !choice.conflict)

        // Without flightbag_nasr_manifest.json (the Vision Pro bundling gap), the seed cannot be
        // discovered, causing the store to attempt downloading the stripped upstream archive.
        try fm.createSymbolicLink(
            at: withoutManifest.appendingPathComponent("airspace.pmtiles"),
            withDestinationURL: URL(fileURLWithPath: nasr.filePath)
        )
        let missingManifestStore = AeroDataPackStore(
            storeDirectory: dir.appendingPathComponent("missing"),
            resourceDirectoryOverride: withoutManifest
        )
        missingManifestStore.setReferenceUtcOverride(nasr.effectiveFromUtc.addingTimeInterval(60))
        #expect(missingManifestStore.installedPacks.filter { $0.authority == .faaNasrAirspace && $0.isBundledSeed }.isEmpty == false
            ? !missingManifestStore.installedPacks.contains { $0.filePath.hasPrefix(withoutManifest.path) }
            : true)
    }

    @Test("Camera fallback keeps pressure feet distinct from MSL")
    func ownshipHeight() {
        let mixed = OwnshipSnapshot(altitudeMslM: 335.28, pressureAltitudeFt: 1500)
        let baro = OwnshipSnapshot(pressureAltitudeFt: 1500)
        #expect(mixed.cameraHeightM == 335.28)
        #expect(mixed.mapAltitudeLabel == "1100FT")
        #expect(baro.cameraHeightM == 1500 * 0.3048)
        #expect(baro.mapAltitudeLabel == "1500FT PA")
        #expect(baro.altitudeMslM == nil)
        #expect(OwnshipSnapshot().cameraHeightM == nil)
        #expect(OwnshipSnapshot().mapAltitudeLabel == nil)
        #expect(OwnshipSnapshot(altitudeMslM: -30.48).mapAltitudeLabel == "-100FT")
        #expect(mixed.airspaceCapFt(aboveFt: 200) == 1300)
        #expect(baro.airspaceCapFt(aboveFt: 200) == nil)
        let invalid = OwnshipSnapshot(gnssValid: false, altitudeMslM: 335.28)
        #expect(invalid.airspaceCapFt(aboveFt: 200) == nil)
        #expect(invalid.cameraHeightM == nil)
    }

    @Test("A horizontal-only device fix clears the previous altitude through fusion and the frame bridge")
    func deviceAltitudeLoss() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let controller = FlightDeckController(
            body: .earthWgs84Egm96, dataPackStore: AeroDataPackStore(storeDirectory: dir)
        )
        controller.sourceMode = .connextLiveTcp
        controller.allowDeviceGnssFallback = true
        controller.deviceSensors.stop()
        for (time, accuracy) in [(UInt64(1_000), 5.0), (2_000, 0.0), (3_000, -1.0)] {
            controller.ingestDeviceGnss(
                latitudeDeg: 40.775, longitudeDeg: -73.999,
                gnssAltitudeM: DeviceSensorBridge.mslHeight(335.28, verticalAccuracy: accuracy),
                pressureAltitudeFt: 1500, groundSpeedKt: 0, nowMs: time
            )
            let own = try #require(controller.stepFrame(nowMs: time + 20)).ownship
            #expect(own.gnssValid)
            #expect(own.cameraHeightM == (accuracy > 0 ? 335.28 : 1500 * 0.3048))
            #expect(own.airspaceCapFt(aboveFt: 200) == (accuracy > 0 ? 1300 : nil))
        }
        controller.ingestDeviceGnss(
            latitudeDeg: 40.775, longitudeDeg: -73.999, gnssAltitudeM: nil,
            pressureAltitudeFt: nil, groundSpeedKt: 0, nowMs: 4_000
        )
        let horizontal = try #require(controller.stepFrame(nowMs: 4_020)).ownship
        #expect(horizontal.gnssValid)
        #expect(horizontal.cameraHeightM == nil)
        #expect(horizontal.mapAltitudeLabel == nil)
        #expect(DeviceSensorBridge.mslHeight(-22.3, verticalAccuracy: 1) == -22.3)
        #expect(DeviceSensorBridge.mslHeight(.nan, verticalAccuracy: 1) == nil)
    }

    @Test("Reported sea level and an absent or terrain-relative replay height stay distinct")
    func replayHeight() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let controller = FlightDeckController(
            body: .earthWgs84Egm96, dataPackStore: AeroDataPackStore(storeDirectory: dir)
        )
        for (mode, height, absolute) in [
            ("absolute", ",0", true), ("absolute", "", false), ("relativeToGround", ",335.28", false)
        ] {
            let xml = """
            <kml><Placemark><LineString><altitudeMode>\(mode)</altitudeMode>
            <coordinates>-74,40.77\(height) -74,40.78\(height)</coordinates></LineString></Placemark></kml>
            """
            try #require(controller.loadKmlData(Data(xml.utf8)))
            controller.setKmlPlayback(paused: true, speedMultiplier: 1)
            #expect(controller.kmlPlayback.coordinates.count == 2)
            #expect(controller.kmlPlayback.hasAltitudeProfile == absolute)
            let own = try #require(controller.latestFrame?.ownship)
            #expect(own.gnssValid)
            #expect(own.airspaceCapFt(aboveFt: 200) == (absolute ? 200 : nil))
        }
    }

    @Test("The frequency of an airspace is the one that gives the clearance, never ATIS")
    func controlFrequency() throws {
        func frequency(classCode: String, _ roles: [(String, String)]) throws -> String? {
            let entries = roles.map { role, mhz in
                """
                {"role":"\(role)","label":"","freq_mhz":"\(mhz)","freq_khz":\(Int((Double(mhz) ?? 0) * 1_000)),
                 "callsign":"","sector":"","hours":"","remark":""}
                """
            }
            let json = """
            [{"airspace_key":"K","ident":"JFK","name":"N","class_code":"\(classCode)","local_type":"","lower_ft":0,
              "upper_ft":7000,"lower_datum":"sfc","upper_datum":"msl","altitude_summary":"","agency":"","hours":"",
              "is_enroute_blanket":false,"center_lat":40,"center_lon":-74,
              "frequencies":[\(entries.joined(separator: ","))],"outline_geojson":""}]
            """
            return try JSONDecoder().decode([InspectedAirspace].self, from: Data(json.utf8)).first?
                .controlFrequency?.freqMhz
        }
        let kennedy = [("ATIS", "115.40"), ("CLNC", "135.05"), ("GND", "121.65"), ("TWR", "119.10")]
        #expect(try frequency(classCode: "B", kennedy) == nil)
        #expect(try frequency(classCode: "B", kennedy + [("APCH", "269.00"), ("APCH", "125.70")]) == "125.70")
        #expect(try frequency(classCode: "D", kennedy) == "119.10")
        #expect(try frequency(classCode: "R", [("TWR", "119.10"), ("CTR", "125.75")]) == "125.75")
    }
}
