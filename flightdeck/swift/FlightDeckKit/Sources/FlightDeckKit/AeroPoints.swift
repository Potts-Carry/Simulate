import flightdeck_ffiFFI

/// What the airports, navaids and fixes of the map are drawn from, taken from the session in an instant. Drawing
/// a busy region is slow, and every frame of the screen needs the session meanwhile.
final class AeroPoints: @unchecked Sendable {
    // Only read from here on.
    private let pointer: OpaquePointer?

    init(of session: FfiSessionHandle) {
        pointer = session.withSession { flightdeck_aero_points($0) } ?? nil
    }

    deinit { flightdeck_aero_points_free(pointer) }

    /// The caller frees the buffer.
    func geoJson(
        minLat: Double,
        minLon: Double,
        maxLat: Double,
        maxLon: Double,
        zoom: Double,
        maskRaw: UInt32,
        styleRaw: UInt8,
        opaquePaperChart: Bool,
        nowUtcS: Double
    ) -> FlightDeckByteBuffer {
        flightdeck_aero_points_geojson(
            pointer,
            minLat,
            minLon,
            maxLat,
            maxLon,
            zoom,
            maskRaw,
            styleRaw,
            opaquePaperChart,
            nowUtcS
        )
    }
}
