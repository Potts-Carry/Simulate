import Foundation

/// Parses live Leidos `ngbweatherBriefing` JSON into typed map hazards, weather items, and GeoJSON.
public enum LeidosNgbParser {
    /// Extracts prioritized `BriefingAttentionItem`s from a Leidos `ngbweatherBriefing` JSON object.
    ///
    /// Severity follows design-briefing-map §5.7: closed/unsafe comes only from Leidos' `ddntm`
    /// section; every `ntm*` section is traversed (unknown ones included); a NOTAM appearing in
    /// several sections is one item; any unrecognised non-empty top-level section is surfaced as
    /// a caution-level `.unclassified` item instead of being dropped.
    public static func parseAttentionItems(
        from ngb: [String: Any],
        context: NgbParseContext = NgbParseContext()
    ) -> [BriefingAttentionItem] {
        var items: [BriefingAttentionItem] = []
        var seenIds = Set<String>()

        func appendUnique(_ item: BriefingAttentionItem) {
            if seenIds.insert(item.id).inserted {
                items.append(item)
            }
        }

        parseTfrs(from: ngb["tfr"] as? [String: Any], into: appendUnique)
        for item in parseNotams(from: ngb, context: context) {
            appendUnique(item)
        }
        parseWeatherAdvisories(from: ngb, into: appendUnique)
        parsePireps(from: ngb["uua"] as? [String: Any], isUrgent: true, into: appendUnique)
        parsePireps(from: ngb["pirep"] as? [String: Any], isUrgent: false, into: appendUnique)
        parseMetars(from: ngb["metar"] as? [String: Any], into: appendUnique)
        parseTafs(from: ngb["taf"] as? [String: Any], into: appendUnique)
        for item in unclassifiedSections(in: ngb) {
            appendUnique(item)
        }

        return items.sorted { lhs, rhs in
            if lhs.severity != rhs.severity {
                return lhs.severity < rhs.severity
            }
            return lhs.title < rhs.title
        }
    }

    // MARK: - Section Parsers

    private static func parseTfrs(
        from section: [String: Any]?,
        into emit: (BriefingAttentionItem) -> Void
    ) {
        guard let section,
              (section["isEmpty"] as? Bool) != true,
              let list = section["temporaryFlightRestrictionList"] as? [[String: Any]] else {
            return
        }
        for (idx, raw) in list.enumerated() {
            let record = raw["notamRecord"] as? [String: Any]
            let geom = parseGeometry(raw["geometry"] as? [String: Any])
                ?? parseGeometry(record?["geometry"] as? [String: Any])
            let center = centroid(of: geom)
            let number = (record?["notamNumber"] as? String)
                ?? (raw["notamNumber"] as? String)
                ?? (raw["notamId"] as? String)
                ?? "TFR #\(idx + 1)"
            let plain = decodeHtmlEntities(
                (record?["notamTextPlainText"] as? String)
                    ?? (record?["plainText"] as? String)
                    ?? (raw["plainText"] as? String)
                    ?? (raw["text"] as? String)
                    ?? "Temporary Flight Restriction"
            )
            let encoded = decodeHtmlEntities(
                (record?["encodedText"] as? String)
                    ?? (raw["encodedText"] as? String)
                    ?? plain
            )
            let altRange = formatAltitudeRange(raw["altitudeRange"] as? [String: Any])

            emit(
                BriefingAttentionItem(
                    id: "tfr-\(idx)-\(number)",
                    category: .tfr,
                    severity: .warning,
                    code: number,
                    title: "TFR \(number)",
                    summary: truncated(plain, maxChars: 180),
                    encodedText: encoded,
                    plainText: plain,
                    flightCategory: nil,
                    latitudeDeg: center?.0,
                    longitudeDeg: center?.1,
                    geometry: geom,
                    altitudeLabel: altRange
                )
            )
        }
    }

    // MARK: - NOTAMs (design-briefing-map §5.7, §7.1)

    /// Sections whose NOTAMs are informational only (shown in the panel's "other" group).
    static let informationalNotamSections: Set<String> = ["ntmgenfdc", "ntmintl", "ntmmil"]
    /// Sections whose NOTAMs are caution regardless of keyword.
    static let airspaceNotamSections: Set<String> = ["ntmairspace", "ntmsua"]

    private struct RawNotam {
        let id: String
        let section: String
        let record: [String: Any]
    }

