import Foundation
import flightdeck_ffiFFI

public enum FplBridgeError: Error, LocalizedError, Sendable, Equatable {
    case rust(code: String, message: String)
    case encoding(String)
    case decoding(String)

    public var errorDescription: String? {
        switch self {
        case let .rust(_, message):
            return message
        case let .encoding(msg), let .decoding(msg):
            return msg
        }
    }
}

public struct PlanValidationResult: Codable, Sendable, Equatable {
    public var issues: [ValidationIssue]
    public var encoded10a: String
    public var encoded10b: String
    public var encodedField18: String
}

/// One parsed ICAO Doc 4444 Item 15 route token returned by `FplBridge.parseIcaoRoute(_:)`.
public indirect enum ParsedIcaoRouteToken: Decodable, Sendable, Equatable {
    case direct
    case identifier(String)
    case latLonDegMin(canonical: String)
    case latLonOptMin(raw: String)
    case latLonDms(raw: String)
    case frd(String)
    case crossingRadials(fix1: String, radial1: UInt16, fix2: String, radial2: UInt16, separator: String)
    case airway(String)
    case mtr(String)
    case speedLevelChange(point: ParsedIcaoRouteToken, speed: CruisingSpeed, level: CruisingLevel)
    case cruiseClimb(point: ParsedIcaoRouteToken, speed: CruisingSpeed, lowerLevel: CruisingLevel, upperLevel: CruisingLevel?)
    case flightRuleChange(String)
    case stay(index: UInt8, durationHhmm: String)
    /// The route is cut off at the point before.
    case truncated

    private struct CanonicalValue: Decodable { let canonical: String }
    private struct RawValue: Decodable { let raw: String }
    private struct CrossingValue: Decodable {
        let fix1: String
        let radial1: UInt16
        let fix2: String
        let radial2: UInt16
        let separator: String
    }
    private struct SpeedLevelValue: Decodable {
        let point: ParsedIcaoRouteToken
        let speed: CruisingSpeed
        let level: CruisingLevel
    }
    private struct CruiseClimbValue: Decodable {
        let point: ParsedIcaoRouteToken
        let speed: CruisingSpeed
        let lower_level: CruisingLevel
        let upper_level: CruisingLevel?
    }
    private struct StayValue: Decodable {
        let index: UInt8
        let duration_hhmm: String
    }

    private enum CodingKeys: String, CodingKey { case kind, value }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "direct":
            self = .direct
        case "identifier":
            self = .identifier(try c.decode(String.self, forKey: .value))
        case "lat_lon_deg_min":
            let v = try c.decode(CanonicalValue.self, forKey: .value)
            self = .latLonDegMin(canonical: v.canonical)
        case "lat_lon_opt_min":
            let v = try c.decode(RawValue.self, forKey: .value)
            self = .latLonOptMin(raw: v.raw)
        case "lat_lon_dms":
            let v = try c.decode(RawValue.self, forKey: .value)
            self = .latLonDms(raw: v.raw)
        case "frd":
            self = .frd(try c.decode(String.self, forKey: .value))
        case "crossing_radials":
            let v = try c.decode(CrossingValue.self, forKey: .value)
            self = .crossingRadials(fix1: v.fix1, radial1: v.radial1, fix2: v.fix2, radial2: v.radial2, separator: v.separator)
        case "airway":
            self = .airway(try c.decode(String.self, forKey: .value))
        case "mtr":
            self = .mtr(try c.decode(String.self, forKey: .value))
        case "speed_level_change":
            let v = try c.decode(SpeedLevelValue.self, forKey: .value)
            self = .speedLevelChange(point: v.point, speed: v.speed, level: v.level)
        case "cruise_climb":
            let v = try c.decode(CruiseClimbValue.self, forKey: .value)
            self = .cruiseClimb(point: v.point, speed: v.speed, lowerLevel: v.lower_level, upperLevel: v.upper_level)
        case "flight_rule_change":
            self = .flightRuleChange(try c.decode(String.self, forKey: .value))
        case "truncated":
            self = .truncated
        case "stay":
            let v = try c.decode(StayValue.self, forKey: .value)
            self = .stay(index: v.index, durationHhmm: v.duration_hhmm)
        default:
            let fallback = (try? c.decode(String.self, forKey: .value)) ?? ""
            self = .identifier(fallback)
        }
    }

    public var canonical: String {
        switch self {
        case .direct: return "DCT"
        case .truncated: return "T"
        case let .identifier(s), let .frd(s), let .airway(s), let .mtr(s), let .flightRuleChange(s):
            return s
        case let .latLonDegMin(canonical):
            return canonical
        case let .latLonOptMin(raw), let .latLonDms(raw):
            return raw
        case let .crossingRadials(fix1, radial1, fix2, radial2, separator):
            return String(format: "%@%03d%@%@%03d", fix1, radial1, separator, fix2, radial2)
        case let .speedLevelChange(point, speed, level):
            return "\(point.canonical)/\(speed.icaoString)\(level.icaoString)"
        case let .cruiseClimb(point, speed, lowerLevel, upperLevel):
            let upper = upperLevel?.icaoString ?? "PLUS"
            return "C/\(point.canonical)/\(speed.icaoString)\(lowerLevel.icaoString)\(upper)"
        case let .stay(index, durationHhmm):
            return "STAY\(index)/\(durationHhmm)"
        }
    }
}

