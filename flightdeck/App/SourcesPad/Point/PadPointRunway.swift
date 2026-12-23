import FlightDeckKit
import Foundation

/// Wind that the runways are compared with.
struct PadRunwayWind: Equatable {
    let fromTrueDeg: Double?
    let speedKt: Double?
    let gustKt: Double?

    init(_ report: AirportWeatherSnapshot) {
        fromTrueDeg = report.windDirDeg.map(Double.init)
        speedKt = report.windSpeedKt.map(Double.init)
        gustKt = report.windGustKt.map(Double.init)
    }

    init(_ conditions: StationConditions) {
        fromTrueDeg = conditions.windFromDeg
        speedKt = conditions.windKt
        gustKt = conditions.gustKt
    }

    var words: String {
        guard let speedKt else { return "Not reported" }
        if speedKt < 0.5 { return "Calm" }
        let gust = gustKt.map { String(format: ", gusts %.0f kt", $0) } ?? ""
        return "\(fromTrueDeg.map(PadFormat.course) ?? "Variable") at \(String(format: "%.0f kt", speedKt))\(gust)"
    }
}

/// One direction of a runway.
struct PadPointRunway: Identifiable {
    /// Wind along and across the runway. Positive is a headwind, and wind from the right.
    struct Components {
        let headwindKt: Double
        let fromRightKt: Double
    }

    let ident: String
    let lengthFt: Double?
    let widthFt: Double?
    /// How far beyond the runway's end the landing threshold is.
    let displacedFt: Double?
    let courseTrueDeg: Double?

    var id: String { ident }

    static func all(at airport: ResolvedAirport?, named names: [String], radiusMeters: Double) -> [Self] {
        names.map { name in
            for strip in airport?.runwaySegments ?? [] {
                let isA = same(strip.endA, name)
                guard isA || same(strip.endB, name) else { continue }
                let course = RouteLegMetrics.between(
                    lat1Deg: isA ? strip.latA : strip.latB, lon1Deg: isA ? strip.lonA : strip.lonB,
                    lat2Deg: isA ? strip.latB : strip.latA, lon2Deg: isA ? strip.lonB : strip.lonA,
                    radiusMeters: radiusMeters
                ).initialBearingTrueDeg
                let displaced = (isA ? strip.displacedAM : strip.displacedBM) * 3.28084
                return Self(
                    ident: name, lengthFt: strip.lengthM * 3.28084, widthFt: strip.widthM * 3.28084,
                    displacedFt: displaced >= 1 ? displaced : nil, courseTrueDeg: course
                )
            }
            return Self(
                ident: name, lengthFt: nil, widthFt: nil, displacedFt: nil, courseTrueDeg: nominalCourse(name, at: airport)
            )
        }
    }

    /// Databases write runway 4 both as "4" and as "04".
    private static func same(_ one: String, _ other: String) -> Bool {
        func bare(_ ident: String) -> Substring { ident.drop { $0 == "0" } }
        return bare(one) == bare(other)
    }

    /// The number is the magnetic course in tens of degrees, and winds are reported from true north.
    private static func nominalCourse(_ ident: String, at airport: ResolvedAirport?) -> Double? {
        guard let airport, let number = Int(ident.prefix { $0.isNumber }), (1...36).contains(number) else { return nil }
        return Double(number * 10) + FlightPlanRustBridge.approxMagneticVariationDeg(
            latDeg: airport.latitudeDeg, lonDeg: airport.longitudeDeg
        )
    }

    /// Nil when the wind has no single direction or the runway's course is not known.
    func components(of wind: PadRunwayWind) -> Components? {
        guard let from = wind.fromTrueDeg, let speed = wind.speedKt, speed >= 0.5, let courseTrueDeg else { return nil }
        let angle = (from - courseTrueDeg) * .pi / 180
        return Components(headwindKt: speed * cos(angle), fromRightKt: speed * sin(angle))
    }

    var size: String? {
        guard let lengthFt else { return nil }
        let width = widthFt.map { $0 >= 1 ? " × \(PadFormat.feet($0))" : "" } ?? ""
        let displaced = displacedFt.map { ", landing threshold \(PadFormat.feet($0)) in" } ?? ""
        return PadFormat.feet(lengthFt) + width + displaced
    }
}
