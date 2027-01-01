import FlightDeckKit
import SwiftUI
import UniformTypeIdentifiers

/// The route as chips with a text field, and what can be done with the selected point.
struct PadRouteFlowEditor: View {
    @Environment(\.dynamicTypeSize) private var typeSize
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    let camera: PadMapCamera
    var initialDraftQuery: String = ""
    var autoFocusOnAppear: Bool = true
    /// Seen height of the page that the field stands on.
    var pageHeight: CGFloat = 0
    var panelNotice: Binding<PadRouteNotice?> = .constant(nil)
    var panelImportEvent: Int = 0
    /// Brings the field to this place on the page, so that what follows it is seen too.
    var onNeedsRoom: (UnitPoint) -> Void = { _ in }
    var onInspectPlate: ((PresentedPlateRequest) -> Void)? = nil
    var onPinnedPlateToMap: ((PinnedMapPlate) -> Void)? = nil
    var onInspectWaypointDetails: ((NavigationPoint) -> Void)? = nil
    var onFocusAirportProcedures: ((String) -> Void)? = nil

    @State private var draft: String = ""
    @State private var didSeedInitialQuery: Bool = false
    @State private var selectedIndex: Int?
    /// Where typed points go; `Int.max` means the end, however long the route becomes.
    @State private var insertionIndex: Int = Int.max
    @State private var highlightedMatchIndex: Int = 0
    @State private var userNavigatedMatches: Bool = false
    @State private var notice: PadRouteNotice?
    /// A message stays only while the route it is about is shown.
    @State private var noticeSlot: PlanSlotId = .active
    @State private var isFileImporterPresented: Bool = false
    @State private var editedWaypointItem: EditedRouteWaypointItem?
    @State private var isClearConfirmPresented: Bool = false
    @State private var interceptIsMagnetic: Bool = true
    @State private var fieldPlace = PadRouteFieldPlace()

