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

/// Plans, briefs and files a flight.
struct PadPlanSheet: View {
    @Bindable var controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var orbit: OrbitCameraState
    /// The short height leaves the map above the sheet in view.
    @Binding var height: PresentationDetent
    var initialDraftQuery = ""
    var initialTab: PadPlanTab = .route
    var onBriefingLoaded: (LeidosBriefingBundle) -> Void = { _ in }
    var onInspectPlate: (PresentedPlateRequest) -> Void = { _ in }
    var onPinnedPlateToMap: (PinnedMapPlate) -> Void = { _ in }
    var onFocusProfileFix: (VerticalProfileFixPoint, [VerticalProfileFixPoint]) -> Void = { _, _ in }
    var onShowRoute: () -> Void = {}

    @Environment(\.dismiss) private var dismiss
    @State private var tab: PadPlanTab = .route
    @State private var presented: PadPlanPresentation?
    @State private var inspectedPoint: NavigationPoint?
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
            .navigationDestination(item: $inspectedPoint, destination: pointDetails)
        }
        .onAppear { open(initialTab) }
        .onChange(of: tab) { _, tab in open(tab) }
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
                controller: controller, slot: slot, primaryMode: $primaryMode, orbit: $orbit, tab: $tab,
                presented: $presented, inspectedPoint: $inspectedPoint, draftQuery: initialDraftQuery,
                onBriefingLoaded: finish(with:), onInspectPlate: onInspectPlate, onPinPlate: pin
            )
        case .weather:
            PadPlanWeatherTab(
                controller: controller, slot: slot, layers: $layers, presented: $presented,
                onBriefingLoaded: finish(with:)
            )
        case .profile:
            PadPlanProfileTab(controller: controller, slot: slot) { fix, fixes in
                onFocusProfileFix(fix, fixes)
                dismiss()
            }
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
                PadFlightPlanListSheet(controller: controller) { record in
                    controller.activateFlightPlanRecord(record)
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

    private func pointDetails(_ point: NavigationPoint) -> some View {
        PadWaypointDetailsSheet(
            controller: controller, point: point, primaryMode: $primaryMode, orbit: mapBesidePlan,
            onInspectPlate: onInspectPlate, onPinnedPlateToMap: pin, onBanner: { _ in },
            embeddedInParentStack: true
        )
    }

    /// Moving the map to a point also uncovers the map.
    private var mapBesidePlan: Binding<OrbitCameraState> {
        Binding { orbit } set: { camera in
            orbit = camera
            height = .padPlanShort
        }
    }

    /// Filing needs a plan record; the other tabs work from the route alone.
    private func open(_ tab: PadPlanTab) {
        if self.tab != tab { self.tab = tab }
        guard tab == .file, isEarth else { return }
        do {
            try controller.ensureActiveFlightPlanRecord()
        } catch {
            notice = "This route cannot be filed yet: \(error.localizedDescription)"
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
