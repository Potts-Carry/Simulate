import Foundation

/// Navigation point classification across Earth (`FAA NASR` / `ICAO`) and off-world reference bodies.
public enum WaypointKind: String, Codable, CaseIterable, Sendable {
    case airport = "airport"
    case vortac = "vortac"
    case vorDme = "vor_dme"
    case vor = "vor"
    case tacan = "tacan"
    case ndb = "ndb"
    case fix = "fix"
    case vfrWaypoint = "vfr"
    case coordinate = "coordinate"
    case planetarySite = "site"

    /// ForeFlight-aligned type label for search & NavLog rows (`""` for airports — never `"APT"`).
    public var badge: String {
        switch self {
        case .airport: ""
        case .vortac: "VORTAC"
        case .vorDme: "VOR/DME"
        case .vor: "VOR"
        case .tacan: "TACAN"
        case .ndb: "NDB"
        case .fix: "FIX"
        case .vfrWaypoint: "VP"
        case .coordinate: "GPS"
        case .planetarySite: "SITE"
        }
    }

    /// SF Symbol icon representing this navigation point category in ForeFlight-style lists.
    public var symbolName: String {
        switch self {
        case .airport: "airplane.circle.fill"
        case .vortac, .vorDme, .vor: "dot.radiowaves.up.forward"
        case .tacan: "antenna.radiowaves.left.and.right"
        case .ndb: "wave.3.right"
        case .fix: "diamond.fill"
        case .vfrWaypoint: "flag.fill"
        case .coordinate: "location.north.circle.fill"
        case .planetarySite: "globe"
        }
    }

    /// Descriptive category label for detail sheets and NavLog rows.
    public var title: String {
        switch self {
        case .airport: "Airport"
        case .vortac: "VORTAC"
        case .vorDme: "VOR/DME"
        case .vor: "VOR"
        case .tacan: "TACAN / DME"
        case .ndb: "NDB"
        case .fix: "RNAV / IFR Fix"
        case .vfrWaypoint: "VFR Waypoint"
        case .coordinate: "Lat/Lon Coordinate"
        case .planetarySite: "Planetary Landmark"
        }
    }

    /// Search tie-breaker rank (prominent airports and VHF navaids ahead of 5-letter fixes).
    public var prominenceRank: Int {
        switch self {
        case .airport: 0
        case .vortac: 1
        case .vorDme: 2
        case .vor: 3
        case .tacan: 4
        case .ndb: 5
        case .fix: 6
        case .vfrWaypoint: 7
        case .coordinate: 8
        case .planetarySite: 0
        }
    }

    init?(packCode: UInt8) {
        switch packCode {
        case 0: self = .airport
        case 1: self = .vortac
        case 2: self = .vorDme
        case 3: self = .vor
        case 4: self = .tacan
        case 5: self = .ndb
        case 6: self = .fix
        case 7: self = .vfrWaypoint
        case 8: self = .tacan
        case 9: self = .ndb
        case 10: self = .airport
        case 11: self = .airport
        default: return nil
        }
    }
}

/// Resolved navigation point from `SIMWPT01` (`FAA NASR`), `AirportDatabase`, coordinate parser, or planetary gazetteer.
public struct NavigationPoint: Equatable, Hashable, Identifiable, Sendable {
    public let key: String
    public let identifier: String
    public let kind: WaypointKind
    public let name: String
    public let region: String
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let elevationDatumM: Double
    public let runways: [String]

    public var id: String { key }

    public init(
        key: String,
        identifier: String,
        kind: WaypointKind,
        name: String,
        region: String,
        latitudeDeg: Double,
        longitudeDeg: Double,
        elevationDatumM: Double = 0.0,
        runways: [String] = []
    ) {
        self.key = key
        self.identifier = identifier
        self.kind = kind
        self.name = name
        self.region = region
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
        self.elevationDatumM = elevationDatumM
        self.runways = runways
    }
}

/// Strict ASCII-only flight-plan input sanitizer and coordinate parser (`Pilotage` `RouteIdentifierInput` rules).
public enum RouteAsciiInput {
    /// Normalizes `raw` to uppercase ASCII route tokens (`A-Z`, `0-9`, space, `./+-*`, `@`, `'`, `<`, `>` for `LAT/LON`, crossing radials, and `@alt` constraints).
    /// Returns `nil` if `raw` contains any unsupported character or non-ASCII text.
    public static func normalized(_ raw: String) -> String? {
        var output = ""
        output.reserveCapacity(raw.utf8.count)
        for scalar in raw.unicodeScalars {
            switch scalar.value {
            case 65...90, 48...57, 42, 43, 44, 45, 46, 47, 64, 34, 39, 60, 61, 62:
                output.unicodeScalars.append(scalar)
            case 0x00B0, 0x00BA: // ° º
                output.append("°")
            case 0x201C, 0x201D, 0x2033: // “ ” ″
                output.append("\"")
            case 97...122:
                if let upper = UnicodeScalar(scalar.value - 32) {
                    output.unicodeScalars.append(upper)
                }
            case 9, 10, 13, 32:
                output.append(" ")
            case 0x2265: // ≥
                output.append(">=")
            case 0x2264: // ≤
                output.append("<=")
            case 0x2013, 0x2014: // – —
                output.append("-")
            case 0x2018, 0x2019, 0x2032: // ‘ ’ ′
                output.append("'")
            default:
                return nil
            }
        }
        return output
    }

