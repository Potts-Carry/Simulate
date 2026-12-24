#if FLIGHTDECK_STAGING
import FlightDeckKit
import Foundation
import flightdeck_ffiFFI

/// Fetches the transmission preview of a filing command. Sends nothing and works signed out.
///
/// The Rust function exists only in staging libraries, so this file must stay wrapped whole.
enum PadTransmissionPreviewSource {
    private struct RustErrorEnvelope: Decodable {
        struct Body: Decodable {
            var code: String
            var message: String
        }

        var error: Body
    }

    /// `authGate` decides only whether the preview reports the command as blocked; no token is
    /// passed to Rust.
    static func preview(
        of command: FilingCommand,
        authGate: AuthSessionGate,
        geometry: FplRouteGeometry,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> TransmissionPreview {
        let encoder = JSONEncoder()
        let commandJson = String(decoding: try encoder.encode(command), as: UTF8.self)
        let gateJson = String(decoding: try encoder.encode(authGate), as: UTF8.self)
        let geometryJson = String(decoding: try encoder.encode(geometry), as: UTF8.self)
        let buffer = commandJson.withCString { command in
            gateJson.withCString { gate in
                geometryJson.withCString { geometry in
                    flightdeck_fpl_transmission_preview_json(command, gate, geometry, nowUnix)
                }
            }
        }
        defer { flightdeck_byte_buffer_free(buffer) }
        guard let bytes = buffer.ptr, buffer.len > 0 else {
            throw FplBridgeError.decoding("Empty FFI byte buffer.")
        }
        let data = Data(bytes: bytes, count: buffer.len)
        let decoder = JSONDecoder()
        if let refused = try? decoder.decode(RustErrorEnvelope.self, from: data) {
            throw FplBridgeError.rust(code: refused.error.code, message: refused.error.message)
        }
        do {
            return try decoder.decode(TransmissionPreview.self, from: data)
        } catch {
            throw FplBridgeError.decoding("Failed to decode the transmission preview: \(error)")
        }
    }
}
#endif
