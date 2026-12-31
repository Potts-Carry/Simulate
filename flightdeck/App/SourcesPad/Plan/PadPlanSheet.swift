import FlightDeckKit
import SwiftUI

/// Parts of the plan sheet, in the order a flight is prepared.
enum PadPlanTab: String, CaseIterable, Identifiable {
    case route, weather, profile, file

    var id: String { rawValue }

    var title: String {
        switch self {
        case .route: "Route"
        case .weather: "Weather"
        case .profile: "Profile"
        case .file: "File"
        }
    }
}

/// Another sheet opened from the plan sheet.
enum PadPlanPresentation: Identifiable {
    case savedPlans, pilot, aircraft, account
    case waypoint(UUID)

    var id: String {
        switch self {
        case .savedPlans: "savedPlans"
        case .pilot: "pilot"
        case .aircraft: "aircraft"
        case .account: "account"
        case let .waypoint(id): id.uuidString
        }
    }
}

/// What the pilot looks at without leaving the plan. The way back leads to the plan.
enum PadPlanInspection: Hashable {
    /// Something on the map.
    case visit(PadMapVisit)
    /// What the flight has on the device.
    case pack

    var visit: PadMapVisit? {
        if case let .visit(visit) = self { visit } else { nil }
    }
}

/// Plans, briefs and files a flight.
struct PadPlanSheet: View {
    @Bindable var controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration
    @Binding var primaryMode: PadPrimaryViewMode
    let camera: PadMapCamera
    /// The short sheet leaves the map above it in view.
    @Binding var isTall: Bool
    /// Also set by a tap on the map above the sheet.
    @Binding var inspection: PadPlanInspection?
    var initialDraftQuery = ""
    var onBriefingLoaded: (LeidosBriefingBundle) -> Void = { _ in }
    var onInspectPlate: (PresentedPlateRequest) -> Void = { _ in }
    var onPinnedPlateToMap: (PinnedMapPlate) -> Void = { _ in }
    var onFocusProfileFix: (VerticalProfileFixPoint, [VerticalProfileFixPoint]) -> Void = { _, _ in }
    var onShowRoute: () -> Void = {}

    @Environment(\.dismiss) private var dismiss
    @State var tab: PadPlanTab = .route
    /// Whether the cursor stands in the route field, so that a pilot who opened the plan can type at once.
    @State var startsTyping = true
    @State private var presented: PadPlanPresentation?
    @State private var notice: String?
    @State private var panelNotice: PadRouteNotice?
    @State private var panelImportEvent: Int = 0