    /// Splits an inline waypoint token such as `"47N@>=2000'"` or `"47N@2000-4000"` into `(baseIdent, constraint)`.
    public static func splitWaypointAndAltitude(_ rawToken: String) -> (baseIdent: String, constraint: WaypointAltitudeConstraint?) {
        let trimmed = rawToken.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        guard let atIdx = trimmed.firstIndex(of: "@") else {
            return (trimmed, nil)
        }
        let base = String(trimmed[..<atIdx]).trimmingCharacters(in: .whitespaces)
        let suffix = String(trimmed[trimmed.index(after: atIdx)...]).trimmingCharacters(in: .whitespaces)
        guard !base.isEmpty else {
            return (trimmed, nil)
        }
        if suffix.isEmpty {
            return (base, nil)
        }
        return (base, WaypointAltitudeConstraint.parse(suffix))
    }

    /// Splits normalized route text into ordered identifier words, omitting `"DCT"` filler tokens.
    public static func words(from text: String) -> [String] {
        text
            .split(whereSeparator: { $0.isWhitespace })
            .map { String($0).uppercased() }
            .filter { !$0.isEmpty && $0 != "DCT" }
    }

    /// Parses decimal slash/comma pairs (`40.58/-74.70`, `38.39, -119.55`), ICAO compact formats
    /// (`40N074W`, `4030S074E`, `40N07415E`, `4030N07415W`, `4030N/07415W`, `4030/07415`, `403823N0734644W`),
    /// ARINC 5-char oceanic fixes (`5030N`, `50N30`, `5030E`, `50E30`, `5030S`, `5030W`, `50S30`, `50W30`),
    /// and spaced DM/DMS (`N38 23.4 W119 33.0`, `38°23'24"N 119°33'00"W`).
    /// Preserves canonical ICAO/ARINC tokens as `identifier` (with `region: "COORD"`).
    public static func parseCoordinate(_ rawToken: String) -> NavigationPoint? {
        let token = rawToken.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        guard !token.isEmpty else { return nil }

        if let icaoPt = parseCanonicalIcaoOrArincCoordinate(token) {
            return icaoPt
        }

        for sep in ["/", ","] {
            if token.contains(sep) {
                let parts = token.split(separator: Character(sep), omittingEmptySubsequences: false)
                    .map { $0.trimmingCharacters(in: .whitespaces) }
                if parts.count == 2,
                   let lat = parseSignedAngle(parts[0], isLatitude: true),
                   let lon = parseSignedAngle(parts[1], isLatitude: false) {
                    return makeCoordinatePoint(lat: lat, lon: lon)
                }
            }
        }

        // Spaced DM/DMS pair (`N38 23.4 W119 33.0`, `38°23'24"N 119°33'00"W`).
        let spaceTokens = token.split(whereSeparator: { $0.isWhitespace }).map(String.init)
        if spaceTokens.count >= 2 {
            for split in 1..<spaceTokens.count {
                let lhs = spaceTokens[..<split].joined(separator: " ")
                let rhs = spaceTokens[split...].joined(separator: " ")
                if let lat = parseSignedAngle(lhs, isLatitude: true),
                   let lon = parseSignedAngle(rhs, isLatitude: false) {
                    return makeCoordinatePoint(lat: lat, lon: lon)
                }
            }
        }
        return nil
    }

