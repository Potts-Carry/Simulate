import Foundation

/// What Tab and Return put in a route for the text in its field. Both keys do the same, so that one
/// press always makes the point.
public enum RouteFieldEntry: Equatable, Sendable {
    /// The found point, in place of the word that is still being typed.
    case take(NavigationPoint)
    /// The words as they are typed.
    case read([String])

    /// Nil when the field is empty. `highlighted` is the match that the list marks, and `isChosen` says
    /// that the pilot marked it with the arrow keys.
    public init?(
        finishing text: String, matches: [NavigationPoint], highlighted: Int, isChosen: Bool, isEarth: Bool,
        isAirway: (String) -> Bool
    ) {
        let words = RouteAsciiInput.words(from: text)
        guard matches.indices.contains(highlighted) else {
            guard !words.isEmpty else { return nil }
            self = .read(words)
            return
        }
        let typed = words.last ?? ""
        // An airway or a coordinate can look like the start of a point's name. A grid reference with
        // spaces is no word of a route, so the match that was found for it is taken.
        let standsForItself = !typed.isEmpty && !typed.contains(" ")
            && (RouteAsciiInput.parseCoordinate(typed, isEarth: isEarth) != nil || (isEarth && isAirway(typed)))
        self = standsForItself && !isChosen ? .read(words) : .take(matches[highlighted])
    }
}
