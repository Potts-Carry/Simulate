import Foundation
import flightdeck_ffiFFI

/// Colors of an aircraft, as a pilot types them and as a flight plan carries them.
public struct AircraftColors: Decodable, Equatable, Sendable {
    /// Capitals, digits, spaces and a `:` between colors. Everything else is left out.
    public let text: String
    /// The colors in words, such as "White, blue" for `W:B`. Nil when there are none.
    public let meaning: String?

    /// Reads what is in a field while a pilot types.
    public init(typed: String) {
        self = Self.read(typed) ?? AircraftColors(text: typed, meaning: nil)
    }

    private init(text: String, meaning: String?) {
        self.text = text
        self.meaning = meaning
    }

    private static func read(_ typed: String) -> AircraftColors? {
        guard let json = FlightPlanRustBridge.encodeUtf8(typed) else { return nil }
        let data = json.withCString { FlightPlanRustBridge.takeBuffer(flightdeck_fpl_type_colors_json($0)) }
        return try? FlightPlanRustBridge.decoder.decode(Self.self, from: data)
    }
}