    private static func parseCanonicalIcaoOrArincCoordinate(_ token: String) -> NavigationPoint? {
        let chars = Array(token)
        // Slash degree-minute forms: `4030N/07415W` or `4030/07415` (N/W default).
        if let slashIdx = token.firstIndex(of: "/") {
            let lhs = String(token[..<slashIdx]).trimmingCharacters(in: .whitespaces)
            let rhs = String(token[token.index(after: slashIdx)...]).trimmingCharacters(in: .whitespaces)
            if !rhs.contains("/") {
                if lhs.count == 5, rhs.count == 6,
                   let latH = lhs.last, let lonH = rhs.last,
                   (latH == "N" || latH == "S"), (lonH == "E" || lonH == "W"),
                   let lat = parseDegMin(String(lhs.prefix(2)), String(lhs.dropFirst(2).prefix(2)), isNeg: latH == "S", limit: 90.0),
                   let lon = parseDegMin(String(rhs.prefix(3)), String(rhs.dropFirst(3).prefix(2)), isNeg: lonH == "W", limit: 180.0) {
                    return makeCanonicalCoordinatePoint(ident: "\(lhs)/\(rhs)", lat: lat, lon: lon)
                }
                if lhs.count == 4, rhs.count == 5,
                   lhs.allSatisfy(\.isASCII), lhs.allSatisfy(\.isNumber),
                   rhs.allSatisfy(\.isASCII), rhs.allSatisfy(\.isNumber),
                   let lat = parseDegMin(String(lhs.prefix(2)), String(lhs.suffix(2)), isNeg: false, limit: 90.0),
                   let lon = parseDegMin(String(rhs.prefix(3)), String(rhs.suffix(2)), isNeg: true, limit: 180.0) {
                    return makeCanonicalCoordinatePoint(ident: "\(lhs)/\(rhs)", lat: lat, lon: lon)
                }
            }
        }
        // ARINC 5-char oceanic forms (`5030N`, `50N30`, `5030E`, `50E30`, `5030S`, `5030W`, `50S30`, `50W30`).
        if chars.count == 5, let arinc = parseArinc5Coord(chars) {
            return makeCanonicalCoordinatePoint(ident: token, lat: arinc.lat, lon: arinc.lon)
        }
        // 7-char `DD[N|S]DDD[E|W]` (`40N074W`).
        if chars.count == 7,
           (chars[2] == "N" || chars[2] == "S"), (chars[6] == "E" || chars[6] == "W"),
           let lat = parseDegMin(String(chars[0...1]), "00", isNeg: chars[2] == "S", limit: 90.0),
           let lon = parseDegMin(String(chars[3...5]), "00", isNeg: chars[6] == "W", limit: 180.0) {
            return makeCanonicalCoordinatePoint(ident: token, lat: lat, lon: lon)
        }
        // 9-char `DDMM[N|S]DDD[E|W]` (`4030S074E`) or `DD[N|S]DDDMM[E|W]` (`40N07415E`).
        if chars.count == 9 {
            if (chars[4] == "N" || chars[4] == "S"), (chars[8] == "E" || chars[8] == "W"),
               let lat = parseDegMin(String(chars[0...1]), String(chars[2...3]), isNeg: chars[4] == "S", limit: 90.0),
               let lon = parseDegMin(String(chars[5...7]), "00", isNeg: chars[8] == "W", limit: 180.0) {
                return makeCanonicalCoordinatePoint(ident: token, lat: lat, lon: lon)
            }
            if (chars[2] == "N" || chars[2] == "S"), (chars[8] == "E" || chars[8] == "W"),
               let lat = parseDegMin(String(chars[0...1]), "00", isNeg: chars[2] == "S", limit: 90.0),
               let lon = parseDegMin(String(chars[3...5]), String(chars[6...7]), isNeg: chars[8] == "W", limit: 180.0) {
                return makeCanonicalCoordinatePoint(ident: token, lat: lat, lon: lon)
            }
        }
        // 11-char `DDMM[N|S]DDDMM[E|W]` (`4030N07415W`).
        if chars.count == 11,
           (chars[4] == "N" || chars[4] == "S"), (chars[10] == "E" || chars[10] == "W"),
           let lat = parseDegMin(String(chars[0...1]), String(chars[2...3]), isNeg: chars[4] == "S", limit: 90.0),
           let lon = parseDegMin(String(chars[5...7]), String(chars[8...9]), isNeg: chars[10] == "W", limit: 180.0) {
            return makeCanonicalCoordinatePoint(ident: token, lat: lat, lon: lon)
        }
        // 15-char DMS `DDMMSS[N|S]DDDMMSS[E|W]` (`403823N0734644W`).
        if chars.count == 15,
           (chars[6] == "N" || chars[6] == "S"), (chars[14] == "E" || chars[14] == "W"),
           let dLat = Double(String(chars[0...1])), let mLat = Double(String(chars[2...3])), let sLat = Double(String(chars[4...5])),
           let dLon = Double(String(chars[7...9])), let mLon = Double(String(chars[10...11])), let sLon = Double(String(chars[12...13])),
           String(chars[0...5]).allSatisfy(\.isNumber), String(chars[7...13]).allSatisfy(\.isNumber),
           mLat < 60.0, sLat < 60.0, mLon < 60.0, sLon < 60.0 {
            let lat = (dLat + mLat / 60.0 + sLat / 3600.0) * (chars[6] == "S" ? -1.0 : 1.0)
            let lon = (dLon + mLon / 60.0 + sLon / 3600.0) * (chars[14] == "W" ? -1.0 : 1.0)
            if (-90.0...90.0).contains(lat), (-180.0...180.0).contains(lon) {
                return makeCanonicalCoordinatePoint(ident: token, lat: lat, lon: lon)
            }
        }
        return nil
    }

