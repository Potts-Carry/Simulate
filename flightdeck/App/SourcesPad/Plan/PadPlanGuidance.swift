import FlightDeckKit
import SwiftUI

/// Changes to how the active route is flown: sequencing, hold, offset and missed approach.
///
/// Closed on the ground, where they are not needed. Open in flight, and whenever one of them is set,
/// so that nothing changes the guidance without being seen.
struct PadPlanGuidanceSection: View {
    let controller: FlightDeckController
    @Environment(PadPointTools.self) private var tools: PadPointTools?
    @State private var isOpenedByPilot = false
    @State private var editsHold = false

    private var state: FlightPlanState { controller.flightPlanState }
    private var hasMissedApproach: Bool { controller.flightPlanWaypoints.contains(where: \.isMissedApproach) }
    private var isAirborne: Bool { (controller.latestFrame?.ownship.groundSpeedKt ?? 0) >= 35 }
    private var isChanged: Bool {
        state.sequencingSuspended || state.activeHold != nil || abs(state.parallelOffsetNm) >= 0.05
    }

    var body: some View {
        let isOpen = isAirborne || isChanged || isOpenedByPilot
        PadSection {
            if isOpen {
                controls
            } else {
                Button { withAnimation(.snappy) { isOpenedByPilot = true } } label: {
                    HStack {
                        Text("Hold, offset and sequencing").font(.padBody)
                        Spacer()
                        PadDisclosure()
                    }
                    .padRow()
                }
                .buttonStyle(.plain)
            }
        }
        .sheet(isPresented: $editsHold) { PadPlanHoldEditor(controller: controller) }
    }

    @ViewBuilder
    private var controls: some View {
        if hasMissedApproach {
            Button { controller.activateMissedApproach() } label: {
                Label("Fly the missed approach", systemImage: "arrow.up.right").frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .padRow()
            PadDivider()
        }
        Toggle(isOn: Binding {
            state.sequencingSuspended
        } set: {
            controller.setSequencingSuspended($0)
        }) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Suspend sequencing").font(.padBody)
                Text("Stay on the active leg after its point is passed.").font(.padNote).foregroundStyle(.secondary)
            }
        }
        .padRow()
        if let tools, let guidance = controller.timeOnTarget.guidance, guidance.wantsAttention {
            PadDivider()
            Toggle("Show time on target guidance", isOn: Binding {
                !tools.isClosed(guidance)
            } set: { isShown in
                if isShown { tools.reopenGuidance() } else { tools.close(guidance) }
            })
            .font(.padBody)
            .padRow()
        }
        PadDivider()
        Button { editsHold = true } label: {
            PadValueRow(label: "Hold", value: state.activeHold.map { "At \($0.fixIdent)" } ?? "None", opens: true)
        }
        .buttonStyle(.plain)
        .disabled(state.activeHold == nil && state.activeWaypoint == nil)
        PadDivider()
        PadAdjustRow(label: "Parallel offset", value: offset) { step in
            controller.setParallelOffset(nm: min(max(state.parallelOffsetNm + Double(step) * 0.5, -20), 20))
        }
    }

    private var offset: String {
        let offsetNm = state.parallelOffsetNm
        if abs(offsetNm) < 0.05 { return "None" }
        return String(format: "%.1f NM %@", abs(offsetNm), offsetNm < 0 ? "left" : "right")
    }
}

/// Sets a holding pattern at the active point, or changes the one being flown.
struct PadPlanHoldEditor: View {
    let controller: FlightDeckController
    @Environment(\.dismiss) private var dismiss
    @State private var inboundDeg = 360.0
    @State private var isMagnetic = true
    @State private var legNm = 4.0
    @State private var turnsRight = true

    /// Where the hold is: the one that is set, or else the active point.
    private struct Fix {
        let id: String
        let ident: String
        let latitudeDeg: Double
        let longitudeDeg: Double

        var place: MagneticPlace { MagneticPlace(latitudeDeg: latitudeDeg, longitudeDeg: longitudeDeg) }
    }

