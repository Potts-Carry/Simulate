import Foundation
import flightdeck_ffiFFI

/// What a field of the filing form holds.
public enum FilingTextKind: String, Encodable, Sendable {
    /// Place of departure, which may be `AFIL`.
    case departure
    /// Any other place on the form.
    case aerodrome
    case speed, level
    /// Level of a plan that may name a VFR altitude, such as `VFR/055`.
    case levelOrVfrAltitude
    case duration, people
    /// Codes, sent in capitals.
    case code
    case words
}

/// What a text on the form means.
public enum FilingTextReading: Decodable, Equatable, Sendable {
    /// The value to store. Empty text is a value, too: it clears the field.
    case value(String)
    /// Why the text cannot be used.
    case problem(String)

    private enum CodingKeys: CodingKey { case value, problem }

    public init(from decoder: Decoder) throws {
        let reading = try decoder.container(keyedBy: CodingKeys.self)
        if let value = try reading.decodeIfPresent(String.self, forKey: .value) {
            self = .value(value)
        } else {
            self = .problem(try reading.decode(String.self, forKey: .problem))
        }
    }
}

/// A stored value in the words of a pilot.
public struct FilingText: Decodable, Equatable, Sendable {
    /// The value to read.
    public let text: String
    /// The value to edit.
    public let editable: String
    /// Unit of `text`, when the text does not name its own.
    public let unit: String?
}

/// Translates between what a pilot writes on the filing form and what the plan stores.
public enum FilingFormText {
    private struct Request: Encodable {
        let text: String
        let kind: FilingTextKind
    }

    /// Shows a stored value.
    public static func show(_ stored: String, as kind: FilingTextKind) -> FilingText {
        answer(to: stored, as: kind, flightdeck_fpl_show_form_text_json)
            ?? FilingText(text: stored, editable: stored, unit: nil)
    }

    /// Reads what a pilot wrote.
    public static func read(_ text: String, as kind: FilingTextKind) -> FilingTextReading {
        answer(to: text, as: kind, flightdeck_fpl_read_form_text_json) ?? .problem("This cannot be read.")
    }

    /// Unit to show after `text`, stored or being typed, when the text does not name its own.
    public static func unit(of text: String, as kind: FilingTextKind) -> String? {
        answer(to: text, as: kind, flightdeck_fpl_form_text_unit_json)
    }

    private static func answer<T: Decodable>(
        to text: String,
        as kind: FilingTextKind,
        _ ask: (UnsafePointer<CChar>?) -> FlightDeckByteBuffer
    ) -> T? {
        guard let json = FlightPlanRustBridge.encodeUtf8(Request(text: text, kind: kind)) else { return nil }
        let data = json.withCString { FlightPlanRustBridge.takeBuffer(ask($0)) }
        return try? FlightPlanRustBridge.decoder.decode(T.self, from: data)
    }
}