    private static func parseArinc5Coord(_ chars: [Character]) -> (lat: Double, lon: Double)? {
        func twoDigits(_ a: Character, _ b: Character) -> Double? {
            guard a.isASCII, a.isNumber, b.isASCII, b.isNumber else { return nil }
            return Double(String([a, b]))
        }
        let letterAt2 = chars[2]
        let letterAt4 = chars[4]
        if ["N", "E", "S", "W"].contains(letterAt4),
           let latAbs = twoDigits(chars[0], chars[1]),
           let lonAbs = twoDigits(chars[2], chars[3]),
           latAbs <= 90.0, lonAbs <= 99.0 {
            let latSign: Double = (letterAt4 == "N" || letterAt4 == "E") ? 1.0 : -1.0
            let lonSign: Double = (letterAt4 == "E" || letterAt4 == "S") ? 1.0 : -1.0
            return (latAbs * latSign, lonAbs * lonSign)
        }
        if ["N", "E", "S", "W"].contains(letterAt2),
           let latAbs = twoDigits(chars[0], chars[1]),
           let lonRem = twoDigits(chars[3], chars[4]),
           latAbs <= 90.0, (100.0 + lonRem) <= 180.0 {
            let latSign: Double = (letterAt2 == "N" || letterAt2 == "E") ? 1.0 : -1.0
            let lonSign: Double = (letterAt2 == "E" || letterAt2 == "S") ? 1.0 : -1.0
            return (latAbs * latSign, (100.0 + lonRem) * lonSign)
        }
        return nil
    }

    private static func parseDegMin(_ degStr: String, _ minStr: String, isNeg: Bool, limit: Double) -> Double? {
        guard degStr.allSatisfy(\.isASCII), degStr.allSatisfy(\.isNumber),
              minStr.allSatisfy(\.isASCII), minStr.allSatisfy(\.isNumber),
              let deg = Double(degStr), let min = Double(minStr), min < 60.0 else {
            return nil
        }
        let val = (deg + min / 60.0) * (isNeg ? -1.0 : 1.0)
        return (-limit...limit).contains(val) ? val : nil
    }

    private static func makeCanonicalCoordinatePoint(ident: String, lat: Double, lon: Double) -> NavigationPoint {
        NavigationPoint(
            key: "coord:\(ident)",
            identifier: ident,
            kind: .coordinate,
            name: String(format: "%.4f, %.4f", lat, lon),
            region: "COORD",
            latitudeDeg: lat,
            longitudeDeg: lon,
            elevationDatumM: 0.0
        )
    }

    private static func parseSignedAngle(_ part: String, isLatitude: Bool) -> Double? {
        var body = part.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !body.isEmpty else { return nil }
        var sign = 1.0
        var sawHem = false
        let hemSign: (Character) -> Double? = { ch in
            switch (isLatitude, ch) {
            case (true, "N"): 1.0
            case (true, "S"): -1.0
            case (false, "E"): 1.0
            case (false, "W"): -1.0
            default: nil
            }
        }
        if let first = body.first, let h = hemSign(first) {
            sign = h
            body.removeFirst()
            sawHem = true
        } else if let last = body.last, let h = hemSign(last) {
            sign = h
            body.removeLast()
            sawHem = true
        }
        body = body.trimmingCharacters(in: .whitespaces)
        // Support `3851` (`DDMM`) or `07702` (`DDDMM`) when hemisphere letter was stripped.
        if !body.contains("."), !body.hasPrefix("-"), !body.hasPrefix("+"), !body.contains("°"),
           !body.contains(" ") {
            if isLatitude, body.count == 4,
               let deg = Double(body.prefix(2)),
               let min = Double(body.suffix(2)),
               min < 60.0 {
                let val = (deg + min / 60.0) * sign
                return (-90.0...90.0).contains(val) ? val : nil
            }
            if !isLatitude, body.count == 5,
               let deg = Double(body.prefix(3)),
               let min = Double(body.suffix(2)),
               min < 60.0 {
                let val = (deg + min / 60.0) * sign
                return (-180.0...180.0).contains(val) ? val : nil
            }
        }
        let cleaned = body
            .replacingOccurrences(of: "°", with: " ")
            .replacingOccurrences(of: "'", with: " ")
            .replacingOccurrences(of: "\"", with: " ")
        let nums = cleaned.split(whereSeparator: { $0.isWhitespace }).compactMap { Double($0) }
        guard !nums.isEmpty, nums.count <= 3, nums.allSatisfy(\.isFinite) else { return nil }
        if nums.count >= 2 && !sawHem && !body.hasPrefix("-") && !part.contains("°") {
            return nil
        }
        let localSign = (nums[0] < 0.0 && !sawHem) ? -1.0 : sign
        let minVal = nums.count > 1 ? nums[1] : 0.0
        let secVal = nums.count > 2 ? nums[2] : 0.0
        guard minVal >= 0.0 && minVal < 60.0 && secVal >= 0.0 && secVal < 60.0 else { return nil }
        let val = (abs(nums[0]) + minVal / 60.0 + secVal / 3600.0) * localSign
        let limit = isLatitude ? 90.0 : 180.0
        return (-limit...limit).contains(val) ? val : nil
    }

