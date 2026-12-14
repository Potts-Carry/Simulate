import Foundation
import Testing
@testable import FlightDeckKit

/// Map symbols for a briefing (design-briefing-map §5.2): one badge per airport, diamonds for
/// obstacles and NAVAIDs, nothing for informational items.
@Suite("Briefing map symbols")
struct BriefingMapSymbolTests {
    private static func notam(
        _ id: String, _ loc: String, _ severity: BriefingSeverity,
        keyword: String = "RWY", text: String = "", sections: [String] = ["ntmdep"],
        category: BriefingHazardCategory = .notam
    ) -> BriefingAttentionItem {
        BriefingAttentionItem(
            id: id, category: category, severity: severity, code: loc, title: "\(loc) · \(id)",
            summary: "", encodedText: text, latitudeDeg: 40.69, longitudeDeg: -74.17,
            notamKeyword: keyword, sections: sections
        )
    }

    private static func features(_ items: [BriefingAttentionItem]) throws -> [[String: Any]] {
        let json = BriefingGeoJsonBuilder.buildGeoJson(items: items, visibleGroups: Set(BriefingFilterGroup.allCases))
        let obj = try #require(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any])
        return try #require(obj["features"] as? [[String: Any]])
    }

    private static func props(_ f: [String: Any]) -> [String: Any] { f["properties"] as? [String: Any] ?? [:] }

    @Test("One badge per airport: counts warning + caution, advisories as +N, worst colour, KEWR == EWR")
    func oneBadgePerAirport() throws {
        let items = [
            Self.notam("1", "EWR", .advisory),
            Self.notam("2", "KEWR", .caution, text: "!EWR 12/069 EWR RWY 04L/22R CLSD 2512140100-2512141000"),
            Self.notam("3", "EWR", .advisory),
            Self.notam("4", "EWR", .info),
            Self.notam("5", "EWR", .advisory, keyword: "OBST"),
        ]
        let fs = try Self.features(items)
        let badges = fs.filter { Self.props($0)["kind"] as? String == "airport_badge" }
        #expect(badges.count == 1)
        let p = Self.props(try #require(badges.first))
        #expect(p["count"] as? Int == 1)
        #expect(p["other_count"] as? Int == 2)
        #expect(p["severity"] as? String == "caution")
        #expect(p["badge_id"] as? String == "caution|1|2|0")
        #expect(p["label"] as? String == "EWR RWY 04L/22R CLSD")
        #expect(p["item_id"] as? String == "2")
        let diamonds = fs.filter { Self.props($0)["kind"] as? String == "hazard_diamond" }
        #expect(diamonds.count == 1)
        #expect(Self.props(diamonds[0])["badge_id"] as? String == "diamond|advisory")
    }

    @Test("A ddntm entry marks the badge; advisory-only airports get no label")
    func ddntmAndLabels() throws {
        let fs = try Self.features([
            Self.notam("a", "N51", .warning, text: "!N51 12/001 N51 AD AP CLSD", sections: ["ddntm"],
                       category: .closedUnsafeNotam),
            Self.notam("b", "KTEB", .advisory),
        ])
        let byAirport = Dictionary(uniqueKeysWithValues: fs.compactMap { f -> (String, [String: Any])? in
            let p = Self.props(f)
            guard let a = p["airport"] as? String else { return nil }
            return (a, p)
        })
        #expect(byAirport["N51"]?["badge_id"] as? String == "warning|1|0|1")
        #expect(byAirport["KTEB"]?["badge_id"] as? String == "advisory|0|1|0")
        #expect(byAirport["N51"]?["label"] as? String == "N51 AD AP CLSD")
        #expect(byAirport["KTEB"]?["label"] == nil)
    }

    @Test("Informational items are not drawn")
    func infoHidden() throws {
        #expect(try Self.features([Self.notam("i", "EWR", .info)]).isEmpty)
    }
}
