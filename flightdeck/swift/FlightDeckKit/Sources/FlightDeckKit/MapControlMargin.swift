/// How far the controls that float over the map stand from the edges of the window.
public enum MapControlMargin {
    /// Points at an edge where the system needs no room, as in Apple Maps on iPad.
    public static let standard = 16.0

    /// What to add inside the safe area at one edge. It is negative where the system puts bars outside of that.
    ///
    /// The margin and the room that the system needs are not added up. The larger of them counts.
    ///
    /// - Parameters:
    ///   - safeArea: How far the safe area reaches in from the edge.
    ///   - barPlace: How far from the edge the system puts a bar. Where it does not say, the safe area counts.
    public static func insideSafeArea(_ safeArea: Double, barPlace: Double?) -> Double {
        max(standard, barPlace ?? safeArea) - safeArea
    }
}