/// Complete ICAO Item 15 route parse result returned by `FplBridge.parseIcaoRoute(_:)`.
public struct ParsedIcaoRouteResult: Decodable, Sendable, Equatable {
    public let valid: Bool
    public let tokens: [ParsedIcaoRouteToken]
    public let issues: [ValidationIssue]
    public let canonical: String
}

public enum WireHttpMethod: String, Decodable, Sendable, Equatable {
    case get = "GET"
    case post = "POST"
}

public struct WireRequest: Sendable, Equatable {
    public let method: WireHttpMethod
    public let path: String
    public let bodyData: Data?

    public init(method: WireHttpMethod, path: String, bodyData: Data?) {
        self.method = method
        self.path = path
        self.bodyData = bodyData
    }
}

public enum FilingCommand: Encodable, Sendable {
    case file(record: FlightPlanRecord)
    case amend(record: FlightPlanRecord, proposedPlan: IcaoFlightPlan)
    case activate(record: FlightPlanRecord, departureUtcUnix: Int64)
    case cancel(record: FlightPlanRecord)
    case close(record: FlightPlanRecord, arrivalLocation: String?)
    case fetch(record: FlightPlanRecord)

    private enum CodingKeys: String, CodingKey {
        case command, record
        case proposedPlan = "proposed_plan"
        case departureUtcUnix = "departure_utc_unix"
        case arrivalLocation = "arrival_location"
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .file(record):
            try c.encode("file", forKey: .command)
            try c.encode(record, forKey: .record)
        case let .amend(record, proposedPlan):
            try c.encode("amend", forKey: .command)
            try c.encode(record, forKey: .record)
            try c.encode(proposedPlan, forKey: .proposedPlan)
        case let .activate(record, departureUtcUnix):
            try c.encode("activate", forKey: .command)
            try c.encode(record, forKey: .record)
            try c.encode(departureUtcUnix, forKey: .departureUtcUnix)
        case let .cancel(record):
            try c.encode("cancel", forKey: .command)
            try c.encode(record, forKey: .record)
        case let .close(record, arrivalLocation):
            try c.encode("close", forKey: .command)
            try c.encode(record, forKey: .record)
            try c.encode(arrivalLocation, forKey: .arrivalLocation)
        case let .fetch(record):
            try c.encode("fetch", forKey: .command)
            try c.encode(record, forKey: .record)
        }
    }
}

