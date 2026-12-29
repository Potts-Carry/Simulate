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
    case point(NavigationPoint)
    case airspace(InspectedAirspace)
    /// What the flight has on the device.
    case pack
}

/// Plans, briefs and files a flight.
struct PadPlanSheet: View {
    @Bindable var controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration
    @Binding var primaryMode: PadPrimaryViewMode
    let camera: PadMapCamera
    /// The short height leaves the map above the sheet in view.
    @Binding var height: PresentationDetent
    /// Also set by a tap on the map above the sheet.
    @Binding var inspection: PadPlanInspection?
    var initialDraftQuery = ""
    var onBriefingLoaded: (LeidosBriefingBundle) -> Void = { _ in }
    var onInspectPlate: (PresentedPlateRequest) -> Void = { _ in }
    var onPinnedPlateToMap: (PinnedMapPlate) -> Void = { _ in }
    var onFocusProfileFix: (VerticalProfileFixPoint, [VerticalProfileFixPoint]) -> Void = { _, _ in }
    var onShowAirspace: (InspectedAirspace) -> Void = { _ in }
    var onShowRoute: () -> Void = {}

    @Environment(\.dismiss) private var dismiss
    @State var tab: PadPlanTab = .route
    /// Whether the cursor stands in the route field, so that a pilot who opened the plan can type at once.
    @State var startsTyping = true
    @State private var presented: PadPlanPresentation?
    @State private var notice: String?

    private var isEarth: Bool { controller.primaryBody == .earth }
    private var slot: PlanSlotId { isEarth ? controller.activeFplEditingSlot : .active }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if isEarth { header }
                content
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
            .navigationDestination(item: $inspection, destination: details)
        }
        .onChange(of: tab) { _, _ in startsTyping = false }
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
                presented: $presented, inspection: $inspection, draftQuery: initialDraftQuery,
                startsTyping: startsTyping, onBriefingLoaded: finish(with:), onInspectPlate: onInspectPlate, onPinPlate: pin
            )
        case .weather:
            PadPlanWeatherTab(
                controller: controller, slot: slot, layers: $layers, presented: $presented,
                onBriefingLoaded: finish(with:)
            )
        case .profile:
            PadPlanProfileTab(controller: controller, slot: slot, onShowAirspace: {
                onShowAirspace($0)
                height = .padPlanShort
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
            ToolbarItem(placement: .topBarTrailing) {
                PadPlanSlotMenu(controller: controller, onShowRoute: onShowRoute)
            }
        }
        ToolbarItem(placement: .confirmationAction) {
            Button("Done") { dismiss() }
        }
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
        .presentationDetents(item.isShort ? [.medium, .large] : [.large])
        .presentationDragIndicator(.visible)
    }

    @ViewBuilder
    private func details(_ inspection: PadPlanInspection) -> some View {
        switch inspection {
        case let .point(point):
            PadWaypointDetailsSheet(
                controller: controller, point: point, primaryMode: $primaryMode,
                onMoveMap: { move in
                    camera.move(to: move)
                    // The sheet uncovers the map.
                    height = .padPlanShort
                },
                onInspectPlate: onInspectPlate, onPinnedPlateToMap: pin, onBanner: { notice = $0 },
                embeddedInParentStack: true
            )
            // Another point tapped on the map takes the place of this one.
            .id(point)
        case let .airspace(airspace):
            PadAirspaceDetailSheet(airspace: airspace, embeddedInParentStack: true) {
                onShowAirspace($0)
                height = .padPlanShort
            }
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
