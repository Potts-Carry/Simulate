import Foundation

/// What the result bar and the briefing panel show for one briefing (design-briefing-map §5.1,
/// §5.3, §7.2). Computation lives in Rust `flightdeck-briefing`.
public struct BriefingSummary: Equatable, Sendable {
    /// The five result-bar states (§5.1). Only `.normal` may show counts in colour and only
    /// `.normal` may say "no closures"; the stale states grey the counts and never make a
    /// negative claim.
    public enum State: Equatable, Sendable {
        case fetching
        case normal
        case failed(String)
        case stale(minutes: Int)
        case routeChanged
    }

    /// One airport or region group in the panel, in route order (§5.3).
    public struct Group: Equatable, Sendable, Identifiable {
        public enum Kind: Int, Comparable, Sendable {
            case departure, enroute, destination, other
            public static func < (a: Kind, b: Kind) -> Bool { a.rawValue < b.rawValue }
        }

        public let id: String
        public let kind: Kind
        public let title: String
        /// Warning and caution items: always listed one by one (§5.7 invariant).
        public let attention: [BriefingAttentionItem]
        /// Advisory and info items: folded into one line until the pilot opens it.
        public let other: [BriefingAttentionItem]
        /// `20 obstacles, 8 taxiways` for the folded line, most frequent first.
        public let otherBreakdown: String
    }

    public let state: State
    public let title: String
    public let fetchedAt: Date?
    public let warningCount: Int
    public let cautionCount: Int
    public let advisoryCount: Int
    /// Leidos `ddntm` lists closed / unsafe items at the departure and destination only.
    public let closedUnsafeCount: Int
    /// Runway-closure NOTAMs at departure or destination that are not in the closed/unsafe list.
    public let runwayClosureCount: Int
    /// Departure and destination flight categories from their METARs (`VFR`, `IFR`, …).
    public let departureCategory: String?
    public let destinationCategory: String?
    public let departureAirport: String?
    public let destinationAirport: String?
    public let groups: [Group]
    /// `No closures at departure or destination (Flight Service)` — only in `.normal` (§5.1).
    public let closureLine: String?
    /// Concise headline (~40 chars) for the highest-severity attention item — only in `.normal`.
    public let topHazardHeadline: String?

    /// Briefings older than this are stale (§5.1, tentative).
    public static let staleAfter: TimeInterval = 60 * 60

    public static func fetching(title: String = "Getting briefing…") -> BriefingSummary {
        BriefingSummary(state: .fetching, title: title)
    }

    public static func failed(_ message: String) -> BriefingSummary {
        BriefingSummary(state: .failed(message), title: "Briefing failed")
    }

    private init(state: State, title: String) {
        self.state = state
        self.title = title
        fetchedAt = nil
        warningCount = 0
        cautionCount = 0
        advisoryCount = 0
        closedUnsafeCount = 0
        runwayClosureCount = 0
        departureCategory = nil
        destinationCategory = nil
        departureAirport = nil
        destinationAirport = nil
        groups = []
        closureLine = nil
        topHazardHeadline = nil
    }

    /// - Parameters:
    ///   - currentRoute: `(departure, destination)` of the flight plan now; nil when there is none.
    ///     A briefing for another route is `.routeChanged`.
    public init(
        bundle: LeidosBriefingBundle,
        now: Date,
        currentRoute: (String, String)?,
        itemFilters: Set<BriefingItemFilter> = Set(BriefingItemFilter.allCases)
    ) {
        guard let wire = BriefingRustBridge.buildPanelSummary(
            kind: bundle.kind,
            fetchedAt: bundle.fetchedAt,
            now: now,
            currentRoute: currentRoute,
            items: bundle.attentionItems,
            itemFilters: itemFilters
        ) else {
            self = BriefingSummary(state: .failed("Briefing summary unavailable"), title: bundle.kind.displayTitle)
            return
        }
        switch wire.state.kind {
        case "routeChanged": state = .routeChanged
        case "stale": state = .stale(minutes: wire.state.minutes ?? 0)
        default: state = .normal
        }
        title = wire.title
        fetchedAt = Date(timeIntervalSince1970: wire.fetchedAtUnix)
        warningCount = wire.warningCount
        cautionCount = wire.cautionCount
        advisoryCount = wire.advisoryCount
        closedUnsafeCount = wire.closedUnsafeCount
        runwayClosureCount = wire.runwayClosureCount
        departureCategory = wire.departureCategory
        destinationCategory = wire.destinationCategory
        departureAirport = wire.departureAirport
        destinationAirport = wire.destinationAirport
        closureLine = wire.closureLine
        let mappedGroups: [Group] = wire.groups.map { g in
            let kind: Group.Kind = switch g.kind {
            case "departure": .departure
            case "destination": .destination
            case "other": .other
            default: .enroute
            }
            return Group(
                id: g.id,
                kind: kind,
                title: g.title,
                attention: g.attention,
                other: g.other,
                otherBreakdown: g.otherBreakdown
            )
        }
        groups = mappedGroups
        if state == .normal {
            let topItem = mappedGroups
                .flatMap(\.attention)
                .min { a, b in a.severity < b.severity }
            topHazardHeadline = topItem.map(Self.conciseHeadline(for:))
        } else {
            topHazardHeadline = nil
        }
    }

    private static func conciseHeadline(for item: BriefingAttentionItem) -> String {
        let trimmed = item.title.trimmingCharacters(in: .whitespacesAndNewlines)
        let raw = trimmed.isEmpty ? "\(item.code) \(item.category.rawValue.uppercased())" : trimmed
        let maxLen = 40
        guard raw.count > maxLen else { return raw }
        return String(raw.prefix(maxLen - 1)).trimmingCharacters(in: .whitespaces) + "…"
    }

    /// The group an airport badge opens (§5.3: tapping a badge jumps to that airport's group).
    public func groupId(forAirport airport: String) -> String? {
        let key = BriefingGeoJsonBuilder.airportKey(airport)
        if let dep = departureAirport, BriefingGeoJsonBuilder.airportKey(dep) == key { return "dep" }
        if let dest = destinationAirport, BriefingGeoJsonBuilder.airportKey(dest) == key { return "dest" }
        return groups.first { $0.id == key }?.id
    }
}