    private var fix: Fix? {
        if let hold = controller.flightPlanState.activeHold {
            return Fix(
                id: hold.fixId, ident: hold.fixIdent, latitudeDeg: hold.latitudeDeg, longitudeDeg: hold.longitudeDeg
            )
        }
        return controller.flightPlanState.activeWaypoint.map {
            Fix(id: $0.id.uuidString, ident: $0.ident, latitudeDeg: $0.latitudeDeg, longitudeDeg: $0.longitudeDeg)
        }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                PadSection {
                    PadAdjustRow(label: "Inbound course", value: PadFormat.course(inboundDeg)) { step in
                        inboundDeg = Self.normalized(inboundDeg + Double(step) * 5)
                    }
                    PadDivider()
                    choice("Reference", selection: $isMagnetic, options: [("Magnetic", true), ("True", false)])
                        .onChange(of: isMagnetic) { _, isMagnetic in convertCourse(toMagnetic: isMagnetic) }
                    PadDivider()
                    PadAdjustRow(label: "Leg length", value: String(format: "%.1f NM", legNm)) { step in
                        legNm = min(max(legNm + Double(step) * 0.5, 1), 20)
                    }
                    PadDivider()
                    choice("Turns", selection: $turnsRight, options: [("Left", false), ("Right", true)])
                    if controller.flightPlanState.activeHold != nil {
                        PadDivider()
                        Button("Leave the hold", role: .destructive) {
                            controller.setHoldPattern(nil)
                            dismiss()
                        }
                        .padRow()
                    }
                }
                .padding(PadStyle.Space.large)
            }
            .padReadableGrey()
            .navigationTitle(fix.map { "Hold at \($0.ident)" } ?? "Hold")
            .navigationBarTitleDisplayMode(.inline)
            .padFormBar()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Set", action: set).disabled(fix == nil)
                }
            }
        }
        .padSheetHeights([.medium])
        .onAppear(perform: load)
    }

    private func choice(_ label: String, selection: Binding<Bool>, options: [(String, Bool)]) -> some View {
        HStack {
            Text(label).font(.padBody).accessibilityHidden(true)
            Spacer()
            Picker(label, selection: selection) {
                ForEach(options, id: \.1) { Text($0.0).tag($0.1) }
            }
            .pickerStyle(.segmented)
            .fixedSize()
        }
        .padRow()
    }

    private func load() {
        guard let fix else { return }
        var inboundTrueDeg = 360.0
        if let hold = controller.flightPlanState.activeHold {
            inboundTrueDeg = hold.inboundCourseTrueDeg
            legNm = hold.legLengthNm
            turnsRight = hold.rightTurns
        } else if let from = controller.flightPlanWaypoints[safe: controller.activeWaypointIndex - 1] {
            inboundTrueDeg = RouteLegMetrics.between(
                lat1Deg: from.latitudeDeg, lon1Deg: from.longitudeDeg,
                lat2Deg: fix.latitudeDeg, lon2Deg: fix.longitudeDeg,
                radiusMeters: controller.bodyParameters.renderRadiusMeters
            ).initialBearingTrueDeg
        }
        inboundDeg = (isMagnetic ? fix.place.magneticDeg(fromTrue: inboundTrueDeg) : inboundTrueDeg).rounded()
    }

    /// Keeps the hold where it is when only the way to state its course changes.
    private func convertCourse(toMagnetic: Bool) {
        guard let fix else { return }
        let place = fix.place
        inboundDeg = (toMagnetic ? place.magneticDeg(fromTrue: inboundDeg) : place.trueDeg(fromMagnetic: inboundDeg))
            .rounded()
    }

    private func set() {
        guard let fix else { return }
        controller.setHoldPattern(ActiveHoldPattern(
            fixId: fix.id, fixIdent: fix.ident, latitudeDeg: fix.latitudeDeg, longitudeDeg: fix.longitudeDeg,
            inboundCourseTrueDeg: isMagnetic
                ? fix.place.trueDeg(fromMagnetic: inboundDeg) : Self.normalized(inboundDeg),
            legLengthNm: legNm, rightTurns: turnsRight
        ))
        dismiss()
    }

    private static func normalized(_ degrees: Double) -> Double {
        let rest = degrees.truncatingRemainder(dividingBy: 360)
        return rest < 0 ? rest + 360 : rest
    }
}
