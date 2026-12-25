import Foundation
import flightdeck_ffiFFI

/// Where route text comes from, which decides how its words are read.
public enum RouteTextSource: Sendable {
    /// A pilot typed it into a route.
    case typed
    /// It is the route of a flight plan: pasted, imported, amended by ATC or filed.
    case flightPlan
}

/// One word of a route.
struct RouteWord: Decodable, Equatable {
    let text: String
    /// Whether the word must stay without a position, whatever else it could name.
    let isRefused: Bool
}

/// What an edit of a route field leaves to do.
public struct RouteFieldEdit: Decodable, Equatable, Sendable {
    /// The words the edit finished, which are read into the route now.
    public let finished: [String]
    /// The text that stays in the field.
    public let open: String
}

extension FlightPlanRustBridge {
    /// Reads an edit of a route field that put `inserted` into it and made it `text`.
    public static func editRouteField(_ text: String, inserted: String) -> RouteFieldEdit {
        let data = text.withCString { text in
            inserted.withCString { takeBuffer(flightdeck_edit_route_field_json(text, $0)) }
        }
        return (try? decoder.decode(RouteFieldEdit.self, from: data)) ?? RouteFieldEdit(finished: [], open: text)
    }

    /// The text of a route field after its finished words were read: the words that were not read, and
    /// the one that is still being typed.
    public static func routeFieldText(unread: [String], open: String = "") -> String {
        guard !unread.isEmpty, let json = encodeUtf8(unread) else { return open }
        return json.withCString { json in
            open.withCString { text(flightdeck_route_field_text(json, $0)) }
        }
    }

    /// Splits what stands in a route field into the words that are added one by one.
    static func splitRouteWords(_ text: String) -> [String] {
        let data = text.withCString { takeBuffer(flightdeck_split_route_words_json($0)) }
        return (try? decoder.decode([String].self, from: data)) ?? []
    }

    /// Splits route text into the words that are looked up.
    static func readRouteWords(_ words: [String], from source: RouteTextSource) -> [RouteWord] {
        guard let json = encodeUtf8(words) else { return [] }
        let data = json.withCString {
            takeBuffer(flightdeck_read_route_words_json($0, source == .flightPlan))
        }
        return (try? decoder.decode([RouteWord].self, from: data)) ?? []
    }

    /// Whether the route of a flight plan cannot hold this word, because it is a grid reference.
    static func isRefusedInFlightPlan(_ word: String) -> Bool {
        readRouteWords([word], from: .flightPlan).contains(where: \.isRefused)
    }

    /// Says which words of a route have no position. Empty when there are none.
    public static func describeUnresolved(_ words: [String]) -> String {
        guard !words.isEmpty, let json = encodeUtf8(words) else { return "" }
        return json.withCString { text(flightdeck_describe_unresolved_words($0)) }
    }

    /// Says why a point on a radial has no position, or nil for other text.
    public static func describeMissingStation(_ typed: String, isNavdataCurrent: Bool) -> String? {
        let reason = typed.withCString { text(flightdeck_describe_missing_station($0, isNavdataCurrent)) }
        return reason.isEmpty ? nil : reason
    }
}
