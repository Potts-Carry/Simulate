import Foundation

/// The part of the globe a route covers, for a map that shows all of it.
public struct RouteExtent: Equatable, Sendable {
    public let centerLatitudeDeg: Double
    public let centerLongitudeDeg: Double
    /// Height and width in degrees. The width runs the short way, across the antimeridian if need be.
    public let latitudeSpanDeg: Double
    public let longitudeSpanDeg: Double

    /// `nil` for a route without points.
    public init?(_ waypoints: [FlightPlanWaypoint]) {
        guard let first = waypoints.first else { return nil }
        var south = first.latitudeDeg, north = first.latitudeDeg
        var longitude = first.longitudeDeg
        var west = longitude, east = longitude
        for point in waypoints.dropFirst() {
            south = min(south, point.latitudeDeg)
            north = max(north, point.latitudeDeg)
            longitude += Self.normalized(point.longitudeDeg - longitude)
            west = min(west, longitude)
            east = max(east, longitude)
        }
        centerLatitudeDeg = (south + north) / 2
        centerLongitudeDeg = Self.normalized((west + east) / 2)
        latitudeSpanDeg = north - south
        longitudeSpanDeg = east - west
    }

    private static func normalized(_ degrees: Double) -> Double {
        let turned = (degrees + 180).truncatingRemainder(dividingBy: 360)
        return (turned < 0 ? turned + 360 : turned) - 180
    }
}