public enum BriefingPayloadRequest: Encodable, Sendable {
    case route(
        plan: IcaoFlightPlan,
        corridorWidthNm: UInt16,
        notABriefing: Bool,
        webUserName: String,
        includeNgbType: Bool,
        nowUnix: Int64
    )
    case area(
        fixName: String,
        radiusNm: UInt16,
        vehicle: UserVehicle,
        notABriefing: Bool,
        webUserName: String,
        includeNgbType: Bool,
        departureUtcUnix: Int64
    )

    private enum CodingKeys: String, CodingKey {
        case kind, plan, vehicle
        case corridorWidthNm = "corridor_width_nm"
        case notABriefing = "not_a_briefing"
        case webUserName = "web_user_name"
        case includeNgbType = "include_ngb_type"
        case nowUnix = "now_unix"
        case fixName = "fix_name"
        case radiusNm = "radius_nm"
        case departureUtcUnix = "departure_utc_unix"
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .route(plan, corridorWidthNm, notABriefing, webUserName, includeNgbType, nowUnix):
            try c.encode("route", forKey: .kind)
            try c.encode(plan, forKey: .plan)
            try c.encode(corridorWidthNm, forKey: .corridorWidthNm)
            try c.encode(notABriefing, forKey: .notABriefing)
            try c.encode(webUserName, forKey: .webUserName)
            try c.encode(includeNgbType, forKey: .includeNgbType)
            try c.encode(nowUnix, forKey: .nowUnix)
        case let .area(fixName, radiusNm, vehicle, notABriefing, webUserName, includeNgbType, departureUtcUnix):
            try c.encode("area", forKey: .kind)
            try c.encode(fixName, forKey: .fixName)
            try c.encode(radiusNm, forKey: .radiusNm)
            try c.encode(vehicle, forKey: .vehicle)
            try c.encode(notABriefing, forKey: .notABriefing)
            try c.encode(webUserName, forKey: .webUserName)
            try c.encode(includeNgbType, forKey: .includeNgbType)
            try c.encode(departureUtcUnix, forKey: .departureUtcUnix)
        }
    }
}

public enum FplBridge {
    private static let decoder = JSONDecoder()
    private static let encoder = JSONEncoder()

    // MARK: - Domain Validation, Draft Creation & Lifecycle

    public static func validatePlan(_ plan: IcaoFlightPlan, nowUnix: Int64 = Int64(Date().timeIntervalSince1970)) throws -> PlanValidationResult {
        let json = try encodeString(plan)
        let data = try readBuffer { json.withCString { flightdeck_fpl_validate_plan_json($0, nowUnix) } }
        return try decodeJSON(PlanValidationResult.self, from: data)
    }

    public static func draftFromProfile(
        planId: String,
        userId: String,
        vehicle: UserVehicle,
        pilot: PilotProfile,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        let vJson = try encodeString(vehicle)
        let pJson = try encodeString(pilot)
        let data = try readBuffer {
            planId.withCString { pid in
                userId.withCString { uid in
                    vJson.withCString { vp in
                        pJson.withCString { pp in
                            flightdeck_fpl_draft_from_profile_json(pid, uid, vp, pp, nowUnix)
                        }
                    }
                }
            }
        }
        return try decodeJSON(FlightPlanRecord.self, from: data)
    }

    public static func applyLifecycle(
        record: FlightPlanRecord,
        action: FilingAction,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        let recJson = try encodeString(record)
        let actJson = try encodeString(action)
        let data = try readBuffer {
            recJson.withCString { rp in
                actJson.withCString { ap in
                    flightdeck_fpl_apply_lifecycle_json(rp, ap, nowUnix)
                }
            }
        }
        return try decodeJSON(FlightPlanRecord.self, from: data)
    }

