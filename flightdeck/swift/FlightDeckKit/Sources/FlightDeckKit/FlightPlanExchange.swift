import Foundation

/// Summary returned when importing an external **ForeFlight** or **Garmin** flight plan
/// (`.fpl` XML v1, `.gpx` `<rte>`/`<wpt>` route, `foreflightmobile://` / `garminpilot://` URL,
/// Garmin Connext `FPN/RI` string, or ICAO text route).
public struct ExternalFlightPlanImportResult: Equatable, Sendable {
    public let succeeded: Bool
    public let formatLabel: String
    public let routeName: String
    public let waypointCount: Int
    public let unresolvedTokens: [String]
    /// Which points of a procedure in the text have no position, in words.
    public let missingPointsNote: String?
    public let message: String

    /// Whether every part of the text became a part of the route.
    public var isComplete: Bool { succeeded && unresolvedTokens.isEmpty && missingPointsNote == nil }

    /// Which parts have no position, in words. Empty when there are none.
    public var unresolvedNote: String {
        [FlightPlanRustBridge.describeUnresolved(unresolvedTokens), missingPointsNote ?? ""]
            .filter { !$0.isEmpty }.joined(separator: " ")
    }

    public init(
        succeeded: Bool,
        formatLabel: String,
        routeName: String,
        waypointCount: Int,
        unresolvedTokens: [String] = [],
        missingPointsNote: String? = nil,
        message: String
    ) {
        self.succeeded = succeeded
        self.formatLabel = formatLabel
        self.routeName = routeName
        self.waypointCount = waypointCount
        self.unresolvedTokens = unresolvedTokens
        self.missingPointsNote = missingPointsNote
        self.message = message
    }
}

/// Stateless parser & serializer for **Garmin FlightPlan v1 XML (`.fpl`)**, **ForeFlight / Garmin GPX routes**,
/// **ForeFlight / Garmin URL schemes**, **Garmin Connext `FPN/RI` strings**, and **ICAO text routes**.
public enum FlightPlanExchange {
    /// Returns `true` when `data` is a GPX route/waypoint flight plan (`<rtept>` or `<wpt>` without `<trkpt>`),
    /// distinguishing editable flight plans from recorded `<trkpt>` flight track logs.
    public static func isGpxFlightPlanRoute(_ data: Data) -> Bool {
        guard let prefix = String(data: data.prefix(65_536), encoding: .utf8)?.lowercased() else {
            return false
        }
        guard prefix.contains("<gpx") else { return false }
        if prefix.contains("<trkpt") {
            return false
        }
        return prefix.contains("<rtept") || prefix.contains("<wpt")
    }

    /// Returns `true` when `data` looks like a Garmin / ForeFlight `.fpl` XML flight plan.
    public static func isGarminFplXml(_ data: Data) -> Bool {
        guard let prefix = String(data: data.prefix(8_192), encoding: .utf8)?.lowercased() else {
            return false
        }
        return prefix.contains("<flight-plan") || prefix.contains("garmin.com/xmlschemas/flightplan")
    }

    /// Parses a Garmin / ForeFlight `.fpl` v1 XML document via Rust `icao-fpl`.
    public static func parseGarminFplXml(_ data: Data) -> (routeName: String, waypoints: [ExchangeWaypointDto])? {
        guard isGarminFplXml(data), let parsed = try? FplBridge.importExchange(data: data),
              let wps = parsed.explicitWaypoints, !wps.isEmpty else {
            return nil
        }
        return (parsed.routeName, wps)
    }

    /// Parses a ForeFlight / Garmin GPX `<rte><rtept>` (or `<wpt>`) route document via Rust `icao-fpl`.
    public static func parseGpxRoute(_ data: Data) -> (routeName: String, waypoints: [ExchangeWaypointDto])? {
        guard isGpxFlightPlanRoute(data), let parsed = try? FplBridge.importExchange(data: data),
              let wps = parsed.explicitWaypoints, !wps.isEmpty else {
            return nil
        }
        return (parsed.routeName, wps)
    }

    /// Parses a ForeFlight URL, Garmin Pilot URL, `sokolyefb://fpl`, Garmin Connext `FPN/RI:...`, or ICAO route via Rust `icao-fpl`.
    public static func parseRouteStringOrUrl(_ raw: String) -> ParsedExchangeRouteDto? {
        raw.data(using: .utf8).flatMap { try? FplBridge.importExchange(data: $0) }
    }