    private static func parseNotams(
        from ngb: [String: Any],
        context: NgbParseContext
    ) -> [BriefingAttentionItem] {
        // `ddntm` first so a NOTAM listed there and in another section keeps its closed/unsafe class.
        let sectionKeys = ["ddntm"] + ngb.keys.filter { $0.hasPrefix("ntm") }.sorted()
        var order: [String] = []
        var first: [String: RawNotam] = [:]
        var sections: [String: [String]] = [:]
        for key in sectionKeys {
            guard let section = ngb[key], !isExplicitlyEmpty(section) else { continue }
            var records: [[String: Any]] = []
            collectNotamRecords(in: section, into: &records)
            for record in records {
                let id = notamId(record)
                if first[id] == nil {
                    first[id] = RawNotam(id: id, section: key, record: record)
                    order.append(id)
                }
                if sections[id]?.contains(key) != true {
                    sections[id, default: []].append(key)
                }
            }
        }

        let keyAirports = context.keyAirports + closedUnsafeLocations(ngb["ddntm"])
        return order.compactMap { id in
            guard let raw = first[id] else { return nil }
            let isClosedUnsafe = raw.section == "ddntm"
            let severity = isClosedUnsafe
                ? .warning
                : notamSeverity(raw.record, section: raw.section, context: context, keyAirports: keyAirports)
            return notamItem(
                from: raw.record,
                id: id,
                category: isClosedUnsafe ? .closedUnsafeNotam : .notam,
                severity: severity,
                sections: sections[id] ?? [raw.section]
            )
        }
    }

    /// Walks any `ntm*` / `ddntm` shape (`notamSection[].notamRecord[]`, flat lists, location
    /// groups, obstruction groups) and returns every dictionary that carries a `notamNumber`.
    private static func collectNotamRecords(in value: Any, into out: inout [[String: Any]]) {
        if let dict = value as? [String: Any] {
            if dict["notamNumber"] != nil {
                out.append(dict)
                return
            }
            if (dict["isEmpty"] as? Bool) == true { return }
            for key in dict.keys.sorted() where key != "geometry" {
                collectNotamRecords(in: dict[key] as Any, into: &out)
            }
        } else if let list = value as? [Any] {
            for element in list {
                collectNotamRecords(in: element, into: &out)
            }
        }
    }

    /// Stable id: the PDF's own spelling (`!EWR 12/069`, the first two tokens of the encoded
    /// text) when present, otherwise `location-number`. Never includes a per-section index.
    static func notamId(_ record: [String: Any]) -> String {
        let encoded = (record["encodedText"] as? String) ?? (record["notamTextEncoded"] as? String) ?? ""
        let tokens = decodeHtmlEntities(encoded)
            .split(whereSeparator: { $0.isWhitespace })
            .prefix(2)
        if tokens.count == 2, tokens[0].hasPrefix("!") {
            return tokens.joined(separator: " ")
        }
        let loc = (record["notamLocation"] as? String) ?? "?"
        let num = (record["notamNumber"] as? String) ?? "?"
        return "\(loc)-\(num)"
    }

    private static func closedUnsafeLocations(_ ddntm: Any?) -> [String] {
        guard let section = ddntm as? [String: Any],
              let groups = section["closedUnsafeNotam"] as? [[String: Any]] else {
            return []
        }
        return groups.compactMap { $0["location"] as? String }
    }

    /// §5.7 per-record rule. Text matching only ever *upgrades* a record.
    static func notamSeverity(
        _ record: [String: Any],
        section: String,
        context: NgbParseContext,
        keyAirports: [String]
    ) -> BriefingSeverity {
        let text = decodeHtmlEntities(
            (record["encodedText"] as? String) ?? (record["notamTextEncoded"] as? String) ?? ""
        ).uppercased()
        let keyword = normalizedKeyword(record["notamKeyword"])
        let location = (record["notamLocation"] as? String) ?? ""
        let atKeyAirport = keyAirports.contains { sameAirport($0, location) }

        if atKeyAirport {
            if keyword == "RWY",
               ["CLSD", "DECLARED DIST", "THR DSPLCD", "FICON"].contains(where: text.contains) {
                return .caution
            }
            if text.contains("FUEL"), text.contains("NOT AVBL") || text.contains("U/S") {
                return .caution
            }
            // Instrument procedure changes matter to IFR flights; on a VFR flight they are
            // advisory (a large airport carries dozens of IAP/SID amendments).
            if isProcedureNotam(text), context.flightRules != .vfr {
                return .caution
            }
        }
        if keyword == "AIRSPACE" || airspaceNotamSections.contains(section) {
            return .caution
        }
        if keyword == "NAV", context.flightRules != .vfr {
            return .caution
        }
        if informationalNotamSections.contains(section) {
            return .info
        }
        if keyword != nil || record["geometry"] is [String: Any] {
            return .advisory
        }
        return .info
    }