    public static func reconcileExternal(
        record: FlightPlanRecord,
        remotePlan: IcaoFlightPlan,
        remoteMeta: FiledPlanMeta? = nil,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        let recJson = try encodeString(record)
        let rpJson = try encodeString(remotePlan)
        let rmJson = try remoteMeta.map { try encodeString($0) }
        let data = try readBuffer {
            recJson.withCString { recP in
                rpJson.withCString { rpP in
                    if let rmJson {
                        return rmJson.withCString { rmP in
                            flightdeck_fpl_reconcile_external_json(recP, rpP, rmP, nowUnix)
                        }
                    }
                    return flightdeck_fpl_reconcile_external_json(recP, rpP, nil, nowUnix)
                }
            }
        }
        return try decodeJSON(FlightPlanRecord.self, from: data)
    }

    /// Parses and validates an ICAO Doc 4444 Item 15 route string via Rust `icao_fpl::RouteField::parse`.
    public static func parseIcaoRoute(_ raw: String) throws -> ParsedIcaoRouteResult {
        let data = try readBuffer { raw.withCString { flightdeck_fpl_parse_route_json($0) } }
        return try decodeJSON(ParsedIcaoRouteResult.self, from: data)
    }

    /// Updates filing metadata from an external sync snapshot while staging operational differences in `record.standby`.
    public static func stageExternalAmendmentInStandby(
        record: FlightPlanRecord,
        remotePlan: IcaoFlightPlan,
        remoteMeta: FiledPlanMeta? = nil,
        label: String = "ATC / Flight Service Amendment",
        note: String? = nil,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        let recJson = try encodeString(record)
        let rpJson = try encodeString(remotePlan)
        let rmJson = try remoteMeta.map { try encodeString($0) }
        let data = try readBuffer {
            recJson.withCString { recP in
                rpJson.withCString { rpP in
                    label.withCString { labelP in
                        let callWithMeta = { (rmP: UnsafePointer<CChar>?) -> FlightDeckByteBuffer in
                            if let note {
                                return note.withCString { noteP in
                                    flightdeck_fpl_stage_external_amendment_standby_json(
                                        recP, rpP, rmP, labelP, noteP, nowUnix
                                    )
                                }
                            }
                            return flightdeck_fpl_stage_external_amendment_standby_json(
                                recP, rpP, rmP, labelP, nil, nowUnix
                            )
                        }
                        if let rmJson {
                            return rmJson.withCString { callWithMeta($0) }
                        }
                        return callWithMeta(nil)
                    }
                }
            }
        }
        return try decodeJSON(FlightPlanRecord.self, from: data)
    }

    public static func parseAlert(json: String, nowUnix: Int64 = Int64(Date().timeIntervalSince1970)) throws -> FlightPlanAlert {
        let data = try readBuffer { json.withCString { flightdeck_fpl_parse_alert_json($0, nowUnix) } }
        return try decodeJSON(FlightPlanAlert.self, from: data)
    }

    // MARK: - Sans-I/O Wire Protocol

