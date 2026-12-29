/// The files of charts and terrain that a map is drawn from. They come one by one while the pilot looks at the
/// map, so each has to take its place on the map that stands there.
public struct MapSheets: Equatable, Sendable {
    /// The list of all chart sheets, draped over the terrain.
    public var drapedUrl: String?
    /// The chart sheets that are drawn flat.
    public var flatPaths: [String]
    /// Goes up with every terrain file that comes or goes.
    public var terrainRevision: UInt64
    /// The most detailed terrain there is, from the files or online.
    public var terrainMaxZoom: Int

    public init(drapedUrl: String?, flatPaths: [String], terrainRevision: UInt64, terrainMaxZoom: Int) {
        self.drapedUrl = drapedUrl
        self.flatPaths = flatPaths
        self.terrainRevision = terrainRevision
        self.terrainMaxZoom = terrainMaxZoom
    }

    public enum Change: Equatable, Sendable {
        /// The map stays, and these charts replace the ones on it. Nil leaves them as they are.
        case charts(drapedUrl: String?, flatPaths: [String]?)
        /// The style of the map is another one, so the map has to be made anew.
        case style
    }

    /// What a map that is drawn from these files needs in order to be drawn from `next`.
    public func change(to next: MapSheets) -> Change {
        let hasChart = (drapedUrl != nil, !flatPaths.isEmpty)
        // Over paper the style leaves out what the paper covers.
        guard hasChart == (next.drapedUrl != nil, !next.flatPaths.isEmpty) else { return .style }
        // The map asks for no tiles above the zoom it was made with. One address answers for all terrain, so
        // files of the same detail change nothing.
        guard next.terrainRevision == terrainRevision || next.terrainMaxZoom <= terrainMaxZoom else { return .style }
        return .charts(
            drapedUrl: next.drapedUrl == drapedUrl ? nil : next.drapedUrl,
            flatPaths: next.flatPaths == flatPaths ? nil : next.flatPaths
        )
    }

    /// The files after `charts` have taken their place on the map, which keeps the detail of its terrain.
    public func replaced(by next: MapSheets) -> MapSheets {
        var sheets = next
        sheets.terrainMaxZoom = terrainMaxZoom
        return sheets
    }
}