    private var isEarth: Bool { controller.primaryBody == .earth }
    private var slot: PlanSlotId { isEarth ? controller.activeFplEditingSlot : .active }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if isEarth {
                    header
                    PadPanelRouteNotice(controller: controller)
                }
                content
            }
            .padReadableGrey()
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
            .navigationDestination(item: $inspection, destination: details)
        }
        .onChange(of: tab) { _, _ in startsTyping = false }
        .onChange(of: controller.panelSyncNote) { previous, report in
            if panelNotice == PadRouteNotice.panelAnswer(previous) { panelNotice = nil }
            if tab != .route, let answer = PadRouteNotice.panelAnswer(report) { panelNotice = answer }
        }
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
            controller.reloadUserFilingStore()
        }
        .sheet(item: $presented, content: sheet)
    }

    private var title: String {
        let points = controller.waypoints(for: slot).prefix { !$0.isMissedApproach }
        guard points.count >= 2, let first = points.first, let last = points.last else { return "Flight plan" }
        return "\(first.ident) → \(last.ident)"
    }

    private var header: some View {
        VStack(spacing: PadStyle.Space.small) {
            Picker("Part of the plan", selection: $tab) {
                ForEach(PadPlanTab.allCases) { Text($0.title).tag($0) }
            }
            .pickerStyle(.segmented)
            PadPlanSlotPicker(controller: controller)
            if let notice {
                HStack {
                    PadStatusLabel(status: .note, text: notice)
                    Spacer()
                    Button { self.notice = nil } label: {
                        Image(systemName: "xmark").frame(width: PadStyle.target, height: PadStyle.target)
                    }
                    .foregroundStyle(.secondary)
                    .accessibilityLabel("Dismiss message")
                }
            } else if tab != .route, let panelNotice {
                HStack {
                    PadStatusLabel(status: panelNotice.status, text: panelNotice.text)
                    Spacer()
                    Button { self.panelNotice = nil } label: {
                        Image(systemName: "xmark").frame(width: PadStyle.target, height: PadStyle.target)
                    }
                    .foregroundStyle(.secondary)
                    .accessibilityLabel("Dismiss message")
                }
            }
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.bottom, PadStyle.Space.small)
    }

    @ViewBuilder
    private var content: some View {
        switch tab {
        case .route:
            PadPlanRouteTab(
                controller: controller, slot: slot, primaryMode: $primaryMode, camera: camera, tab: $tab,
                presented: $presented, inspection: $inspection, panelNotice: $panelNotice,
                panelImportEvent: panelImportEvent, draftQuery: initialDraftQuery,
                startsTyping: startsTyping, onBriefingLoaded: finish(with:), onInspectPlate: onInspectPlate, onPinPlate: pin
            )
        case .weather:
            PadPlanWeatherTab(
                controller: controller, slot: slot, layers: $layers, presented: $presented,
                onBriefingLoaded: finish(with:)
            )
        case .profile:
            PadPlanProfileTab(controller: controller, slot: slot, onOpen: {
                inspection = .visit(PadMapVisit(.airspace($0)))
            }, onFocusFix: { fix, fixes in
                onFocusProfileFix(fix, fixes)
                dismiss()
            })
        case .file:
            PadIcaoFlightPlanFormContent(
                controller: controller, onNotice: { notice = $0 },
                onBriefingLoaded: finish(with:)
            )
        }
    }

    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .topBarLeading) {
            Button("Saved plans", systemImage: "folder") { presented = .savedPlans }
        }
        if isEarth {
            ToolbarItem(placement: .topBarLeading) {
                PadPanelTransferMenu(
                    controller: controller,
                    onNotice: { panelNotice = $0 },
                    onImportedFromPanel: { panelImportEvent &+= 1 }
                )
            }
            ToolbarItem(placement: .topBarTrailing) {
                PadPlanSlotMenu(controller: controller, onShowRoute: onShowRoute)
            }
        }
        PadCloseItem { dismiss() }
    }

    @ViewBuilder
    private func sheet(_ item: PadPlanPresentation) -> some View {
        Group {
            switch item {
            case .savedPlans:
                PadFlightPlanListSheet(controller: controller) {
                    presented = nil
                    tab = .route
                }
            case .pilot: PadPilotProfileSheet(controller: controller)
            case .aircraft: PadVehicleEditorSheet(controller: controller)
            case .account: PadBriefingCredentialSheet(controller: controller)
            case let .waypoint(id): PadWaypointRouteEditSheet(controller: controller, waypointId: id)
            }
        }
        .padSheetHeights(item.isShort ? [.medium, .large] : [.large])
        .presentationDragIndicator(.visible)
    }

    @ViewBuilder
    private func details(_ inspection: PadPlanInspection) -> some View {
        switch inspection {
        case let .visit(visit):
            PadMapSubjectView(controller: controller, visit: visit, isInPlan: true, actions: PadMapSubjectActions(
                visit: Binding { self.inspection?.visit } set: { self.inspection = $0.map(PadPlanInspection.visit) },
                moveMap: { move in
                    primaryMode = .map
                    camera.move(to: move)
                    // The sheet uncovers the map.
                    isTall = false
                },
                showPlate: onInspectPlate, pinPlate: pin, say: { notice = $0 }
            ))
        case .pack:
            PadFlightPackView(controller: controller) { presented = .account }
        }
    }

    private func finish(with briefing: LeidosBriefingBundle) {
        onBriefingLoaded(briefing)
        dismiss()
    }

    private func pin(_ plate: PinnedMapPlate) {
        onPinnedPlateToMap(plate)
        dismiss()
    }
}

extension PadPlanPresentation {
    var isShort: Bool {
        if case .waypoint = self { return true }
        return false
    }
}