    private static let procedurePattern = try? NSRegularExpression(
        pattern: #"\b(IAP|SID|STAR|ODP)\b|FI/T|FI/P"#
    )

    static func isProcedureNotam(_ upperText: String) -> Bool {
        guard let procedurePattern else { return false }
        let range = NSRange(upperText.startIndex..., in: upperText)
        return procedurePattern.firstMatch(in: upperText, range: range) != nil
    }

    /// `RWY_NOTAM_KEYWORD` → `RWY`; nil/empty → nil.
    static func normalizedKeyword(_ raw: Any?) -> String? {
        guard let raw = raw as? String, !raw.isEmpty else { return nil }
        return raw.replacingOccurrences(of: "_NOTAM_KEYWORD", with: "").uppercased()
    }

    /// `KEWR` and `EWR` name the same airport; NOTAM locations drop the ICAO `K`.
    static func sameAirport(_ lhs: String, _ rhs: String) -> Bool {
        let a = lhs.uppercased()
        let b = rhs.uppercased()
        guard !a.isEmpty, !b.isEmpty else { return false }
        return a == b || "K" + a == b || a == "K" + b
    }

    private static func notamItem(
        from rec: [String: Any],
        id: String,
        category: BriefingHazardCategory,
        severity: BriefingSeverity,
        sections: [String]
    ) -> BriefingAttentionItem {
        let loc = (rec["notamLocation"] as? String) ?? ""
        let num = (rec["notamNumber"] as? String) ?? ""
        let plain = decodeHtmlEntities(
            (rec["notamTextPlainText"] as? String)
                ?? (rec["plainText"] as? String)
                ?? (rec["encodedText"] as? String)
                ?? "NOTAM"
        )
        let encoded = decodeHtmlEntities(
            (rec["notamTextEncoded"] as? String)
                ?? (rec["encodedText"] as? String)
                ?? plain
        )
        let geom = parseGeometry(rec["geometry"] as? [String: Any])
        let center = centroid(of: geom)
        let title = num.isEmpty ? "\(loc) NOTAM" : "\(loc) · \(num)"
        return BriefingAttentionItem(
            id: id,
            category: category,
            severity: severity,
            code: loc,
            title: title,
            summary: truncated(plain, maxChars: 170),
            encodedText: encoded,
            plainText: plain,
            latitudeDeg: center?.0,
            longitudeDeg: center?.1,
            geometry: geom,
            notamKeyword: normalizedKeyword(rec["notamKeyword"]),
            sections: sections
        )
    }

    // MARK: - Unclassified sections (§5.7 fallback row)

    /// Every top-level NGB key this parser knows about (parsed, deliberately informational, or
    /// metadata). `ntm*` keys are always handled by the NOTAM traversal.
    static let knownTopLevelKeys: Set<String> = [
        // warning / caution / weather handled by dedicated parsers
        "tfr", "ddntm", "wst", "ws", "uua", "sevwx", "volcanicAshAdvisory", "nhcbulletin",
        "cwa", "flowControl", "uoa",
        "gicing", "gifr", "gllws", "gmtnobscn", "gturbhigh", "gturblo", "gwindsgt30",
        "icing", "ifr", "llws", "mtnobscn", "turbohigh", "turbolo", "windsgt30",
        "pirep", "metar", "taf",
        // informational (panel "other" group)
        "areaForecast", "convectiveOutlook", "synopsis", "synopsisSurfaceAnalysis",
        "fb", "fzlvl", "gfzlvl", "other",
        // metadata, no severity
        "notices", "briefingIdentifier", "fixList", "gfaLinks", "radarSummaryLinks",
    ]

    private static func unclassifiedSections(in ngb: [String: Any]) -> [BriefingAttentionItem] {
        ngb.keys
            .filter { !$0.hasPrefix("ntm") && !knownTopLevelKeys.contains($0) }
            .sorted()
            .compactMap { key in
                guard let value = ngb[key], hasContent(value) else { return nil }
                return BriefingAttentionItem(
                    id: "unclassified-\(key)",
                    category: .unclassified,
                    severity: .caution,
                    code: key,
                    title: "Unclassified section: \(key)",
                    summary: "Leidos returned a briefing section this app does not recognise. Check the official PDF.",
                    sections: [key]
                )
            }
    }

