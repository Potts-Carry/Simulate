import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Searches the map: places, airspace, coordinates, or a whole route typed in one line.
struct PadMapSearchBar: View {
    @Bindable var controller: FlightDeckController
    @Binding var isExpanded: Bool
    let viewportBbox: () -> (minLat: Double, minLon: Double, maxLat: Double, maxLon: Double)
    let onFocusPoint: (NavigationPoint) -> Void
    let onInspectAirspace: (InspectedAirspace) -> Void
    let onLoadRouteTokens: ([String]) -> Void
    let onOpenAccount: () -> Void

    @Environment(\.padLayoutContext) private var layoutContext
    @State private var query = ""
    @State private var found = PadMapSearchResults.Found()
    @State private var recents = PadRecentSearch.all()
    @State private var account = Account.signedOut
    @FocusState private var isFocused: Bool

    private enum Account: Equatable { case signedOut, signedIn(initial: String?) }

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            if layoutContext.isCompact, !isExpanded {
                compactButton
            } else {
                bar
            }
            if isExpanded {
                PadMapSearchResults(
                    controller: controller, query: query, found: found, recents: recents, onPick: pick,
                    onClearRecents: {
                        PadRecentSearch.clear()
                        recents = []
                    }
                )
                .frame(maxWidth: layoutContext.isCompact ? .infinity : width)
                .frame(maxHeight: min(560, max(180, layoutContext.availableHeight - 150)), alignment: .top)
                .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .onAppear(perform: readAccount)
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in readAccount() }
        .onReceive(NotificationCenter.default.publisher(for: .briefingSignInRequired)) { _ in readAccount() }
        .onChange(of: isExpanded) {
            isFocused = isExpanded
            guard isExpanded else { return }
            recents = PadRecentSearch.all()
            search()
        }
        .onChange(of: query) { search() }
    }

    // MARK: Bar

    private var width: CGFloat {
        let margins = layoutContext.isCompact
            ? layoutContext.leadingChromePadding + layoutContext.trailingChromePadding : 28
        return min(404, max(240, layoutContext.availableWidth - margins))
    }

    private var barWidth: CGFloat {
        switch layoutContext.tier {
        case .compact: .infinity
        case .medium: isExpanded ? width : 260
        case .regular: isExpanded ? width : 336
        }
    }

    private var bar: some View {
        HStack(spacing: PadStyle.Space.small) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            if isExpanded {
                TextField("Search", text: $query, prompt: Text("Airport, fix, airspace or route").foregroundStyle(.secondary))
                    .focused($isFocused)
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled()
                    .submitLabel(.search)
                    .onSubmit(pickFirst)
                Button {
                    if query.isEmpty { close() } else { query = "" }
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.secondary)
                        .frame(width: PadStyle.target, height: PadStyle.target)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(query.isEmpty ? "Close search" : "Clear search")
            } else {
                Button(action: open) {
                    Text("Search")
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padMapBarButton()
                .accessibilityHint("Finds airports, fixes, airspace and coordinates")
                accountButton
            }
        }
        .font(.padBody)
        .padMapBarText()
        .padding(.leading, PadStyle.Space.medium)
        .frame(maxWidth: barWidth, minHeight: PadMetrics.buttonSize)
        .padClearGlassRounded(cornerRadius: PadMetrics.buttonSize / 2, interactive: true)
    }

    private var compactButton: some View {
        Button(action: open) {
            Image(systemName: "magnifyingglass")
                .font(.headline)
                .frame(width: PadMetrics.buttonSize, height: PadMetrics.buttonSize)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .padMapBarButton()
        .padClearGlassCircle()
        .accessibilityLabel("Search the map")
    }

    // MARK: Account

    private var accountButton: some View {
        Button(action: onOpenAccount) {
            Group {
                if case let .signedIn(initial) = account, let initial {
                    Text(initial)
                        .font(.padDetail.weight(.semibold))
                        .frame(width: 30, height: 30)
                        .background(Color.padWell, in: Circle())
                } else {
                    Image(systemName: account == .signedOut ? "person.crop.circle" : "person.crop.circle.fill")
                        .font(.title3)
                        .foregroundStyle(.secondary)
                }
            }
            .frame(width: PadStyle.target, height: PadStyle.target)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padMapBarButton()
        .accessibilityLabel(account == .signedOut ? "Account, signed out" : "Account")
    }

    private func readAccount() {
        let store = BriefingSettingsStore()
        guard case let .cloudSession(_, subject) = store.currentAuthState() else {
            account = .signedOut
            return
        }
        let name = (store.cachedOidcIdentity()?.displayLabel ?? subject).trimmingCharacters(in: .whitespacesAndNewlines)
        account = .signedIn(initial: name.first.map { String($0).uppercased() })
    }

    // MARK: Searching

    private func open() { withAnimation(.snappy) { isExpanded = true } }

    private func close() { withAnimation(.snappy) { isExpanded = false } }

    private func search() {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            found = PadMapSearchResults.Found()
            return
        }
        let words = RouteAsciiInput.normalized(text).map { RouteAsciiInput.words(from: $0) } ?? []
        found = PadMapSearchResults.Found(
            route: words.count >= 2 ? words : nil,
            points: Array(controller.searchNavigationPoints(text, viewportBbox: viewportBbox(), limit: 12).prefix(8)),
            airspaces: text.count >= 2 && controller.primaryBody == .earth
                ? Array(controller.searchAirspaces(text, limit: 6).prefix(5)) : []
        )
    }

    private func pickFirst() {
        if let route = found.route {
            pick(.route(route))
        } else if let point = found.points.first {
            pick(.point(point))
        } else if let airspace = found.airspaces.first {
            pick(.airspace(airspace))
        }
    }

    private func pick(_ choice: PadMapSearchResults.Choice) {
        switch choice {
        case let .route(words):
            close()
            onLoadRouteTokens(words)
        case let .point(point):
            PadRecentSearch(title: point.identifier, subtitle: point.name, kind: .point, query: point.identifier).remember()
            close()
            onFocusPoint(point)
        case let .airspace(airspace):
            PadRecentSearch(
                title: airspace.name, subtitle: airspace.altitudeSummary, kind: .airspace,
                query: airspace.ident.isEmpty ? airspace.name : airspace.ident
            ).remember()
            close()
            onInspectAirspace(airspace)
        case let .recent(recent):
            query = recent.query
            search()
            if recent.kind == .airspace, let airspace = found.airspaces.first {
                pick(.airspace(airspace))
            } else if let point = found.points.first
                ?? RouteAsciiInput.parseCoordinate(recent.query, isEarth: controller.primaryBody == .earth) {
                pick(.point(point))
            }
        }
    }
}
