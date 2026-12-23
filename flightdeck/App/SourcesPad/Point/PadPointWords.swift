import FlightDeckKit
import Foundation

/// Writes where a point is, the same way on every screen about points.
enum PadPointWords {
    static func distance(_ nauticalMiles: Double) -> String {
        nauticalMiles < 99.95 ? String(format: "%.1f NM", nauticalMiles) : PadRouteWords.distance(nauticalMiles)
    }

    /// One of eight directions, enough to find something near a place on the map.
    static func direction(_ trueDeg: Double) -> String {
        let names = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
        let turn = (trueDeg.truncatingRemainder(dividingBy: 360) + 360).truncatingRemainder(dividingBy: 360)
        return names[Int(((turn + 22.5) / 45).rounded(.down)) % names.count]
    }

    /// Distance and direction of a point found near a touched place.
    static func offset(_ candidate: NearbyNavigationCandidate) -> String {
        if candidate.distanceNm < 0.1 { return "At this place" }
        return "\(distance(candidate.distanceNm)) \(direction(candidate.bearingFromTouchDeg))"
    }

    /// Heights are in feet on Earth and in metres elsewhere, as on the charts of each body.
    static func elevation(_ metres: Double, on body: PrimaryCelestialBody) -> String {
        guard metres.isFinite else { return "Not known" }
        if body == .earth { return PadFormat.feet(metres * 3.28084) }
        let whole = Int(abs(metres).rounded()).formatted(.number.locale(Locale(identifier: "en_US")))
        return "\(metres <= -0.5 ? "−" : "")\(whole) m"
    }

    static func degreesAndMinutes(_ latitude: Double, _ longitude: Double) -> String {
        AviationAlmanac.formatDmsMinutes(latitudeDeg: latitude, longitudeDeg: longitude)
            .replacingOccurrences(of: "  ", with: " ")
    }
}

extension NavigationPoint {
    /// Saved by the pilot, so it can be renamed and deleted.
    var isUserWaypoint: Bool { key.hasPrefix("usr:") || region == "USER" }

    /// Has no published name by which a route would find its best place.
    var isPilotsOwn: Bool { kind == .coordinate || isUserWaypoint }

    var pointSymbol: String { isUserWaypoint ? "mappin.and.ellipse" : kind.routeSymbol }

    /// Empty when the name only repeats the identifier or stands for a missing one.
    var pointName: String {
        name == identifier || name == "User Waypoint" ? "" : name.replacingOccurrences(of: " · ", with: ", ")
    }
}

/// Bearing, distance and time from the aircraft to a place.
struct PadWayFromAircraft: Equatable {
    let distanceNm: Double
    /// Magnetic on Earth, true elsewhere.
    let bearingDeg: Double
    let isMagnetic: Bool
    let seconds: Double
    let speedKt: Double
    /// The aircraft is too slow to tell a time, so the planned speed stands in.
    let isSpeedPlanned: Bool

    /// Nil without a position of the aircraft.
    @MainActor
    init?(_ controller: FlightDeckController, latitudeDeg: Double, longitudeDeg: Double) {
        guard let aircraft = controller.latestFrame?.ownship,
              let latitude = aircraft.latitudeDeg, let longitude = aircraft.longitudeDeg else { return nil }
        let leg = RouteLegMetrics.between(
            lat1Deg: latitude, lon1Deg: longitude, lat2Deg: latitudeDeg, lon2Deg: longitudeDeg,
            radiusMeters: controller.bodyParameters.renderRadiusMeters
        )
        let variation = controller.eastVariationDeg(latitudeDeg: latitude, longitudeDeg: longitude)
        isMagnetic = variation != nil
        let bearing = (leg.initialBearingTrueDeg - (variation ?? 0)).truncatingRemainder(dividingBy: 360)
        bearingDeg = bearing < 0 ? bearing + 360 : bearing
        distanceNm = leg.distanceNauticalMiles
        let groundspeed = aircraft.groundSpeedKt ?? 0
        isSpeedPlanned = groundspeed < 25
        speedKt = max(isSpeedPlanned ? controller.plannedCruiseKtas : groundspeed, 30)
        seconds = distanceNm / speedKt * 3_600
    }

    var bearing: String { "\(PadFormat.course(bearingDeg)) \(isMagnetic ? "magnetic" : "true")" }

    /// Nil beyond ten hours, where a straight flight says nothing.
    var time: String? { seconds < 36_000 ? PadFormat.duration(seconds) : nil }
}
