import Foundation
import flightdeck_ffiFFI

/// Why the planning core refused a request.
public struct PlanningError: Error, Equatable, Decodable, LocalizedError, Sendable {
    public let code: String
    public let message: String
    public var errorDescription: String? { message }
}

/// Calls into the Rust planning core. All parsing and arithmetic is behind these functions.
enum PlanningBridge {
    private struct Failure: Decodable { let error: PlanningError }

    static func downloads(for query: FlightWeatherQuery) throws -> [WeatherDownload] {
        try decode(json(query).withCString(flightdeck_planning_downloads_json))
    }

    @discardableResult
    static func ingest(_ product: PlanningProduct, _ data: Data, into session: FfiSessionHandle) throws -> Int {
        struct Receipt: Decodable { let records: Int }
        let result: FlightDeckByteBuffer? = session.withSession { pointer in
            data.withUnsafeBytes { bytes in
                product.rawValue.withCString { name in
                    flightdeck_planning_ingest_json(
                        pointer, name, bytes.bindMemory(to: UInt8.self).baseAddress, data.count
                    )
                }
            }
        }
        let receipt: Receipt = try decode(open(result))
        return receipt.records
    }

    static func evaluate(_ input: PlanInput, in session: FfiSessionHandle) throws -> PlanEvaluation {
        let text = try json(input)
        let result = session.withSession { pointer in
            text.withCString { flightdeck_planning_evaluate_json(pointer, $0) }
        }
        return try decode(open(result))
    }

    static func windBarbs(_ query: WindBarbQuery, in session: FfiSessionHandle) throws -> String {
        let text = try json(query)
        let result = session.withSession { pointer in
            text.withCString { flightdeck_planning_wind_barbs_geojson(pointer, $0) }
        }
        let data = try take(open(result))
        guard let geoJson = String(data: data, encoding: .utf8) else { throw unreadable }
        return geoJson
    }

    static func radarFramesRequest(_ origin: WeatherOrigin) throws -> WeatherRequest {
        try decode(json(origin).withCString(flightdeck_radar_frames_request_json))
    }

    /// Frame times in Unix milliseconds, oldest first.
    static func radarFrames(_ data: Data) throws -> [Int64] {
        try decode(data.withUnsafeBytes {
            flightdeck_radar_frames_json($0.bindMemory(to: UInt8.self).baseAddress, data.count)
        })
    }

    static func radarTileRequest(
        _ origin: WeatherOrigin, validUnixMs: Int64, z: Int, x: Int, y: Int
    ) throws -> WeatherRequest {
        guard let zoom = UInt8(exactly: z), let column = UInt32(exactly: x), let row = UInt32(exactly: y) else {
            throw unreadable
        }
        return try decode(json(origin).withCString {
            flightdeck_radar_tile_request_json($0, validUnixMs, zoom, column, row)
        })
    }

    private static let unreadable = PlanningError(code: "Unreadable", message: "The planning core gave no answer.")

    private static func open(_ buffer: FlightDeckByteBuffer?) throws -> FlightDeckByteBuffer {
        guard let buffer else { throw unreadable }
        return buffer
    }

    private static func json(_ value: some Encodable) throws -> String {
        String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
    }

    private static func take(_ buffer: FlightDeckByteBuffer) throws -> Data {
        defer { flightdeck_byte_buffer_free(buffer) }
        guard let bytes = buffer.ptr, buffer.len > 0 else { throw unreadable }
        return Data(bytes: bytes, count: buffer.len)
    }

    private static func decode<T: Decodable>(_ buffer: FlightDeckByteBuffer) throws -> T {
        let data = try take(buffer)
        let decoder = JSONDecoder()
        do {
            return try decoder.decode(T.self, from: data)
        } catch {
            // Reported second, so that a successful answer is not decoded twice.
            if let failure = try? decoder.decode(Failure.self, from: data) { throw failure.error }
            throw error
        }
    }
}