    private static func isExplicitlyEmpty(_ value: Any) -> Bool {
        ((value as? [String: Any])?["isEmpty"] as? Bool) == true
    }

    private static func hasContent(_ value: Any) -> Bool {
        if let dict = value as? [String: Any] {
            if let empty = dict["isEmpty"] as? Bool { return !empty }
            return dict.values.contains { hasContent($0) }
        }
        if let list = value as? [Any] { return !list.isEmpty }
        if let text = value as? String { return !text.isEmpty }
        return value is NSNumber
    }

    private static func parseWeatherAdvisories(
        from ngb: [String: Any],
        into emit: (BriefingAttentionItem) -> Void
    ) {
        let keys: [(String, String, BriefingSeverity)] = [
            ("wst", "Convective SIGMET", .warning),
            ("sevwx", "Severe Weather", .warning),
            ("volcanicAshAdvisory", "Volcanic Ash Advisory", .warning),
            ("nhcbulletin", "NHC Bulletin", .warning),
            ("flowControl", "Flow Control", .caution),
            ("ws", "SIGMET", .warning),
            ("cwa", "Center Weather Advisory", .caution),
            ("gicing", "G-AIRMET Icing", .caution),
            ("gifr", "G-AIRMET IFR", .caution),
            ("gturblo", "G-AIRMET Low Turb", .caution),
            ("gturbhigh", "G-AIRMET High Turb", .caution),
            ("gmtnobscn", "G-AIRMET Mtn Obscn", .caution),
            ("gllws", "G-AIRMET LLWS", .caution),
            ("gwindsgt30", "G-AIRMET Surface Winds >30kt", .caution),
            ("icing", "AIRMET Icing", .caution),
            ("ifr", "AIRMET IFR", .caution),
            ("turbolo", "AIRMET Low Turb", .caution),
            ("turbohigh", "AIRMET High Turb", .caution),
            ("mtnobscn", "AIRMET Mtn Obscn", .caution),
            ("llws", "AIRMET LLWS", .caution),
            ("windsgt30", "AIRMET Surface Winds >30kt", .caution),
        ]

        for (sectionKey, label, severity) in keys {
            // G-AIRMET sections arrive as a list of issuances, each with `airmets.airmetList`.
            let containers: [[String: Any]]
            if let section = ngb[sectionKey] as? [String: Any] {
                containers = [section]
            } else if let issuances = ngb[sectionKey] as? [[String: Any]] {
                containers = issuances.compactMap { $0["airmets"] as? [String: Any] }
            } else {
                continue
            }
            for section in containers where (section["isEmpty"] as? Bool) != true {
              for (_, value) in section {
                guard let list = value as? [[String: Any]] else { continue }
                for (idx, entry) in list.enumerated() {
                    let geom = parseGeometry(entry["geometry"] as? [String: Any])
                    let center = centroid(of: geom)
                    let text = extractAdvisoryText(from: entry)
                    let code = (entry["series"] as? String)
                        ?? (entry["id"] as? String)
                        ?? (entry["hazard"] as? String)
                        ?? sectionKey.uppercased()
                    emit(
                        BriefingAttentionItem(
                            id: "wx-\(sectionKey)-\(code)-\(idx)",
                            category: .weatherAdvisory,
                            severity: severity,
                            code: code,
                            title: "\(label) \(code)",
                            summary: truncated(text.isEmpty ? label : text, maxChars: 170),
                            encodedText: text,
                            plainText: text,
                            latitudeDeg: center?.0,
                            longitudeDeg: center?.1,
                            geometry: geom
                        )
                    )
                }
              }
            }
        }
    }