    /// Exports ordered `FlightPlanWaypoint`s into a Garmin / ForeFlight `.fpl` v1 XML document via Rust `icao-fpl`.
    public static func exportGarminFplXml(waypoints: [FlightPlanWaypoint], routeName: String? = nil) -> Data? {
        guard !waypoints.isEmpty else { return nil }
        let createdUtc = ISO8601DateFormatter().string(from: Date())
        let dtos = waypoints.map { wp in
            let gType: String = switch wp.kind {
            case .airport: "AIRPORT"
            case .vor, .vortac, .vorDme, .tacan: "VOR"
            case .ndb: "NDB"
            case .fix: "INT"
            case .vfrWaypoint: "INT-VRP"
            case .coordinate, .planetarySite: "USER WPT"
            }
            let alt = wp.effectiveAltitudeDisplayTag
            let turn = wp.turnBadgeText
            return ExportWaypointDto(
                ident: wp.ident,
                garminType: gType,
                region: wp.region,
                name: wp.name,
                latitudeDeg: wp.latitudeDeg,
                longitudeDeg: wp.longitudeDeg,
                altitudeDatumM: wp.altitudeDatumM,
                altitudeLabel: alt.isEmpty ? nil : alt,
                turnBadge: turn.isEmpty ? nil : turn
            )
        }
        return try? FplBridge.exportFplXml(waypoints: dtos, routeName: routeName, createdIsoUtc: createdUtc)
    }

    /// Builds a `foreflightmobile://maps/search?q=...` deep link from ordered waypoints.
    public static func foreFlightLaunchURL(
        waypoints: [FlightPlanWaypoint],
        cruiseKtas: Double? = nil,
        cruiseAltitudeFt: Int? = nil
    ) -> URL? {
        guard !waypoints.isEmpty else { return nil }
        var tokens: [String] = waypoints.compactMap { wp in
            if wp.kind == .coordinate || wp.kind == .planetarySite {
                return String(format: "%.4f/%.4f", wp.latitudeDeg, wp.longitudeDeg)
            }
            let cleaned = wp.ident
                .trimmingCharacters(in: .whitespacesAndNewlines)
                .uppercased()
                .filter { $0.isLetter || $0.isNumber }
            if cleaned.isEmpty || wp.ident.contains("/") {
                return String(format: "%.4f/%.4f", wp.latitudeDeg, wp.longitudeDeg)
            }
            return cleaned
        }
        guard !tokens.isEmpty else { return nil }
        if let ktas = cruiseKtas, ktas.isFinite, ktas >= 25.0 {
            tokens.append("\(Int(ktas.rounded()))kts")
        }
        if let altFt = cruiseAltitudeFt, altFt >= 500 {
            tokens.append("\(altFt)ft")
        }
        var comps = URLComponents()
        comps.scheme = "foreflightmobile"
        comps.host = "maps"
        comps.path = "/search"
        let encodedQuery = tokens
            .map { $0.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? $0 }
            .joined(separator: "+")
        guard !encodedQuery.isEmpty else { return nil }
        let urlString = "foreflightmobile://maps/search?q=\(encodedQuery)"
        if let url = URL(string: urlString) {
            return url
        }
        comps.queryItems = [URLQueryItem(name: "q", value: tokens.joined(separator: " "))]
        return comps.url
    }
}

// MARK: - `FlightDeckController` ForeFlight & Garmin Import / Export API

extension FlightDeckController {
    /// Imports a ForeFlight or Garmin `.fpl` XML file, `.gpx` route file, `foreflightmobile://` / `garminpilot://` URL,
    /// or security-scoped file URL into the active `FlightDeckController` flight plan.
    @discardableResult
    public func importExternalFlightPlan(from url: URL) -> ExternalFlightPlanImportResult {
        if let scheme = url.scheme?.lowercased(), !scheme.isEmpty, scheme != "file" {
            return importExternalFlightPlan(textOrUrlString: url.absoluteString)
        }
        let scoped = url.startAccessingSecurityScopedResource()
        defer {
            if scoped {
                url.stopAccessingSecurityScopedResource()
            }
        }
        guard let data = try? Data(contentsOf: url) else {
            return ExternalFlightPlanImportResult(
                succeeded: false,
                formatLabel: "File",
                routeName: "",
                waypointCount: 0,
                message: "Unable to read \(url.lastPathComponent)"
            )
        }
        return importExternalFlightPlan(data: data, sourceName: url.lastPathComponent)
    }