    var body: some View {
        let waypoints = slotWaypoints
        PadSection(title, note: length) {
            if editingSlot == .active, controller.panelStatus.panelGuidance.obs == nil,
               let guidance = controller.panelStatus.panelGuidance.text {
                PadPanelRow(text: guidance, stale: controller.panelStatus.panelGuidance.stale)
            }
            conditions
            let matches = searchMatches
            inputField(waypoints)
                .id(PadPlanAnchor.route)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .scrollView) } action: { fieldPlace.frame = $0 }
                .onChange(of: PadRouteFieldFollower(hasMatches: !matches.isEmpty, selected: selectedIndex)) {
                    makeRoom(for: $1)
                }
            PadRouteUnreadParts(text: unreadText, waypoints: waypoints) { part in
                controller.applyFlightPlanAction(.removeUnreadPart(part), to: editingSlot)
                notice = nil
            }
            if editingSlot == .active, controller.primaryBody == .earth, let line = controller.panelRouteDifference {
                Text(line)
                    .font(.padNote)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, PadStyle.Space.large)
                    .padding(.bottom, PadStyle.Space.medium)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let notice {
                message(notice)
            } else if waypoints.isEmpty, draft.isEmpty, controller.primaryBody == .earth {
                message(.note("For example KEWR SBJ V3 MXE N51. For an altitude add @, as in SBJ@4000."))
            }
            if !matches.isEmpty {
                PadDivider()
                matchList(matches, waypoints: waypoints)
            } else if let index = selectedIndex, waypoints.indices.contains(index) {
                PadDivider()
                inspector(index: index, waypoints: waypoints)
            }
        } accessory: {
            accessory(waypoints)
        }
        .onAppear(perform: seedDraft)
        .onChange(of: draft) { _, _ in
            highlightedMatchIndex = 0
            userNavigatedMatches = false
        }
        .onChange(of: controller.activeFplEditingSlot) { _, slot in
            selectedIndex = nil
            insertionIndex = Int.max
            if slot != noticeSlot { notice = nil }
        }
        .onChange(of: controller.panelSyncNote) { previous, report in
            if let answer = PadRouteNotice.panelAnswer(report) {
                show(answer)
            } else if notice == PadRouteNotice.panelAnswer(previous) {
                notice = nil
            }
        }
        .onChange(of: panelNotice.wrappedValue) { _, incoming in
            guard let incoming else { return }
            show(incoming)
            panelNotice.wrappedValue = nil
        }
        .onChange(of: panelImportEvent) { _, _ in
            selectedIndex = nil
            insertionIndex = Int.max
        }
        .onChange(of: notice) { _, notice in
            guard let notice else { return }
            AccessibilityNotification.Announcement(notice.text).post()
        }
        .fileImporter(
            isPresented: $isFileImporterPresented,
            allowedContentTypes: [
                UTType(filenameExtension: "fpl") ?? .xml,
                UTType(filenameExtension: "gpx") ?? .xml,
                .xml,
                .plainText,
            ],
            allowsMultipleSelection: false,
            onCompletion: importFile
        )
        .sheet(item: $editedWaypointItem) { item in
            PadWaypointRouteEditSheet(controller: controller, waypointId: item.waypointId)
                .padSheetHeights([.medium, .large])
                .presentationDragIndicator(.visible)
        }
        .alert("Clear the \(slotName) route?", isPresented: $isClearConfirmPresented) {
            Button("Clear route", role: .destructive, action: clearRoute)
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(
                "This removes \(PadRouteWords.points(slotWaypoints.count))."
                    + (isAirborne ? " The aircraft appears to be flying." : "")
            )
        }
    }

    // MARK: - Slot

    private var editingSlot: PlanSlotId {
        controller.primaryBody == .earth ? controller.activeFplEditingSlot : .active
    }

    private var slotName: String { PadRouteWords.slot(editingSlot).lowercased() }

    private var slotWaypoints: [FlightPlanWaypoint] {
        editingSlot == .active ? controller.flightPlanWaypoints : controller.waypoints(for: editingSlot)
    }

    private var slotDistanceNm: Double {
        editingSlot == .active
            ? controller.totalFlightPlanDistanceNm
            : (controller.compiledRoute(for: editingSlot)?.totalDistanceNm ?? 0.0)
    }

    private var effectiveInsertionIndex: Int {
        min(max(insertionIndex, 0), slotWaypoints.count)
    }

    private var isAirborne: Bool {
        (controller.latestFrame?.ownship.groundSpeedKt ?? 0.0) >= 25.0
    }

    private func replaceSlotWaypoints(_ updated: [FlightPlanWaypoint]) {
        controller.replaceWaypoints(of: editingSlot, with: updated)
    }

    /// The parts of the route text that no point stands for.
    private var unreadText: UnreadRouteText {
        editingSlot == .active
            ? controller.flightPlanState.unread
            : (controller.compiledRoute(for: editingSlot)?.unread ?? UnreadRouteText())
    }

    private func seedDraft() {
        guard !didSeedInitialQuery, !initialDraftQuery.isEmpty else { return }
        didSeedInitialQuery = true
        if let normalized = RouteAsciiInput.normalized(initialDraftQuery) {
            draft = normalized.trimmingCharacters(in: .whitespaces)
        }
    }

    // MARK: - Title line

    private var title: String {
        editingSlot == .active ? "Route" : "\(PadRouteWords.slot(editingSlot)) route"
    }

    /// Under the card, because the title line has no room for it in a narrow window.
    private var length: String? {
        guard slotDistanceNm > 0.1 else { return nil }
        return "\(PadRouteWords.distance(slotDistanceNm)), \(PadRouteWords.points(slotWaypoints.count))"
    }

    private func accessory(_ waypoints: [FlightPlanWaypoint]) -> some View {
        HStack(spacing: 0) {
            if !typeSize.isAccessibilitySize {
                Button(action: undo) { PadRouteHeaderSymbol(name: "arrow.uturn.backward") }
                    .disabled(!controller.canUndoFlightPlan)
                    .accessibilityLabel("Undo route change")
                Button(action: redo) { PadRouteHeaderSymbol(name: "arrow.uturn.forward") }
                    .disabled(!controller.canRedoFlightPlan)
                    .accessibilityLabel("Redo route change")
            }
            PadRouteActionsMenu(
                controller: controller,
                waypoints: waypoints,
                isActiveRoute: editingSlot == .active,
                includesHistory: typeSize.isAccessibilitySize,
                selectedIndex: $selectedIndex,
                insertionIndex: $insertionIndex,
                onNotice: show,
                onUndo: undo,
                onRedo: redo,
                onReverse: reverse,
                onImportFile: { isFileImporterPresented = true },
                onClear: clearOrAsk
            )
        }
        .tint(PadTheme.accent)
    }

    // MARK: - Field

    /// What limits editing right now, above the field it limits.
    @ViewBuilder
    private var conditions: some View {
        if editingSlot != .active {
            PadStatusLabel(status: .note, text: "Points added or removed here do not change the active route.")
                .padRow()
            PadDivider()
        }
        if controller.primaryBody == .earth, !controller.isEarthNavdataUsable {
            PadStatusLabel(
                status: .stop,
                text: "Navigation data \(PadRouteWords.problem(controller.earthNavdataValidity)). "
                    + "Get the current cycle in Downloads. Until then only coordinates can be entered."
            )
            .padRow()
            PadDivider()
        }
    }

    private func show(_ message: PadRouteNotice) {
        notice = message
        noticeSlot = editingSlot
    }

    private func message(_ notice: PadRouteNotice) -> some View {
        PadStatusLabel(status: notice.status, text: notice.text)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.medium)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
    }

    private var placeholder: String {
        if !slotWaypoints.isEmpty { return "Add a point" }
        // The long forms do not fit at the accessibility sizes.
        if typeSize.isAccessibilitySize { return "Type a route" }
        return controller.primaryBody == .earth ? "Airport, navaid, fix or airway" : "Landmark or coordinates"
    }

    private func inputField(_ waypoints: [FlightPlanWaypoint]) -> some View {
        PadRouteInputField(
            waypoints: waypoints,
            activeWaypointIndex: editingSlot == .active ? controller.activeWaypointIndex : -1,
            autoFocusOnAppear: autoFocusOnAppear,
            typeSize: typeSize,
            placeholder: placeholder,
            pageHeight: pageHeight,
            selectedIndex: $selectedIndex,
            insertionIndex: $insertionIndex,
            draft: $draft,
            onReorder: reorder,
            onDeleteAt: { delete(at: $0) },
            onCommitTokens: { commit($0, typing: $1) },
            onArrowUp: { moveUp() },
            onArrowDown: { moveDown() },
            onTabKey: { _ = finishEntry() },
            onReturnKey: finishWithReturn,
            onEscapeKey: cancelWithEscape,
            onUndoRoute: undo,
            onRedoRoute: redo,
            onRejectNonAscii: {
                show(.caution(
                    "That character has no use in a route. Type identifiers, coordinates, or an altitude after @."
                ))
            }
        )
    }

    private func makeRoom(for follower: PadRouteFieldFollower) {
        let field = fieldPlace.frame
        if let top = RouteFieldScroll.topOnPage(
            field: field.minY ... field.maxY, page: pageHeight, room: follower.height
        ) {
            fieldPlace.moved = (from: fieldPlace.moved?.from ?? field.minY, to: top)
            move(fieldTo: top)
        } else if follower.height == 0, let moved = fieldPlace.moved {
            fieldPlace.moved = nil
            // Undo is above the field. Where the pilot has scrolled to since is left alone.
            if abs(field.minY - moved.to) < 8 { move(fieldTo: moved.from) }
        }
    }

    private func move(fieldTo top: CGFloat) {
        let free = pageHeight - fieldPlace.frame.height
        onNeedsRoom(UnitPoint(x: 0.5, y: abs(free) < 1 ? 0 : top / free))
    }

    // MARK: - Selected point

    private func inspector(index: Int, waypoints: [FlightPlanWaypoint]) -> some View {
        let waypoint = waypoints[index]
        let active = editingSlot == .active ? controller.activeWaypointIndex : -1
        return PadRoutePointInspector(
            controller: controller,
            waypoint: waypoint,
            previous: index > 0 ? waypoints[index - 1] : nil,
            isOnActiveRoute: editingSlot == .active,
            state: PadRouteChipState(index: index, activeIndex: active, selectedIndex: index, count: waypoints.count),
            interceptIsMagnetic: $interceptIsMagnetic,
            onNotice: show,
            onShowOnMap: {
                camera.move(to: PadMapCameraMove(place: MapPlace(waypoint), zoom: max(camera.zoom, 9.6)))
                primaryMode = .map
            },
            onRemove: { delete(at: index) },
            onEdit: { editedWaypointItem = EditedRouteWaypointItem(waypointId: waypoint.id) },
            onInspectPlate: onInspectPlate,
            onPinnedPlateToMap: onPinnedPlateToMap,
            onInspectDetails: onInspectWaypointDetails,
            onFocusProcedures: onFocusAirportProcedures
        )
    }

    // MARK: - Editing

    /// Keeps the insertion place inside a route that became shorter.
    private func clampInsertionIndex(to count: Int) {
        if insertionIndex != Int.max, insertionIndex >= count {
            insertionIndex = Int.max
        }
    }

    private func reorder(_ reordered: [FlightPlanWaypoint]) {
        replaceSlotWaypoints(reordered)
        selectedIndex = nil
        clampInsertionIndex(to: reordered.count)
        notice = nil
    }

    private func delete(at index: Int) {
        let waypoints = slotWaypoints
        guard waypoints.indices.contains(index) else { return }
        if editingSlot == .active {
            controller.removeFlightPlanWaypoint(id: waypoints[index].id)
        } else {
            controller.applyFlightPlanAction(.removeWaypointAtIndex(index), to: editingSlot)
        }
        selectedIndex = nil
        if insertionIndex != Int.max {
            if index < insertionIndex {
                insertionIndex = max(0, insertionIndex - 1)
            }
            clampInsertionIndex(to: waypoints.count - 1)
        }
        notice = nil
    }

    private func undo() {
        selectedIndex = nil
        if controller.undoFlightPlanEdit() {
            clampInsertionIndex(to: slotWaypoints.count)
            notice = nil
        }
    }

    private func redo() {
        selectedIndex = nil
        if controller.redoFlightPlanEdit() {
            clampInsertionIndex(to: slotWaypoints.count)
            notice = nil
        }
    }

    private func reverse() {
        selectedIndex = nil
        let left = controller.reverseRoute(of: editingSlot)
        clampInsertionIndex(to: slotWaypoints.count)
        notice = left.isEmpty
            ? nil
            : .caution("The reversed route does not have \(left.joined(separator: ", ")). Choose the procedures for this direction.")
    }

    private func clearOrAsk() {
        if slotWaypoints.count >= 2 || isAirborne {
            isClearConfirmPresented = true
        } else {
            clearRoute()
        }
    }

    private func clearRoute() {
        selectedIndex = nil
        insertionIndex = Int.max
        draft = ""
        notice = nil
        if editingSlot == .active {
            controller.clearFlightPlan()
        } else {
            controller.applyFlightPlanAction(.clearAll, to: editingSlot)
        }
    }

    private func importFile(_ result: Result<[URL], any Error>) {
        switch result {
        case .success(let urls):
            guard let url = urls.first else { return }
            selectedIndex = nil
            insertionIndex = Int.max
            show(.imported(controller.importExternalFlightPlan(from: url), isActiveRoute: editingSlot == .active))
        case .failure(let error):
            show(.caution("The file was not imported. \(error.localizedDescription)"))
        }
    }

    // MARK: - Matches

    private var searchMatches: [NavigationPoint] {
        let typed = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty else { return [] }
        let lastWord = RouteAsciiInput.words(from: typed).last ?? typed
        let ident = RouteAsciiInput.splitWaypointAndAltitude(lastWord).baseIdent
        guard !ident.isEmpty else { return [] }
        return controller.searchNavigationPoints(ident, limit: 7)
    }

    private func clampedHighlight(in matches: [NavigationPoint]) -> Int {
        min(max(highlightedMatchIndex, 0), max(matches.count - 1, 0))
    }

    private func matchList(_ matches: [NavigationPoint], waypoints: [FlightPlanWaypoint]) -> some View {
        let place = effectiveInsertionIndex
        let reference = place > 0 ? waypoints[place - 1] : waypoints.first
        let latitude = reference?.latitudeDeg ?? controller.latestFrame?.ownship.latitudeDeg
        let longitude = reference?.longitudeDeg ?? controller.latestFrame?.ownship.longitudeDeg
        let radius = controller.bodyParameters.renderRadiusMeters
        let replaced = selectedIndex.flatMap { waypoints.indices.contains($0) ? waypoints[$0].ident : nil }
        return PadRouteMatchList(
            matches: matches.map { point in
                var distance: Double?
                if let latitude, let longitude {
                    distance = RouteLegMetrics.between(
                        lat1Deg: latitude,
                        lon1Deg: longitude,
                        lat2Deg: point.latitudeDeg,
                        lon2Deg: point.longitudeDeg,
                        radiusMeters: radius
                    ).distanceNauticalMiles
                }
                return PadRouteMatchList.Match(point: point, distanceNm: distance)
            },
            highlightedIndex: clampedHighlight(in: matches),
            replacedIdent: replaced,
            onPick: take
        )
    }

    private func stepHighlight(by delta: Int) -> Bool {
        let matches = searchMatches
        guard !matches.isEmpty else { return false }
        highlightedMatchIndex = (highlightedMatchIndex + delta + matches.count) % matches.count
        userNavigatedMatches = true
        return true
    }

    // MARK: - Keys

    private func moveUp() -> Bool {
        if stepHighlight(by: -1) { return true }
        guard draft.isEmpty else { return false }
        selectedIndex = nil
        insertionIndex = 0
        return true
    }

    private func moveDown() -> Bool {
        if stepHighlight(by: 1) { return true }
        guard draft.isEmpty else { return false }
        selectedIndex = nil
        insertionIndex = Int.max
        return true
    }

    /// Puts what stands in the field into the route. Returns whether there was anything.
    private func finishEntry() -> Bool {
        let matches = searchMatches
        let entry = RouteFieldEntry(
            finishing: draft, matches: matches, highlighted: clampedHighlight(in: matches),
            isChosen: userNavigatedMatches, isEarth: controller.primaryBody == .earth, isAirway: Self.isAirway
        )
        switch entry {
        case .take(let point): take(point)
        case .read(let words): commit(words)
        case nil: return false
        }
        return true
    }

    private func finishWithReturn() -> Bool {
        if finishEntry() { return true }
        guard selectedIndex != nil else { return false }
        selectedIndex = nil
        return true
    }

    private func cancelWithEscape() -> Bool {
        if selectedIndex != nil {
            selectedIndex = nil
            return true
        }
        if !draft.isEmpty {
            draft = ""
            return true
        }
        return false
    }

    // MARK: - Adding points

    private static func isAirway(_ word: String) -> Bool {
        CifpProcedureDatabase.shared.lookupAirway(word) != nil
    }

    /// Adds a match at the insertion place, or puts it in the place of the selected point.
    private func take(_ point: NavigationPoint) {
        let words = RouteAsciiInput.words(from: draft)
        var unread = Array(words.dropLast())
        var missing: String?
        var added = FlightPlanWaypoint(point: point)
        if let altitude = RouteAsciiInput.splitWaypointAndAltitude(words.last ?? "").constraint {
            added.altitudeConstraint = altitude
            added.altitudeConstraintTag = altitude.conciseLabel
        }
        let route = slotWaypoints
        if let selected = selectedIndex, route.indices.contains(selected) {
            var updated = route
            updated[selected] = FlightPlanWaypoint(
                id: updated[selected].id,
                point: point,
                altitudeConstraintTag: added.altitudeConstraintTag,
                altitudeConstraint: added.altitudeConstraint
            )
            replaceSlotWaypoints(updated)
            selectedIndex = nil
        } else {
            let place = effectiveInsertionIndex
            let read = controller.readRoute(.picked(added, after: unread, into: route, at: place))
            replaceSlotWaypoints(read.waypoints)
            moveInsertionIndex(from: place, by: slotWaypoints.count - route.count, count: slotWaypoints.count)
            unread = read.unresolved
            missing = read.missingPointsNote
        }
        draft = FlightPlanRustBridge.routeFieldText(unread: unread)
        notice = nil
        let cautions = [unread.isEmpty ? nil : FlightPlanRustBridge.describeUnresolved(unread), missing]
        let caution = cautions.compactMap { $0 }.joined(separator: " ")
        if !caution.isEmpty { show(.caution(caution)) }
    }

    /// Reads finished words into the route. `open` is the word that is still being typed after them.
    /// Returns the text that stays in the field.
    @discardableResult
    private func commit(_ tokens: [String], typing open: String = "") -> String {
        if controller.primaryBody == .earth, !controller.isEarthNavdataUsable,
           tokens.contains(where: { RouteAsciiInput.parseCoordinate($0, isEarth: true) == nil }) {
            show(.caution("Identifiers cannot be looked up without current navigation data. Coordinates can."))
            return open
        }

        let place = effectiveInsertionIndex
        let previousCount = slotWaypoints.count
        let read = controller.appendTokens(tokens, to: editingSlot, at: place)
        let unresolved = read.unresolved
        let count = slotWaypoints.count
        moveInsertionIndex(from: place, by: count - previousCount, count: count)

        let left = FlightPlanRustBridge.routeFieldText(unread: unresolved, open: open)
        draft = left
        if unresolved.isEmpty, let missing = read.missingPointsNote {
            show(.caution(missing))
        } else if unresolved.isEmpty {
            notice = nil
            let sources = read.note.map { PadRouteWords.expanded($0, of: tokens) } ?? []
            if !sources.isEmpty {
                let added = PadRouteWords.points(max(count - previousCount, 0))
                show(.good("Added \(added) from \(sources.joined(separator: ", "))."))
            }
        } else if editingSlot == .active, controller.primaryBody == .earth, !controller.isCifpUsable,
                  unresolved.contains(where: Self.isAirway) {
            show(.caution(
                "Airways and procedures \(PadRouteWords.problem(controller.cifpValidity)). "
                    + "Get the current cycle in Downloads."
            ))
        } else {
            let cautions = [FlightPlanRustBridge.describeUnresolved(unresolved), read.missingPointsNote]
            show(.caution(cautions.compactMap { $0 }.joined(separator: " ")))
        }
        return left
    }

    private func moveInsertionIndex(from place: Int, by added: Int, count: Int) {
        guard insertionIndex != Int.max else { return }
        let next = min(max(place + added, 0), count)
        insertionIndex = next >= count ? Int.max : next
    }
}

/// Where the field stands on its page. It changes with every step of a scroll, which must not evaluate the editor.
private final class PadRouteFieldPlace {
    var frame = CGRect.zero
    /// Set while the page is scrolled for what follows the field.
    var moved: (from: CGFloat, to: CGFloat)?
}

/// What stands below the field.
private struct PadRouteFieldFollower: Equatable {
    var hasMatches: Bool
    var selected: Int?

    var height: CGFloat {
        if hasMatches { return RouteFieldScroll.below }
        return selected == nil ? 0 : RouteFieldScroll.belowSelection
    }
}