    private static func parsePireps(
        from section: [String: Any]?,
        isUrgent: Bool,
        into emit: (BriefingAttentionItem) -> Void
    ) {
        guard let section, (section["isEmpty"] as? Bool) != true else { return }
        for (_, value) in section {
            guard let list = value as? [[String: Any]] else { continue }
            for (idx, entry) in list.enumerated() {
                let rawText = decodeHtmlEntities(
                    (entry["rawText"] as? String)
                        ?? (entry["plainText"] as? String)
                        ?? (entry["encodedText"] as? String)
                        ?? (entry["text"] as? String)
                        ?? "Pilot Report"
                )
                let geom = parseGeometry(entry["geometry"] as? [String: Any])
                let center = centroid(of: geom)
                let code = (entry["location"] as? String) ?? (isUrgent ? "UUA" : "UA")
                emit(
                    BriefingAttentionItem(
                        id: "pirep-\(isUrgent ? "uua" : "ua")-\(idx)-\(code)",
                        category: .pirep,
                        severity: isUrgent ? .warning : .advisory,
                        code: code,
                        title: isUrgent ? "Urgent PIREP (\(code))" : "PIREP (\(code))",
                        summary: truncated(rawText, maxChars: 170),
                        encodedText: rawText,
                        plainText: rawText,
                        latitudeDeg: center?.0,
                        longitudeDeg: center?.1,
                        geometry: geom
                    )
                )
            }
        }
    }

    private static func parseMetars(
        from section: [String: Any]?,
        into emit: (BriefingAttentionItem) -> Void
    ) {
        guard let section,
              (section["isEmpty"] as? Bool) != true,
              let sections = section["metarSection"] as? [[String: Any]] else {
            return
        }
        for sec in sections {
            guard let metars = sec["metars"] as? [[String: Any]] else { continue }
            for entry in metars {
                let station = (entry["airportId"] as? String) ?? ""
                guard !station.isEmpty,
                      let current = entry["currentMetar"] as? [String: Any] else {
                    continue
                }
                let condition = (current["condition"] as? String)?.uppercased()
                let textObj = current["text"] as? [String: Any]
                let encoded = decodeHtmlEntities((textObj?["encodedText"] as? String) ?? "")
                let plain = decodeHtmlEntities((textObj?["plainText"] as? String) ?? encoded)
                let geom = parseGeometry(entry["geometry"] as? [String: Any])
                let center = centroid(of: geom)
                let severity: BriefingSeverity = switch condition {
                case "IFR", "LIFR": .warning
                case "MVFR": .caution
                default: .advisory
                }
                emit(
                    BriefingAttentionItem(
                        id: "metar-\(station)",
                        category: .metar,
                        severity: severity,
                        code: station,
                        title: "\(station) METAR · \(condition ?? "OBS")",
                        summary: encoded.isEmpty ? truncated(plain, maxChars: 160) : encoded,
                        encodedText: encoded,
                        plainText: plain,
                        flightCategory: condition,
                        latitudeDeg: center?.0,
                        longitudeDeg: center?.1,
                        geometry: geom
                    )
                )
            }
        }
    }

    private static func parseTafs(
        from section: [String: Any]?,
        into emit: (BriefingAttentionItem) -> Void
    ) {
        guard let section,
              (section["isEmpty"] as? Bool) != true,
              let tafs = section["terminalAreaForecast"] as? [[String: Any]] else {
            return
        }
        for taf in tafs {
            let station = (taf["icaoLocation"] as? String) ?? ""
            guard !station.isEmpty else { continue }
            let passing = (taf["passingCondition"] as? [String: Any])?["timeCondition"] as? String
            let tafData = taf["tafData"] as? [[String: Any]] ?? []
            let encodedLines = tafData.compactMap { ($0["text"] as? [String: Any])?["encodedText"] as? String }
            let plainLines = tafData.compactMap { ($0["text"] as? [String: Any])?["plainText"] as? String }
            let encoded = decodeHtmlEntities(encodedLines.joined(separator: " "))
            let plain = decodeHtmlEntities(plainLines.joined(separator: "\n"))
            let geom = parseGeometry(taf["geometry"] as? [String: Any])
            let center = centroid(of: geom)
            emit(
                BriefingAttentionItem(
                    id: "taf-\(station)",
                    category: .taf,
                    severity: (passing == "IFR" || passing == "LIFR") ? .caution : .advisory,
                    code: station,
                    title: "\(station) TAF" + (passing.map { " · \($0)" } ?? ""),
                    summary: truncated(encoded.isEmpty ? plain : encoded, maxChars: 170),
                    encodedText: encoded,
                    plainText: plain,
                    flightCategory: passing?.uppercased(),
                    latitudeDeg: center?.0,
                    longitudeDeg: center?.1,
                    geometry: geom
                )
            )
        }
    }

    // MARK: - Geometry & Text Helpers