    public static func makeCoordinatePoint(
        lat: Double,
        lon: Double,
        elevationDatumM: Double = 0.0
    ) -> NavigationPoint {
        let ns = lat >= 0.0 ? "N" : "S"
        let ew = lon >= 0.0 ? "E" : "W"
        let ident = String(format: "%.2f%@/%.2f%@", abs(lat), ns, abs(lon), ew)
        let name = String(format: "Coordinate %.4f°, %.4f°", lat, lon)
        return NavigationPoint(
            key: String(format: "gps:%.5f,%.5f", lat, lon),
            identifier: ident,
            kind: .coordinate,
            name: name,
            region: "GPS",
            latitudeDeg: lat,
            longitudeDeg: lon,
            elevationDatumM: elevationDatumM
        )
    }
}

/// Memory-mapped binary reader (`SIMWPT01`) over 85,000+ FAA NASR airports, VOR/VORTAC/NDB navaids, and RNAV/VFR fixes,
/// plus fallback fixtures for headless unit tests and planetary gazetteers for Moon and Mars.
public final class NavigationDatabaseIndex: Sendable {
    public static let shared = NavigationDatabaseIndex()

    let mappedData: Data?
    let recordCount: Int
    let tableOffset: Int = 16
    let recordStride: Int
    let poolOffset: Int

    public init(bundleUrl: URL? = nil) {
        let resolvedUrl = bundleUrl ?? Self.locatePackUrl()
        if let url = resolvedUrl,
           let data = try? Data(contentsOf: url, options: .mappedIfSafe),
           data.count >= 16,
           let magic = String(data: data.subdata(in: 0..<8), encoding: .ascii) {
            let version = Self.readUInt32LE(data, at: 8)
            let count = Int(Self.readUInt32LE(data, at: 12))
            let stride: Int? = switch (magic, version) {
            case ("SIMWPT01", 1): 24
            case ("SIMWPT02", 2): 32
            default: nil
            }
            if let stride, count > 0 {
                let expectedPool = 16 + count * stride
                if expectedPool <= data.count {
                    self.mappedData = data
                    self.recordCount = count
                    self.recordStride = stride
                    self.poolOffset = expectedPool
                    return
                }
            }
        }
        self.mappedData = nil
        self.recordCount = 0
        self.recordStride = 24
        self.poolOffset = 16
    }

    private static func locatePackUrl() -> URL? {
        if let bundled = Bundle.main.url(forResource: "nasr_waypoints", withExtension: "bin") {
            return bundled
        }
        let devCandidate = AeroDataPackStore.repoStagedResourcesDirectory
            .appendingPathComponent("nasr_waypoints.bin")
        if FileManager.default.fileExists(atPath: devCandidate.path) {
            return devCandidate
        }
        return nil
    }

