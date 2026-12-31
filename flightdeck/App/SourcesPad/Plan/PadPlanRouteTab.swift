import FlightDeckKit
import SwiftUI

/// Where on the route tab a finding or a button leads.
enum PadPlanAnchor: Hashable { case route, flight, cruise, fuel, procedures }

/// Builds the route and shows what it takes to fly it.
struct PadPlanRouteTab: View {
    @Bindable var controller: FlightDeckController
    let slot: PlanSlotId
    @Binding var primaryMode: PadPrimaryViewMode
    let camera: PadMapCamera
    @Binding var tab: PadPlanTab
    @Binding var presented: PadPlanPresentation?
    @Binding var inspection: PadPlanInspection?
    @Binding var panelNotice: PadRouteNotice?
    let panelImportEvent: Int
    let draftQuery: String
    let startsTyping: Bool
    let onBriefingLoaded: (LeidosBriefingBundle) -> Void
    let onInspectPlate: (PresentedPlateRequest) -> Void
    let onPinPlate: (PinnedMapPlate) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var procedureAirport: String?
    @State private var pageHeight: CGFloat = 0

    private var isEarth: Bool { controller.primaryBody == .earth }
    private var hasRoute: Bool { controller.waypoints(for: slot).count >= 2 }

    var body: some View {
        ScrollViewReader { scroller in
            ScrollView {
                // Lazy, so that an edit lays out what is seen and not the whole plan while the map moves.
                LazyVStack(alignment: .leading, spacing: PadStyle.Space.section) {
                    slotSection
                    // First, so that the field and what it finds are seen above the keyboard.
                    routeEditor(scroller)
                    if isEarth, slot == .active { PadPanelSetAside(points: controller.panelSetAside) }
                    if isEarth, hasRoute { PadPlanSummary(controller: controller, slot: slot) }
                    if isEarth, hasRoute { planSections(scroller) }
                    if !controller.waypoints(for: slot).isEmpty {
                        PadPlanNavLogSection(
                            controller: controller, slot: slot, presented: $presented,
                            onInspect: { inspection = .visit(PadMapVisit(.point($0))) }
                        )
                    }
                    if slot == .active, hasRoute, isEarth {
                        PadPlanGuidanceSection(controller: controller)
                    }
                    if isEarth, slot == .active { procedures }
                    if isEarth, slot == .active, hasRoute {
                        PadPlanRunwaySection(controller: controller, onShow: show)
                    }
                    PadPlanSavedRoutesSection(
                        controller: controller, camera: camera, primaryMode: $primaryMode
                    )
                }
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.vertical, PadStyle.Space.medium)
            }
            .safeAreaInset(edge: .top, spacing: 0) {
                let guidance = controller.panelStatus.panelGuidance
                if slot == .active, isEarth, guidance.obs != nil, let text = guidance.text {
                    PadPanelRow(text: text, stale: guidance.stale)
                }
                if slot == .active, isEarth, controller.flightPlanWaypoints.isEmpty, let hold = guidance.hold {
                    PadPanelRow(text: hold.text, stale: hold.stale)
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .onGeometryChange(for: CGFloat.self) { $0.size.height.rounded() } action: { pageHeight = $0 }
        }
    }

    @ViewBuilder
    private var slotSection: some View {
        if slot == .standby, let standby = controller.authoritativePlanRecord?.standby {
            PadPlanStandbySection(controller: controller, standby: standby)
        } else if slot.isAlternate {
            PadPlanAlternateSection(controller: controller, slot: slot)
        }
    }

    private func routeEditor(_ scroller: ScrollViewProxy) -> some View {
        PadRouteFlowEditor(
            controller: controller,
            primaryMode: $primaryMode,
            camera: camera,
            initialDraftQuery: draftQuery,
            autoFocusOnAppear: startsTyping,
            pageHeight: pageHeight,
            panelNotice: $panelNotice,
            panelImportEvent: panelImportEvent,
            onNeedsRoom: { place in withAnimation { scroller.scrollTo(PadPlanAnchor.route, anchor: place) } },
            onInspectPlate: onInspectPlate,
            onPinnedPlateToMap: onPinPlate,
            onInspectWaypointDetails: { inspection = .visit(PadMapVisit(.point($0))) },
            onFocusAirportProcedures: { airport in
                procedureAirport = airport
                withAnimation { scroller.scrollTo(PadPlanAnchor.procedures, anchor: .top) }
            }
        )
    }

    @ViewBuilder
    private func planSections(_ scroller: ScrollViewProxy) -> some View {
        if slot == .active { PadPlanPackSection(controller: controller) { inspection = .pack } }
        if slot == .active, controller.activePlanHasUnfiledLocalChanges {
            PadPlanUnfiledSection(changes: controller.activePlanFiledDiffSummary) { tab = .file }
        }
        PadPlanChecksSection(controller: controller, slot: slot) { subject in
            switch PadPlanTarget(of: subject) {
            case let .tab(target): tab = target
            case let .anchor(anchor): withAnimation { scroller.scrollTo(anchor, anchor: .top) }
            }
        }
        if slot == .active {
            PadPlanFlightSection(
                controller: controller, tab: $tab, presented: $presented, onBriefingLoaded: onBriefingLoaded
            )
            .id(PadPlanAnchor.flight)
        }
        PadPlanCruiseSection(controller: controller, slot: slot).id(PadPlanAnchor.cruise)
        PadPlanFuelSection(controller: controller, slot: slot).id(PadPlanAnchor.fuel)
    }

    private var procedures: some View {
        PadProcedurePickerCard(
            controller: controller,
            focusedAirportCode: $procedureAirport,
            onInspectPlate: onInspectPlate,
            onPinnedPlateToMap: onPinPlate
        )
        .id(PadPlanAnchor.procedures)
    }

    private func show(_ view: OrbitCameraState) {
        camera.move(to: PadMapCameraMove(to: view))
        primaryMode = .map
        dismiss()
    }
}

/// The place that explains a finding.
enum PadPlanTarget {
    case tab(PadPlanTab)
    case anchor(PadPlanAnchor)