    private static func parseGeometry(_ geom: [String: Any]?) -> BriefingGeometry? {
        guard let geom else { return nil }

        if let loc = geom["location"] as? [String: Any],
           let lat = doubleValue(loc["latitude"]),
           let lon = doubleValue(loc["longitude"]) {
            return .point(latitudeDeg: lat, longitudeDeg: lon)
        }

        if let shapes = geom["shape"] as? [[String: Any]] {
            for shape in shapes {
                if let points = shape["point"] as? [[String: Any]] {
                    var ring: [[Double]] = []
                    for pt in points {
                        if let lat = doubleValue(pt["latitude"]),
                           let lon = doubleValue(pt["longitude"]) {
                            ring.append([lon, lat])
                        }
                    }
                    if ring.count >= 3 {
                        return .polygon(ringLonLat: ring)
                    } else if let first = ring.first, first.count == 2 {
                        return .point(latitudeDeg: first[1], longitudeDeg: first[0])
                    }
                }
                if let center = shape["center"] as? [String: Any],
                   let lat = doubleValue(center["latitude"]),
                   let lon = doubleValue(center["longitude"]) {
                    let radiusNm = doubleValue(shape["radius"]) ?? 3.0
                    return .circle(
                        centerLatitudeDeg: lat,
                        centerLongitudeDeg: lon,
                        radiusNm: radiusNm
                    )
                }
            }
        }
        return nil
    }

    private static func centroid(of geometry: BriefingGeometry?) -> (Double, Double)? {
        guard let geometry else { return nil }
        switch geometry {
        case let .point(lat, lon):
            return (lat, lon)
        case let .circle(lat, lon, _):
            return (lat, lon)
        case let .polygon(ring):
            guard !ring.isEmpty else { return nil }
            let sum = ring.reduce(into: (lat: 0.0, lon: 0.0)) { acc, pair in
                if pair.count >= 2 {
                    acc.lon += pair[0]
                    acc.lat += pair[1]
                }
            }
            let count = Double(ring.count)
            return (sum.lat / count, sum.lon / count)
        }
    }

    private static func extractAdvisoryText(from dict: [String: Any]) -> String {
        if let textObj = dict["text"] as? [String: Any] {
            let raw = (textObj["plainText"] as? String) ?? (textObj["encodedText"] as? String) ?? ""
            if !raw.isEmpty { return decodeHtmlEntities(raw) }
        }
        for key in ["plainText", "rawText", "encodedText", "text", "summary", "hazard"] {
            if let s = dict[key] as? String, !s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                return decodeHtmlEntities(s)
            }
        }
        return ""
    }

    private static func formatAltitudeRange(_ dict: [String: Any]?) -> String? {
        guard let dict else { return nil }
        let low = dict["lowAltitude"] ?? dict["floor"]
        let high = dict["highAltitude"] ?? dict["ceiling"]
        if let low, let high {
            return "\(low)–\(high)"
        }
        return nil
    }

    private static func doubleValue(_ raw: Any?) -> Double? {
        switch raw {
        case let d as Double: d.isFinite ? d : nil
        case let n as NSNumber: n.doubleValue.isFinite ? n.doubleValue : nil
        case let s as String: Double(s)
        default: nil
        }
    }

    private static func decodeHtmlEntities(_ raw: String) -> String {
        raw
            .replacingOccurrences(of: "&#176;", with: "°")
            .replacingOccurrences(of: "&deg;", with: "°")
            .replacingOccurrences(of: "&amp;", with: "&")
            .replacingOccurrences(of: "&lt;", with: "<")
            .replacingOccurrences(of: "&gt;", with: ">")
            .replacingOccurrences(of: "&quot;", with: "\"")
            .replacingOccurrences(of: "&#39;", with: "'")
            .replacingOccurrences(of: "_NL_", with: "\n")
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func truncated(_ raw: String, maxChars: Int) -> String {
        guard raw.count > maxChars else { return raw }
        return String(raw.prefix(maxChars - 1)) + "…"
    }
}

