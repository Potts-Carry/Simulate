/// Why a chart cannot be placed on the map.
public enum PlatePinProblem: Equatable, Sendable {
    /// Only official charts of airports on Earth can be placed there, and not every kind of them.
    case notForMap
    case notDownloaded
    case notToScale
    /// The chart does not say where on Earth it is.
    case withoutPosition
}