    /// `geometry` belongs to the plan that is sent. Rust files, amends and activates nothing without it.
    public static func prepareWireRequest(
        command: FilingCommand,
        authGate: AuthSessionGate,
        geometry: FplRouteGeometry?,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> WireRequest {
        let cmdJson = try encodeString(command)
        let gateJson = try encodeString(authGate)
        let geometryJson = try geometry.map { try encodeString($0) }
        let data = try readBuffer {
            cmdJson.withCString { cp in
                gateJson.withCString { gp in
                    guard let geometryJson else {
                        return flightdeck_fpl_prepare_wire_request_json(cp, gp, nil, nowUnix)
                    }
                    return geometryJson.withCString {
                        flightdeck_fpl_prepare_wire_request_json(cp, gp, $0, nowUnix)
                    }
                }
            }
        }
        guard let root = (try JSONSerialization.jsonObject(with: data)) as? [String: Any],
              let methodRaw = root["method"] as? String,
              let method = WireHttpMethod(rawValue: methodRaw),
              let path = root["path"] as? String else {
            throw FplBridgeError.decoding("Invalid WireRequest JSON returned from Rust.")
        }
        let bodyData: Data?
        if let bodyObj = root["body"], !(bodyObj is NSNull) {
            bodyData = try JSONSerialization.data(withJSONObject: bodyObj)
        } else {
            bodyData = nil
        }
        return WireRequest(method: method, path: path, bodyData: bodyData)
    }

    public static func applyWireResponse(
        record: FlightPlanRecord,
        command: FilingCommand,
        responseData: Data,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        let recJson = try encodeString(record)
        let cmdJson = try encodeString(command)
        guard let resJson = String(data: responseData, encoding: .utf8) else {
            throw FplBridgeError.encoding("Relay response was not valid UTF-8.")
        }
        let data = try readBuffer {
            recJson.withCString { rp in
                cmdJson.withCString { cp in
                    resJson.withCString { respP in
                        flightdeck_fpl_apply_wire_response_json(rp, cp, respP, nowUnix)
                    }
                }
            }
        }
        return try decodeJSON(FlightPlanRecord.self, from: data)
    }

    // MARK: - Headless ViewModels

    public static func pilotEditorInit(_ profile: PilotProfile) throws -> PilotProfileEditorState {
        let initState = PilotProfileEditorState(
            profile: profile,
            issues: [],
            canSave: false,
            pilotDataPreview: "",
            picPreview: nil
        )
        let sJson = try encodeString(initState)
        let data = try readBuffer { sJson.withCString { flightdeck_fpl_pilot_editor_reduce_json($0, nil) } }
        return try decodeJSON(PilotProfileEditorState.self, from: data)
    }

    public static func pilotEditorReduce(
        _ state: PilotProfileEditorState,
        action: PilotProfileEditorAction?
    ) throws -> PilotProfileEditorState {
        let sJson = try encodeString(state)
        let aJson = try action.map { try encodeString($0) }
        let data = try readBuffer {
            sJson.withCString { sp in
                if let aJson {
                    return aJson.withCString { ap in flightdeck_fpl_pilot_editor_reduce_json(sp, ap) }
                }
                return flightdeck_fpl_pilot_editor_reduce_json(sp, nil)
            }
        }
        return try decodeJSON(PilotProfileEditorState.self, from: data)
    }

    public static func vehicleEditorInit(_ vehicle: UserVehicle) throws -> VehicleEditorState {
        let initState = VehicleEditorState(
            vehicle: vehicle,
            requiresTypDescription: false,
            encoded10aPreview: "",
            encoded10bPreview: "",
            encodedField18Preview: "",
            issues: [],
            canSave: false
        )
        let sJson = try encodeString(initState)
        let data = try readBuffer { sJson.withCString { flightdeck_fpl_vehicle_editor_reduce_json($0, nil) } }
        return try decodeJSON(VehicleEditorState.self, from: data)
    }

    public static func vehicleEditorReduce(
        _ state: VehicleEditorState,
        action: VehicleEditorAction?
    ) throws -> VehicleEditorState {
        let sJson = try encodeString(state)
        let aJson = try action.map { try encodeString($0) }
        let data = try readBuffer {
            sJson.withCString { sp in
                if let aJson {
                    return aJson.withCString { ap in flightdeck_fpl_vehicle_editor_reduce_json(sp, ap) }
                }
                return flightdeck_fpl_vehicle_editor_reduce_json(sp, nil)
            }
        }
        return try decodeJSON(VehicleEditorState.self, from: data)
    }

    public static func vehicleCodeCatalog() throws -> IcaoCodeCatalog {
        let data = try readBuffer { flightdeck_fpl_vehicle_code_catalog_json() }
        return try decodeJSON(IcaoCodeCatalog.self, from: data)
    }

    public static let cachedVehicleCodeCatalog: IcaoCodeCatalog = (try? vehicleCodeCatalog()) ?? .empty

    private struct PlanFormInitPayload: Encodable {
        var record: FlightPlanRecord
        var authGate: AuthSessionGate
        var routeGeometry: FplRouteGeometry?
    }

    /// Without `geometry` only the names in the plan are checked against the DC FRZ. A page that
    /// offers to file uses ``FlightDeckController/planForm(of:nowUnix:)``.
    public static func planFormInit(
        record: FlightPlanRecord,
        authGate: AuthSessionGate,
        geometry: FplRouteGeometry? = nil,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanFormState {
        let payload = try encodeString(PlanFormInitPayload(record: record, authGate: authGate, routeGeometry: geometry))
        let data = try readBuffer { payload.withCString { flightdeck_fpl_plan_form_reduce_json($0, nil, nowUnix) } }
        return try decodeJSON(FlightPlanFormState.self, from: data)
    }

    public static func planFormReduce(
        _ state: FlightPlanFormState,
        action: FlightPlanFormAction?,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanFormState {
        let sJson = try encodeString(state)
        let aJson = try action.map { try encodeString($0) }
        let data = try readBuffer {
            sJson.withCString { sp in
                if let aJson {
                    return aJson.withCString { ap in flightdeck_fpl_plan_form_reduce_json(sp, ap, nowUnix) }
                }
                return flightdeck_fpl_plan_form_reduce_json(sp, nil, nowUnix)
            }
        }
        return try decodeJSON(FlightPlanFormState.self, from: data)
    }

    public static func planListView(
        plans: [FlightPlanRecord],
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanListView {
        let pJson = try encodeString(plans)
        let data = try readBuffer { pJson.withCString { flightdeck_fpl_plan_list_view_json($0, nowUnix) } }
        return try decodeJSON(FlightPlanListView.self, from: data)
    }

    // MARK: - Per-User JsonDirStore

    private struct PilotEnvelope: Decodable { var profile: PilotProfile? }
    private struct VehiclesEnvelope: Decodable { var vehicles: [UserVehicle] }
    private struct PlansEnvelope: Decodable { var plans: [FlightPlanRecord] }
    private struct RemovedEnvelope: Decodable { var removed: Bool }

    public static func loadPilotProfile(baseDir: String, userId: String) throws -> PilotProfile? {
        let data = try readBuffer {
            baseDir.withCString { dir in
                userId.withCString { uid in flightdeck_fpl_store_load_pilot_json(dir, uid) }
            }
        }
        return try decodeJSON(PilotEnvelope.self, from: data).profile
    }

    public static func savePilotProfile(baseDir: String, profile: PilotProfile) throws {
        let pJson = try encodeString(profile)
        _ = try readBuffer {
            baseDir.withCString { dir in
                pJson.withCString { pp in flightdeck_fpl_store_save_pilot_json(dir, pp) }
            }
        }
    }

    public static func listVehicles(baseDir: String, userId: String) throws -> [UserVehicle] {
        let data = try readBuffer {
            baseDir.withCString { dir in
                userId.withCString { uid in flightdeck_fpl_store_list_vehicles_json(dir, uid) }
            }
        }
        return try decodeJSON(VehiclesEnvelope.self, from: data).vehicles
    }

    public static func upsertVehicle(baseDir: String, vehicle: UserVehicle) throws -> [UserVehicle] {
        let vJson = try encodeString(vehicle)
        let data = try readBuffer {
            baseDir.withCString { dir in
                vJson.withCString { vp in flightdeck_fpl_store_upsert_vehicle_json(dir, vp) }
            }
        }
        return try decodeJSON(VehiclesEnvelope.self, from: data).vehicles
    }

    public static func setDefaultVehicle(baseDir: String, userId: String, vehicleId: String) throws -> [UserVehicle] {
        let data = try readBuffer {
            baseDir.withCString { dir in
                userId.withCString { uid in
                    vehicleId.withCString { vid in
                        flightdeck_fpl_store_set_default_vehicle_json(dir, uid, vid)
                    }
                }
            }
        }
        return try decodeJSON(VehiclesEnvelope.self, from: data).vehicles
    }

    public static func deleteVehicle(baseDir: String, userId: String, vehicleId: String) throws -> [UserVehicle] {
        let data = try readBuffer {
            baseDir.withCString { dir in
                userId.withCString { uid in
                    vehicleId.withCString { vid in
                        flightdeck_fpl_store_delete_vehicle_json(dir, uid, vid)
                    }
                }
            }
        }
        return try decodeJSON(VehiclesEnvelope.self, from: data).vehicles
    }

    public static func listPlans(baseDir: String, userId: String) throws -> [FlightPlanRecord] {
        let data = try readBuffer {
            baseDir.withCString { dir in
                userId.withCString { uid in flightdeck_fpl_store_list_plans_json(dir, uid) }
            }
        }
        return try decodeJSON(PlansEnvelope.self, from: data).plans
    }

    public static func upsertPlan(baseDir: String, record: FlightPlanRecord) throws {
        let rJson = try encodeString(record)
        _ = try readBuffer {
            baseDir.withCString { dir in
                rJson.withCString { rp in flightdeck_fpl_store_upsert_plan_json(dir, rp) }
            }
        }
    }

    @discardableResult
    public static func removePlanGuarded(baseDir: String, userId: String, planId: String) throws -> Bool {
        let data = try readBuffer {
            baseDir.withCString { dir in
                userId.withCString { uid in
                    planId.withCString { pid in flightdeck_fpl_store_remove_plan_json(dir, uid, pid) }
                }
            }
        }
        return try decodeJSON(RemovedEnvelope.self, from: data).removed
    }

    // MARK: - Phase 2: Briefing Payload, Exchange, Connext

    public static func buildBriefingPayload(_ request: BriefingPayloadRequest) throws -> [String: Any] {
        let reqJson = try encodeString(request)
        let data = try readBuffer { reqJson.withCString { flightdeck_fpl_build_briefing_payload_json($0) } }
        guard let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw FplBridgeError.decoding("Briefing payload is not a JSON object.")
        }
        return obj
    }

    public static func importExchange(data payload: Data) throws -> ParsedExchangeRouteDto {
        let out = try readBuffer {
            payload.withUnsafeBytes { raw in
                let ptr = raw.bindMemory(to: UInt8.self).baseAddress
                return flightdeck_fpl_exchange_import_json(ptr, payload.count)
            }
        }
        return try decodeJSON(ParsedExchangeRouteDto.self, from: out)
    }

    private struct XmlEnvelope: Decodable { var xml: String }

    public static func exportFplXml(
        waypoints: [ExportWaypointDto],
        routeName: String?,
        createdIsoUtc: String
    ) throws -> Data {
        let wpsJson = try encodeString(waypoints)
        let data = try readBuffer {
            wpsJson.withCString { wp in
                createdIsoUtc.withCString { cp in
                    if let routeName {
                        return routeName.withCString { rp in
                            flightdeck_fpl_exchange_export_fpl_xml(wp, rp, cp)
                        }
                    }
                    return flightdeck_fpl_exchange_export_fpl_xml(wp, nil, cp)
                }
            }
        }
        let xml = try decodeJSON(XmlEnvelope.self, from: data).xml
        guard let out = xml.data(using: .utf8) else {
            throw FplBridgeError.encoding("Failed to encode .fpl XML as UTF-8.")
        }
        return out
    }

    private struct EncodeFpnInputDto: Encodable {
        var mode: String
        var waypoints: [EncodeFpnWaypointDto]
        var departureProcedure: EncodeProcTagDto?
        var arrivalProcedure: EncodeProcTagDto?
        var approachProcedure: EncodeProcTagDto?
    }

    public static func connextEncodeFpn(
        mode: String,
        waypoints: [EncodeFpnWaypointDto],
        departureProcedure: EncodeProcTagDto?,
        arrivalProcedure: EncodeProcTagDto?,
        approachProcedure: EncodeProcTagDto?
    ) throws -> EncodedConnextFpnResult {
        let input = EncodeFpnInputDto(
            mode: mode,
            waypoints: waypoints,
            departureProcedure: departureProcedure,
            arrivalProcedure: arrivalProcedure,
            approachProcedure: approachProcedure
        )
        let inputJson = try encodeString(input)
        let data = try readBuffer { inputJson.withCString { flightdeck_connext_encode_fpn_json($0) } }
        return try decodeJSON(EncodedConnextFpnResult.self, from: data)
    }

    public static func connextDecodeFpn(_ fpnString: String) throws -> DecodedConnextFpnResult {
        let data = try readBuffer { fpnString.withCString { flightdeck_connext_decode_fpn_json($0) } }
        return try decodeJSON(DecodedConnextFpnResult.self, from: data)
    }

    public struct ExchangeCommentMetadataDto: Decodable, Equatable, Sendable {
        public let cleanName: String
        public let altitudeRaw: String?
        public let turnType: String?
        public let turnDirection: String?
    }

    public static func parseCommentMetadata(_ rawComment: String) throws -> ExchangeCommentMetadataDto {
        let data = try readBuffer { rawComment.withCString { flightdeck_fpl_parse_comment_metadata_json($0) } }
        return try decodeJSON(ExchangeCommentMetadataDto.self, from: data)
    }

    /// Reads a clearance or route amendment as text against `record`, and returns the plan it gives.
    /// Throws when the text amends nothing. The points of `session` tell the route from plain language,
    /// and `airways` lets a route join the filed one along an airway.
    static func readAtcAmendment(
        _ text: String,
        for record: FlightPlanRecord,
        session: OpaquePointer? = nil,
        airways: CifpProcedureDatabase? = nil,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> AtcAmendmentReading {
        let recordJson = try encodeString(record)
        let bytes = Array(text.utf8)
        // Keeps the database open during the call.
        let data = try withExtendedLifetime(airways) {
            try readBuffer {
                bytes.withUnsafeBufferPointer { text in
                    recordJson.withCString {
                        flightdeck_fpl_read_atc_amendment_json(
                            session, airways?.handle?.raw, text.baseAddress, text.count, $0, nowUnix
                        )
                    }
                }
            }
        }
        return try decodeJSON(AtcAmendmentReading.self, from: data)
    }

    // MARK: - Private C-ABI Buffer Helpers

    private static func encodeString<T: Encodable>(_ value: T) throws -> String {
        let data = try encoder.encode(value)
        guard let str = String(data: data, encoding: .utf8) else {
            throw FplBridgeError.encoding("JSON payload was not valid UTF-8.")
        }
        return str
    }

    private static func decodeJSON<T: Decodable>(_ type: T.Type, from data: Data) throws -> T {
        do {
            return try decoder.decode(T.self, from: data)
        } catch {
            throw FplBridgeError.decoding("Failed to decode \(T.self): \(error.localizedDescription)")
        }
    }

    private struct RustErrorEnvelope: Decodable {
        struct ErrorBody: Decodable {
            var code: String
            var message: String
        }
        var error: ErrorBody
    }

    private static func readBuffer(_ call: () -> FlightDeckByteBuffer) throws -> Data {
        let data = try readBufferRaw(call)
        if let errEnv = try? decoder.decode(RustErrorEnvelope.self, from: data) {
            throw FplBridgeError.rust(code: errEnv.error.code, message: errEnv.error.message)
        }
        return data
    }

    private static func readBufferRaw(_ call: () -> FlightDeckByteBuffer) throws -> Data {
        let buf = call()
        defer { flightdeck_byte_buffer_free(buf) }
        guard let ptr = buf.ptr, buf.len > 0 else {
            throw FplBridgeError.decoding("Empty FFI byte buffer.")
        }
        return Data(bytes: ptr, count: buf.len)
    }
}
