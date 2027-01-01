import Foundation

/// Members of one ``ChartSet`` as the lists offer them, sorted and indexed once per list. Screens
/// ask for every member on each redraw.
public struct ChartSetListing: Equatable, Sendable {
    /// Members in effect now, by title.
    public let current: [ChartSheets.Sheet]
    /// Members of the next edition, listed ahead of its effective date, by title.
    public let upcoming: [ChartSheets.Sheet]
    /// Slugs of every member, current or next edition, by title.
    public let ids: [String]
    private let currentById: [String: ChartSheets.Sheet]
    private let upcomingById: [String: ChartSheets.Sheet]
    private let areas: [String: CoverageArea]

    static let empty = ChartSetListing(current: [], upcoming: [])

    init(current: [ChartSheets.Sheet], upcoming: [ChartSheets.Sheet]) {
        self.current = current
        self.upcoming = upcoming
        var seen: Set<String> = []
        ids = (current + upcoming)
            .sorted { $0.title < $1.title }
            .compactMap { seen.insert($0.id).inserted ? $0.id : nil }
        currentById = Dictionary(current.map { ($0.id, $0) }) { first, _ in first }
        upcomingById = Dictionary(upcoming.map { ($0.id, $0) }) { first, _ in first }
        areas = currentById.merging(upcomingById) { current, _ in current }.compactMapValues {
            CoverageArea(id: $0.id, bounds: $0.bounds, coverage: $0.coverage)
        }
    }

    func current(_ id: String) -> ChartSheets.Sheet? { currentById[id] }

    func upcoming(_ id: String) -> ChartSheets.Sheet? { upcomingById[id] }

    /// Where member `id` is, when that is published.
    func area(_ id: String) -> CoverageArea? { areas[id] }
}