    /// Searches navigation points matching `rawQuery` on `primaryBody`, ranked by exact identifier match and proximity.
    public func search(
        query rawQuery: String,
        primaryBody: PrimaryCelestialBody,
        allowEarthDatabase: Bool = true,
        nearLatDeg: Double?,
        nearLonDeg: Double?,
        radiusMeters: Double,
        airportLookup: (String) -> ResolvedAirport?,
        limit: Int = 24
    ) -> [NavigationPoint] {
        guard let normalized = RouteAsciiInput.normalized(rawQuery) else { return [] }
        let query = normalized.trimmingCharacters(in: .whitespaces)
        guard !query.isEmpty else { return [] }

        var candidates: [NavigationPoint] = []
        var seenKeys: Set<String> = []
        let appendUnique = { (pt: NavigationPoint) in
            if seenKeys.insert(pt.key).inserted {
                candidates.append(pt)
            }
        }

        if let coordPt = RouteAsciiInput.parseCoordinate(query) {
            appendUnique(coordPt)
        } else if primaryBody == .earth, allowEarthDatabase {
            if let xrad = resolveFallbackCrossingRadials(query, airportLookup: airportLookup) {
                appendUnique(xrad)
            } else if let frd = resolveFallbackFrd(query, radiusMeters: radiusMeters, airportLookup: airportLookup) {
                appendUnique(frd)
            }
        }

        // Saved custom User Waypoints on the active primary body (`ForeFlight` User Waypoints parity).
        for usr in UserWaypointStore.shared.waypoints(for: primaryBody)
            where usr.identifier.hasPrefix(query) || usr.name.uppercased().contains(query) {
            appendUnique(usr.asNavigationPoint)
        }

        switch primaryBody {
        case .moon:
            for pt in Self.lunarGazetteer where pt.identifier.hasPrefix(query) || pt.name.uppercased().contains(query) {
                appendUnique(pt)
            }
        case .mars:
            for pt in Self.martianGazetteer where pt.identifier.hasPrefix(query) || pt.name.uppercased().contains(query) {
                appendUnique(pt)
            }
        case .earth:
            guard allowEarthDatabase else { break }
            // 1. Check `AirportDatabase::builtin()` for exact ICAO/FAA/IATA match (includes surveyed runways & global ICAO).
            if let apt = airportLookup(query) {
                appendUnique(
                    NavigationPoint(
                        key: "apt:\(apt.code)",
                        identifier: apt.code,
                        kind: .airport,
                        name: apt.municipality.isEmpty ? apt.name : "\(apt.name) · \(apt.municipality)",
                        region: "",
                        latitudeDeg: apt.latitudeDeg,
                        longitudeDeg: apt.longitudeDeg,
                        elevationDatumM: apt.elevationDatumM,
                        runways: apt.runways
                    )
                )
            }

            // 2. Binary-search `SIMWPT01` (`nasr_waypoints.bin`) across Airports, VORs, NDBs, and Fixes.
            if mappedData != nil, recordCount > 0 {
                for pt in searchBinaryPrefix(query, maxScan: 180, airportLookup: airportLookup) {
                    appendUnique(pt)
                }
                if query.count == 3 {
                    for pt in searchBinaryPrefix("K" + query, maxScan: 12, airportLookup: airportLookup) {
                        appendUnique(pt)
                    }
                }
            } else {
                for pt in Self.fallbackEarthPoints where pt.identifier.hasPrefix(query) {
                    appendUnique(pt)
                }
            }
        }

        return Self.sortSearchCandidates(
            candidates,
            query: query,
            nearLatDeg: nearLatDeg,
            nearLonDeg: nearLonDeg,
            radiusMeters: radiusMeters
        ).prefix(max(limit, 1)).map { $0 }
    }

    /// Ranks navigation search candidates across explicit match tiers (coordinates, exact ID,
    /// `K`+3-letter US ICAO exact, prefix, then name fallback) using viewport-aware effective-distance
    /// weighting matching Rust `flightdeck-map` (no cross-country airport domination).
    public static func sortSearchCandidates(
        _ candidates: [NavigationPoint],
        query rawQuery: String,
        nearLatDeg: Double?,
        nearLonDeg: Double?,
        radiusMeters: Double,
        viewportBbox: (minLat: Double, minLon: Double, maxLat: Double, maxLon: Double)? = nil
    ) -> [NavigationPoint] {
        let query = (RouteAsciiInput.normalized(rawQuery) ?? rawQuery)
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .uppercased()

        func matchTier(_ pt: NavigationPoint) -> Int {
            if pt.kind == .coordinate { return 0 }
            if pt.identifier == query { return 1 }
            if query.count == 3, pt.kind == .airport, pt.identifier == "K" + query { return 2 }
            if pt.identifier.hasPrefix(query) { return 3 }
            return 4
        }

        func kindDistanceWeight(_ pt: NavigationPoint) -> (weight: Double, biasNm: Double) {
            switch pt.kind {
            case .airport: (1.0, 0.0)
            case .vortac, .vorDme, .vor, .tacan, .ndb: (1.15, 8.0)
            case .fix, .vfrWaypoint, .planetarySite, .coordinate: (1.35, 15.0)
            }
        }

        func effectiveDistanceNm(_ pt: NavigationPoint, tier: Int, refLat: Double, refLon: Double) -> Double {
            let distNm = RouteLegMetrics.between(
                lat1Deg: refLat,
                lon1Deg: refLon,
                lat2Deg: pt.latitudeDeg,
                lon2Deg: pt.longitudeDeg,
                radiusMeters: radiusMeters
            ).distanceMeters / 1_852.0
            if tier <= 2 {
                return distNm + Double(pt.kind.prominenceRank) * 0.05
            }
            let (weight, biasNm) = kindDistanceWeight(pt)
            let insideViewport = viewportBbox.map { bb in
                pt.latitudeDeg >= bb.minLat && pt.latitudeDeg <= bb.maxLat
                    && pt.longitudeDeg >= bb.minLon && pt.longitudeDeg <= bb.maxLon
            } ?? false
            let vpMult = insideViewport ? 0.7 : 1.0
            return (distNm * weight + biasNm) * vpMult
        }

        return candidates.sorted { a, b in
            let tierA = matchTier(a)
            let tierB = matchTier(b)
            if tierA != tierB { return tierA < tierB }

            if let refLat = nearLatDeg, let refLon = nearLonDeg {
                let effA = effectiveDistanceNm(a, tier: tierA, refLat: refLat, refLon: refLon)
                let effB = effectiveDistanceNm(b, tier: tierB, refLat: refLat, refLon: refLon)
                if effA != effB { return effA < effB }
            }
            if a.kind.prominenceRank != b.kind.prominenceRank {
                return a.kind.prominenceRank < b.kind.prominenceRank
            }
            return a.identifier < b.identifier
        }
    }