/// Builds RFC 7946 GeoJSON FeatureCollections from `BriefingAttentionItem`s for MapLibre rendering
/// (design-briefing-map §5.2: areas, one badge per airport, small diamonds for single points).
///
/// Feature kinds:
/// - `<group>_area`: polygon (TFR, UOA, advisories with a shape), severity coloured.
/// - `airport_badge`: one per airport; `badge_id` = `<severity>|<attention>|<other>|<ddntm 0/1>`
///   names the sprite: the number is that airport's warning + caution NOTAMs, advisories are a
///   small `+N` beside it (obstacles excluded); `severity` = the worst, `label` = a short line of
///   the worst one (warning/caution only).
/// - `metar_ring`: flight-category ring around a METAR station.
/// - `hazard_diamond`: obstacle / NAVAID NOTAMs, PIREPs and shapeless advisories (`badge_id`
///   = `diamond|<severity>`).
/// `info` items are never drawn. Every feature carries the `item_id` it stands for.
public enum BriefingGeoJsonBuilder {
    public static let emptyFeatureCollection = "{\"type\":\"FeatureCollection\",\"features\":[]}"

    public static func buildGeoJson(
        items: [BriefingAttentionItem],
        visibleGroups: Set<BriefingFilterGroup>
    ) -> String {
        var features: [[String: Any]] = []
        features.reserveCapacity(items.count)
        let visible = items.filter { visibleGroups.contains($0.category.filterGroup) && $0.severity != .info }

        // Areas.
        for item in visible {
            guard let ring = item.geometry?.closedPolygonRingLonLat() else { continue }
            features.append(feature(
                lon: nil, lat: nil, ring: ring,
                props: [
                    "item_id": item.id,
                    "kind": "\(groupName(item.category))_area",
                    "hazard_group": groupName(item.category),
                    "severity": item.severity.rawValue,
                    "label": item.title,
                ]
            ))
        }

        // Airport badges.
        for badge in airportBadges(from: visible) {
            var props: [String: Any] = [
                "item_id": badge.itemId,
                "kind": "airport_badge",
                "hazard_group": "notam",
                "airport": badge.airport,
                "severity": badge.severity.rawValue,
                "count": badge.attentionCount,
                "other_count": badge.otherCount,
                "badge_id": badge.spriteId,
                "sort": sortRank(badge.severity),
            ]
            if let label = badge.label { props["label"] = label }
            features.append(feature(lon: badge.longitudeDeg, lat: badge.latitudeDeg, ring: nil, props: props))
        }

        // METAR flight-category rings.
        for item in visible where item.category == .metar {
            guard let lat = item.latitudeDeg, let lon = item.longitudeDeg,
                  let cat = item.flightCategory, !cat.isEmpty else { continue }
            features.append(feature(lon: lon, lat: lat, ring: nil, props: [
                "item_id": item.id,
                "kind": "metar_ring",
                "hazard_group": "metar",
                "severity": item.severity.rawValue,
                "flight_cat": cat,
                "label": "\(item.code) \(cat)",
            ]))
        }

        // Single points.
        let diamonds = visible.filter { item in
            guard item.geometry?.closedPolygonRingLonLat() == nil else { return false }
            switch item.category {
            case .notam, .closedUnsafeNotam, .unclassified: return isSinglePoint(item)
            case .pirep, .weatherAdvisory, .tfr: return true
            case .metar, .taf: return false
            }
        }
        for item in diamonds {
            guard let lat = item.latitudeDeg, let lon = item.longitudeDeg else { continue }
            features.append(feature(lon: lon, lat: lat, ring: nil, props: [
                "item_id": item.id,
                "kind": "hazard_diamond",
                "hazard_group": groupName(item.category),
                "severity": item.severity.rawValue,
                "badge_id": "diamond|\(item.severity.rawValue)",
                "sort": sortRank(item.severity),
                "label": item.code,
            ]))
        }

        let collection: [String: Any] = ["type": "FeatureCollection", "features": features]
        guard let data = try? JSONSerialization.data(withJSONObject: collection),
              let str = String(data: data, encoding: .utf8) else {
            return emptyFeatureCollection
        }
        return str
    }

    /// Airport badges for the visible briefing items (2D map and SVS overlay share them).
    public static func airportBadges(
        items: [BriefingAttentionItem],
        visibleGroups: Set<BriefingFilterGroup>
    ) -> [BriefingAirportBadge] {
        airportBadges(from: items.filter { visibleGroups.contains($0.category.filterGroup) && $0.severity != .info })
    }