    init(of subject: PlanFinding.Subject) {
        switch subject {
        case .fuel: self = .anchor(.fuel)
        case .cruisingAltitude: self = .anchor(.cruise)
        case .daylight: self = .anchor(.flight)
        case .departureWeather, .destinationWeather, .alternate, .densityAltitude, .winds: self = .tab(.weather)
        case .advisory, .icing, .terrain, .airspace: self = .tab(.profile)
        }
    }
}

/// The numbers a flight is judged by.
struct PadPlanSummary: View {
    let controller: FlightDeckController
    let slot: PlanSlotId

    var body: some View {
        let log = controller.planEvaluation(for: slot)?.log
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            PadMetricGrid {
                PadMetric(label: "Distance", value: log.map { String(format: "%.0f", $0.distanceNm) } ?? "–", unit: "NM")
                PadMetric(label: "Time", value: log.map { PadFormat.duration($0.eteS) } ?? "–")
                PadMetric(
                    label: "Arrival", value: log.map { PadFormat.zulu($0.arrivalUnix) } ?? "–",
                    unit: log.map { PadFormat.local($0.arrivalUnix) }
                )
                PadMetric(label: "Trip fuel", value: log.map { String(format: "%.1f", $0.fuel.tripGal) } ?? "–", unit: "gal")
                PadMetric(label: "Average wind", value: wind(log))
            }
            .padCard(padding: PadStyle.Space.large)
            if let problem = controller.planning.problems[slot] {
                PadStatusLabel(status: .caution, text: problem).padding(.horizontal, PadStyle.Space.large)
            } else if let note = Self.windNote(log) {
                Text(note)
                    .font(.padNote)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, PadStyle.Space.large)
            }
        }
    }

    private func wind(_ log: NavLog?) -> String {
        guard let log else { return "–" }
        return log.meanHeadwindKt.map(PadFormat.headwind) ?? "Not known"
    }

    /// Says when times do not take the wind into account, because then they can be far off.
    private static func windNote(_ log: NavLog?) -> String? {
        guard let log else { return nil }
        switch log.windCoverage {
        case .none: return "Times and fuel are for still air. The wind forecast has not been received."
        case .partial: return "The wind forecast covers only part of the route. The rest is for still air."
        case .full:
            guard let winds = log.winds else { return nil }
            return "With \(winds.model) winds, forecast made \(PadFormat.zuluDay(winds.cycleUnix))."
        }
    }
}

/// Reminds that the filed plan is not the one that is shown.
struct PadPlanUnfiledSection: View {
    let changes: [String]
    let onAmend: () -> Void

    var body: some View {
        PadSection {
            HStack(spacing: PadStyle.Space.medium) {
                VStack(alignment: .leading, spacing: 2) {
                    PadStatusLabel(status: .caution, text: "Changes are not filed")
                    Text(changes.isEmpty ? "The route differs from the filed plan." : changes.joined(separator: "\n"))
                        .font(.padNote)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button("Amend", action: onAmend).buttonStyle(.borderedProminent).controlSize(.large)
            }
            .padRow()
        }
    }
}