    /// Imports raw `.fpl` XML, `.gpx` route XML, or UTF-8 route text bytes into `flightPlanWaypoints`.
    @discardableResult
    public func importExternalFlightPlan(data: Data, sourceName: String = "Flight Plan") -> ExternalFlightPlanImportResult {
        if FlightPlanExchange.isGarminFplXml(data), let parsed = FlightPlanExchange.parseGarminFplXml(data) {
            return importReading(
                readRoute(.listed(parsed.waypoints)),
                formatLabel: "Flight plan file (.fpl)",
                routeName: parsed.routeName.isEmpty ? sourceName : parsed.routeName
            )
        }
        if FlightPlanExchange.isGpxFlightPlanRoute(data), let parsed = FlightPlanExchange.parseGpxRoute(data) {
            return importReading(
                readRoute(.listed(parsed.waypoints)),
                formatLabel: "GPX Flight Plan",
                routeName: parsed.routeName.isEmpty ? sourceName : parsed.routeName
            )
        }
        if let text = String(data: data, encoding: .utf8) {
            return importExternalFlightPlan(textOrUrlString: text)
        }
        return ExternalFlightPlanImportResult(
            succeeded: false,
            formatLabel: "Unknown",
            routeName: "",
            waypointCount: 0,
            message: "Unrecognized flight plan format in \(sourceName)"
        )
    }

    /// Imports a ForeFlight/Garmin URL (`foreflightmobile://`, `garminpilot://`), Connext `FPN/RI` string,
    /// pasted `.fpl` XML, or space/dot-separated ICAO route (`KEWR DCT SBJ V3 MXE N51`).
    @discardableResult
    public func importExternalFlightPlan(textOrUrlString: String) -> ExternalFlightPlanImportResult {
        guard let parsed = FlightPlanExchange.parseRouteStringOrUrl(textOrUrlString) else {
            return ExternalFlightPlanImportResult(
                succeeded: false,
                formatLabel: "Text",
                routeName: "",
                waypointCount: 0,
                message: "No valid waypoints found"
            )
        }
        if let explicit = parsed.explicitWaypoints {
            return importReading(readRoute(.listed(explicit)), formatLabel: parsed.formatLabel, routeName: "")
        }
        return importReading(
            readRoute(.pasted(parsed.tokens)), formatLabel: parsed.formatLabel, routeName: "",
            flight: parsed.flight, flightNote: parsed.flightNote ?? ""
        )
    }

    /// Makes the route that was read the active one. Its words without a point stay in the route text.
    private func importReading(
        _ reading: RouteReading, formatLabel: String, routeName: String,
        flight: ImportedFlight? = nil, flightNote: String = ""
    ) -> ExternalFlightPlanImportResult {
        let missing = FlightPlanRustBridge.describeUnresolved(reading.unresolved)
        guard !reading.waypoints.isEmpty else {
            return ExternalFlightPlanImportResult(
                succeeded: false,
                formatLabel: formatLabel,
                routeName: routeName,
                waypointCount: 0,
                unresolvedTokens: reading.unresolved,
                message: missing
            )
        }
        let before = authoritativePlanRecord?.plan
        replaceFlightPlanWaypoints(reading.waypoints, unread: reading.unread)
        noteOpenedRoute()
        if let flight, !flightNote.isEmpty { takeImportedFlight(flight, plannedBefore: before) }
        let summary = flightPlanRouteSummary
        let imported = "Imported \(reading.waypoints.count) wpts (\(summary)) via \(formatLabel)"
        let more = [flightNote, missing, reading.missingPointsNote ?? ""].filter { !$0.isEmpty }
        let message = more.isEmpty ? imported : "\(imported). \(more.joined(separator: " "))"
        panelSyncNote = message
        return ExternalFlightPlanImportResult(
            succeeded: true,
            formatLabel: formatLabel,
            routeName: routeName.isEmpty ? summary : routeName,
            waypointCount: reading.waypoints.count,
            unresolvedTokens: reading.unresolved,
            missingPointsNote: reading.missingPointsNote,
            message: message
        )
    }

    /// Sends a route that was just imported to the panel. A route with a part that has no position is
    /// not sent, because the panel would fly past that part without a word.
    @discardableResult
    public func sendImportedPlanToPanel(_ result: ExternalFlightPlanImportResult) -> [[UInt8]] {
        guard result.isComplete else { return [] }
        return sendPlanToPanel(mode: .enrouteFixesOnly)
    }

    /// Exports the active route to a temporary `.fpl` file URL suitable for `ShareLink` / AirDrop to ForeFlight or Garmin Pilot.
    public func exportGarminFplTemporaryFile() -> URL? {
        guard let xmlData = FlightPlanExchange.exportGarminFplXml(waypoints: flightPlanWaypoints) else {
            return nil
        }
        let first = flightPlanWaypoints.first?.ident ?? "ROUTE"
        let last = flightPlanWaypoints.last?.ident ?? "FPL"
        let safeName = "\(first)-\(last).fpl"
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: ":", with: "_")
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(safeName)
        try? xmlData.write(to: url, options: .atomic)
        return url
    }
}
