import FlightDeckKit
import SwiftUI

/// Plate on the whole screen. A tap on it hides the controls, and another one brings them back.
struct PadProcedurePlateViewerSheet: View {
    let controller: FlightDeckController
    let onPinnedToMap: (PinnedMapPlate) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var shown: PresentedPlateRequest
    @State private var isChromeVisible: Bool
    @State private var isDark: Bool
    @State private var problem: String?

    init(
        controller: FlightDeckController,
        request: PresentedPlateRequest,
        onPinnedToMap: @escaping (PinnedMapPlate) -> Void
    ) {
        self.controller = controller
        self.onPinnedToMap = onPinnedToMap
        _shown = State(initialValue: request)
        _isChromeVisible = State(initialValue: !request.startWithChromeHidden)
        _isDark = State(initialValue: controller.pinnedPlateInverted)
    }

    var body: some View {
        let page = controller.loadPlatePdfData(
            for: shown.descriptor,
            procedure: shown.procedure,
            runwayTransitionIdent: shown.runwayTransitionIdent,
            enrouteOrFeederTransitionIdent: shown.enrouteOrFeederTransitionIdent
        )
        ZStack {
            if let page {
                Color.padPaper(isDark: isDark).ignoresSafeArea()
                plate(page)
            } else {
                PadTheme.background.ignoresSafeArea()
                missing
            }
            // Without a plate there is nothing the controls could cover, and the way back has to show.
            if isChromeVisible || page == nil {
                chrome.transition(.opacity)
            }
        }
        .tint(PadTheme.accent)
        .statusBarHidden(!isChromeVisible && page != nil)
        .preferredColorScheme(isDark || page == nil ? .dark : .light)
    }

    @ViewBuilder
    private func plate(_ page: Data) -> some View {
        let view = PlatePdfKitView(pdfData: page, plateKey: shown.id, onSingleTap: toggleChrome)
        Group {
            // Turning the hue back keeps brown terrain brown and blue water blue.
            if isDark { view.colorInvert().hueRotation(.degrees(180)) } else { view }
        }
        .ignoresSafeArea()
        .accessibilityAction(named: isChromeVisible ? "Hide controls" : "Show controls", toggleChrome)
    }

    private var missing: some View {
        VStack(spacing: PadStyle.Space.small) {
            Text("This plate is not on this iPad").font(.padTitle)
            Text("Download the approach plates and diagrams under Downloads.")
                .font(.padBody)
                .foregroundStyle(.secondary)
        }
        .multilineTextAlignment(.center)
        .padding(PadStyle.Space.section)
    }

    private var chrome: some View {
        VStack(alignment: .trailing, spacing: PadStyle.Space.small) {
            PadPlateBar(
                controller: controller, shown: shown, isDark: $isDark, onBack: { dismiss() }, onChoose: choose,
                onShowOnMap: showOnMap, onAddToRoute: addToRoute
            )
            if let problem {
                PadMapNotice { PadStatusLabel(status: .caution, text: problem) }
            }
        }
        .floatingControlPlacement(.topLeading)
    }

    // MARK: - Actions

    private func toggleChrome() {
        withAnimation(.easeOut(duration: 0.16)) { isChromeVisible.toggle() }
    }

    private func choose(_ plate: ProcedurePlateDescriptor, ofAirport airport: String) {
        problem = nil
        shown = PresentedPlateRequest(
            descriptor: plate,
            procedure: controller.availableCifpProcedures(forAirport: airport)
                .first { $0.procedureIdent == plate.cifpIdent },
            runwayTransitionIdent: nil,
            enrouteOrFeederTransitionIdent: nil
        )
    }

    private func showOnMap() {
        let pinned = controller.pinPlateToMap(
            shown.descriptor,
            procedure: shown.procedure,
            runwayTransitionIdent: shown.runwayTransitionIdent,
            enrouteOrFeederTransitionIdent: shown.enrouteOrFeederTransitionIdent,
            invertColors: isDark
        )
        guard let pinned else {
            problem = controller.platePinProblem?.words
            return
        }
        onPinnedToMap(pinned)
        dismiss()
    }

    private func addToRoute(_ procedure: CifpProcedureSummary) {
        controller.applyCifpProcedure(
            procedure,
            runwayTransitionIdent: shown.runwayTransitionIdent,
            enrouteOrFeederTransitionIdent: shown.enrouteOrFeederTransitionIdent
        )
        dismiss()
    }
}

extension PlatePinProblem {
    var words: String {
        switch self {
        case .notForMap: "This chart cannot be placed on the map."
        case .notDownloaded: "This chart is not on this iPad. Download it first."
        case .notToScale: "This chart is not drawn to scale, so it cannot be placed on the map."
        case .withoutPosition: "This chart does not say where it is, so it cannot be placed on the map."
        }
    }
}