    private func searchBinaryPrefix(
        _ prefix: String,
        maxScan: Int,
        airportLookup: (String) -> ResolvedAirport?
    ) -> [NavigationPoint] {
        guard let data = mappedData, recordCount > 0, !prefix.isEmpty else { return [] }
        let prefixBytes = Array(prefix.utf8.prefix(8))

        // Lower-bound binary search on 8-byte NUL-padded ASCII identifier.
        var lo = 0
        var hi = recordCount
        while lo < hi {
            let mid = lo + (hi - lo) / 2
            if compareIdentToPrefixKey(data: data, index: mid, key: prefixBytes) < 0 {
                lo = mid + 1
            } else {
                hi = mid
            }
        }

        var results: [NavigationPoint] = []
        let end = min(recordCount, lo + maxScan)
        var idx = lo
        while idx < end {
            guard let ident = readIdent(data: data, index: idx) else { break }
            if !ident.hasPrefix(prefix) { break }
            if let point = decodeRecord(data: data, index: idx, ident: ident, airportLookup: airportLookup) {
                results.append(point)
            }
            idx += 1
        }
        return results
    }

    private func compareIdentToPrefixKey(data: Data, index: Int, key: [UInt8]) -> Int {
        let base = tableOffset + index * recordStride
        for i in 0..<8 {
            let recByte = data[base + i]
            let keyByte: UInt8 = i < key.count ? key[i] : 0
            if recByte != keyByte {
                return Int(recByte) - Int(keyByte)
            }
        }
        return 0
    }

    func readIdent(data: Data, index: Int) -> String? {
        let base = tableOffset + index * recordStride
        var bytes: [UInt8] = []
        bytes.reserveCapacity(8)
        for i in 0..<8 {
            let b = data[base + i]
            if b == 0 { break }
            bytes.append(b)
        }
        return String(bytes: bytes, encoding: .ascii)
    }

    func decodeRecord(
        data: Data,
        index: Int,
        ident: String,
        airportLookup: (String) -> ResolvedAirport?
    ) -> NavigationPoint? {
        let base = tableOffset + index * recordStride
        let kindCode = data[base + 8]
        guard let kind = WaypointKind(packCode: kindCode) else { return nil }
        let nameLen = Int(data[base + 9])
        var stateBytes: [UInt8] = []
        if data[base + 10] != 0 { stateBytes.append(data[base + 10]) }
        if data[base + 11] != 0 { stateBytes.append(data[base + 11]) }
        let state = String(bytes: stateBytes, encoding: .ascii) ?? ""

        let latE6 = Self.readInt32LE(data, at: base + 12)
        let lonE6 = Self.readInt32LE(data, at: base + 16)
        let latDeg = Double(latE6) / 1_000_000.0
        let lonDeg = Double(lonE6) / 1_000_000.0
        let strOff = Int(Self.readUInt32LE(data, at: base + 20))
        let name: String
        if nameLen > 0, poolOffset + strOff + nameLen <= data.count {
            let sub = data.subdata(in: (poolOffset + strOff)..<(poolOffset + strOff + nameLen))
            name = String(data: sub, encoding: .ascii) ?? ident
        } else {
            name = ident
        }

        if kind == .airport, let apt = airportLookup(ident), apt.code == ident {
            return NavigationPoint(
                key: "apt:\(apt.code)",
                identifier: apt.code,
                kind: .airport,
                name: apt.municipality.isEmpty ? apt.name : "\(apt.name) · \(apt.municipality)",
                region: state,
                latitudeDeg: apt.latitudeDeg,
                longitudeDeg: apt.longitudeDeg,
                elevationDatumM: apt.elevationDatumM,
                runways: apt.runways
            )
        }

        return NavigationPoint(
            key: "\(kind.rawValue):\(ident):\(state):\(latE6):\(lonE6)",
            identifier: ident,
            kind: kind,
            name: name,
            region: state,
            latitudeDeg: latDeg,
            longitudeDeg: lonDeg
        )
    }

    static func readUInt32LE(_ data: Data, at offset: Int) -> UInt32 {
        UInt32(data[offset])
            | (UInt32(data[offset + 1]) << 8)
            | (UInt32(data[offset + 2]) << 16)
            | (UInt32(data[offset + 3]) << 24)
    }

    static func readInt32LE(_ data: Data, at offset: Int) -> Int32 {
        Int32(bitPattern: readUInt32LE(data, at: offset))
    }

    // MARK: - Headless Fallback & Planetary Gazetteers