    static func airportBadges(from visible: [BriefingAttentionItem]) -> [BriefingAirportBadge] {
        var airports: [String: [BriefingAttentionItem]] = [:]
        var order: [String] = []
        for item in visible where item.geometry?.closedPolygonRingLonLat() == nil
            && item.latitudeDeg != nil && item.longitudeDeg != nil && !isSinglePoint(item) {
            switch item.category {
            case .notam, .closedUnsafeNotam, .unclassified:
                let key = airportKey(item.code)
                if airports[key] == nil { order.append(key) }
                airports[key, default: []].append(item)
            default:
                break
            }
        }
        return order.compactMap { key in
            guard let group = airports[key],
                  let worst = group.min(by: { $0.severity < $1.severity }),
                  let lat = worst.latitudeDeg, let lon = worst.longitudeDeg else { return nil }
            let attention = group.filter { $0.severity <= .caution }.count
            return BriefingAirportBadge(
                airport: worst.code,
                itemId: worst.id,
                latitudeDeg: lat,
                longitudeDeg: lon,
                severity: worst.severity,
                attentionCount: attention,
                otherCount: group.count - attention,
                hasDdntm: group.contains { $0.sections.contains("ddntm") },
                label: worst.severity <= .caution ? headline(worst) : nil
            )
        }
    }

    /// Obstacles and NAVAIDs are drawn as small diamonds, not counted in the airport badge.
    static func isSinglePoint(_ item: BriefingAttentionItem) -> Bool {
        ["OBST", "NAV"].contains(item.notamKeyword ?? "")
    }

    /// `KEWR` and `EWR` are one airport.
    static func airportKey(_ code: String) -> String {
        let c = code.uppercased()
        return (c.count == 4 && c.hasPrefix("K")) ? String(c.dropFirst()) : c
    }

    /// Larger draws on top: warnings above cautions above advisories.
    static func sortRank(_ severity: BriefingSeverity) -> Int {
        switch severity {
        case .warning: 3
        case .caution: 2
        case .advisory: 1
        case .info: 0
        }
    }

    /// The readable part of a NOTAM for the map: `!EWR 12/069 EWR RWY 04L/22R CLSD 2512...`
    /// becomes `EWR RWY 04L/22R CLSD` (no id, no effective times), at most 40 characters.
    static func headline(_ item: BriefingAttentionItem) -> String {
        var tokens = item.encodedText.split(whereSeparator: \.isWhitespace).map(String.init)
        if tokens.first?.hasPrefix("!") == true {
            tokens.removeFirst(min(2, tokens.count))
        }
        var out: [String] = []
        for token in tokens {
            // Effective times (`2512140100-2512141000`, `2512140100EST`) end the readable part.
            if token.prefix(10).count == 10, token.prefix(10).allSatisfy(\.isNumber) { break }
            out.append(token)
            if out.joined(separator: " ").count >= 34 { break }
        }
        let text = out.joined(separator: " ")
        if text.isEmpty { return item.title }
        return text.count > 40 ? String(text.prefix(39)) + "…" : text
    }

    private static func groupName(_ category: BriefingHazardCategory) -> String {
        switch category {
        case .tfr: "tfr"
        case .closedUnsafeNotam: "closed_notam"
        case .unclassified: "unclassified"
        case .notam: "notam"
        case .weatherAdvisory: "wx"
        case .metar: "metar"
        case .taf: "taf"
        case .pirep: "pirep"
        }
    }

    private static func feature(lon: Double?, lat: Double?, ring: [[Double]]?, props: [String: Any]) -> [String: Any] {
        let geometry: [String: Any] = if let ring {
            ["type": "Polygon", "coordinates": [ring]]
        } else {
            ["type": "Point", "coordinates": [lon ?? 0, lat ?? 0]]
        }
        return ["type": "Feature", "geometry": geometry, "properties": props]
    }
}

/// One airport's briefing badge: how many NOTAMs need attention there and how bad the worst is.
public struct BriefingAirportBadge: Equatable, Sendable {
    public let airport: String
    /// The worst item, for selection.
    public let itemId: String
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let severity: BriefingSeverity
    /// Warning + caution NOTAMs: the number on the badge.
    public let attentionCount: Int
    /// Advisory NOTAMs at the same airport, shown as a small `+N` beside the badge
    /// (or as the badge's own small grey number when there is nothing to attend to).
    public let otherCount: Int
    public let hasDdntm: Bool
    /// The worst item as a short readable line (warning / caution only).
    public let label: String?

    /// Sprite id in the `brief` namespace: `<severity>|<attention>|<other>|<ddntm 0/1>`.
    public var spriteId: String { "\(severity.rawValue)|\(attentionCount)|\(otherCount)|\(hasDdntm ? 1 : 0)" }
}