    static let fallbackEarthPoints: [NavigationPoint] = [
        NavigationPoint(
            key: "vor_dme:JFK:NY", identifier: "JFK", kind: .vorDme,
            name: "Kennedy (115.90 MHz)", region: "NY", latitudeDeg: 40.63288, longitudeDeg: -73.77139
        ),
        NavigationPoint(
            key: "vor_dme:DPK:NY", identifier: "DPK", kind: .vorDme,
            name: "Deer Park (117.70 MHz)", region: "NY", latitudeDeg: 40.79175, longitudeDeg: -73.30364
        ),
        NavigationPoint(
            key: "vor_dme:SBJ:NJ", identifier: "SBJ", kind: .vorDme,
            name: "Solberg (112.90 MHz)", region: "NJ", latitudeDeg: 40.58304, longitudeDeg: -74.74180
        ),
        NavigationPoint(
            key: "vortac:VUZ:AL", identifier: "VUZ", kind: .vortac,
            name: "Vulcan (114.40 MHz)", region: "AL", latitudeDeg: 33.67019, longitudeDeg: -86.89983
        ),
        NavigationPoint(
            key: "vortac:RMG:GA", identifier: "RMG", kind: .vortac,
            name: "Rome (115.40 MHz)", region: "GA", latitudeDeg: 34.16256, longitudeDeg: -85.11939
        ),
        NavigationPoint(
            key: "vor_dme:AML:VA", identifier: "AML", kind: .vorDme,
            name: "Armel (113.50 MHz)", region: "VA", latitudeDeg: 38.93459, longitudeDeg: -77.46670
        ),
        NavigationPoint(
            key: "fix:CUTOP:MD", identifier: "CUTOP", kind: .fix,
            name: "ZDC Center", region: "MD", latitudeDeg: 39.15583, longitudeDeg: -76.98972
        ),
        NavigationPoint(
            key: "vortac:MSL:AL", identifier: "MSL", kind: .vortac,
            name: "Muscle Shoals (116.50 MHz)", region: "AL", latitudeDeg: 34.70686, longitudeDeg: -87.49158
        ),
        NavigationPoint(
            key: "fix:CABAS:AL", identifier: "CABAS", kind: .fix,
            name: "ZME Center", region: "AL", latitudeDeg: 34.62958, longitudeDeg: -87.30364
        ),
        NavigationPoint(
            key: "fix:HABJE:AL", identifier: "HABJE", kind: .fix,
            name: "ZME Center", region: "AL", latitudeDeg: 34.48222, longitudeDeg: -87.42111
        ),
        NavigationPoint(
            key: "ndb:GTN:DC", identifier: "GTN", kind: .ndb,
            name: "Georgetown (323 kHz)", region: "DC", latitudeDeg: 38.92194, longitudeDeg: -77.07250
        ),
    ]

    static let lunarGazetteer: [NavigationPoint] = [
        NavigationPoint(
            key: "site:APOLLO11", identifier: "APOLLO11", kind: .planetarySite,
            name: "Mare Tranquillitatis Statio", region: "MOON", latitudeDeg: 0.6741, longitudeDeg: 23.4730
        ),
        NavigationPoint(
            key: "site:TYCHO", identifier: "TYCHO", kind: .planetarySite,
            name: "Tycho Central Peak", region: "MOON", latitudeDeg: -43.31, longitudeDeg: -11.36
        ),
        NavigationPoint(
            key: "site:SHACKLETON", identifier: "SHACKLETON", kind: .planetarySite,
            name: "Shackleton South Rim", region: "MOON", latitudeDeg: -89.54, longitudeDeg: 0.0
        ),
        NavigationPoint(
            key: "site:COPERNICUS", identifier: "COPERNICUS", kind: .planetarySite,
            name: "Copernicus Crater Floor", region: "MOON", latitudeDeg: 9.62, longitudeDeg: -20.08
        ),
    ]

    static let martianGazetteer: [NavigationPoint] = [
        NavigationPoint(
            key: "site:JEZERO", identifier: "JEZERO", kind: .planetarySite,
            name: "Jezero Delta Octavia E. Butler", region: "MARS", latitudeDeg: 18.4447, longitudeDeg: 77.4508
        ),
        NavigationPoint(
            key: "site:OLYMPUS", identifier: "OLYMPUS", kind: .planetarySite,
            name: "Olympus Mons Caldera", region: "MARS", latitudeDeg: 18.65, longitudeDeg: -133.80
        ),
        NavigationPoint(
            key: "site:GALE", identifier: "GALE", kind: .planetarySite,
            name: "Gale Crater Aeolis Mons", region: "MARS", latitudeDeg: -5.40, longitudeDeg: 137.80
        ),
        NavigationPoint(
            key: "site:VALLES", identifier: "VALLES", kind: .planetarySite,
            name: "Valles Marineris Melas Chasma", region: "MARS", latitudeDeg: -10.30, longitudeDeg: -72.80
        ),
    ]
}
