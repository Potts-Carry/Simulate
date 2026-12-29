import FlightDeckKit
import SwiftUI

/// Choices for one published procedure, the points they lead to, its chart, and adding it.
struct PadProcedureOptions: View {
    @Bindable var controller: FlightDeckController
    let procedure: CifpProcedureSummary
    @Binding var choice: PadProcedureChoice
    @Binding var pinsChart: Bool
    let onOpenChart: (ProcedurePlateDescriptor) -> Void
    let onPinChart: (ProcedurePlateDescriptor) -> Void
    let onAdd: (ProcedurePlateDescriptor?) -> Void

    @State private var arePointsOpen = false

    /// Where an approach begins.
    private enum Start: Hashable {
        case vectors
        case published
        case fix(String)
    }

    var body: some View {
        start
        runway
        if procedure.kind == .sid { trimming }
        if procedure.kind == .approach {
            toggle("Include missed approach", isOn: $choice.includesMissedApproach)
        }
        if let assembled = controller.activeCifpDatabase?.assemble(procedure, with: choice) {
            points(assembled)
        }
        let chart = controller.resolvePlateDescriptor(for: procedure)
        chartRows(chart)
        Button { onAdd(chart) } label: {
            Text("Add to route")
                .font(.padBody.weight(.semibold))
                .foregroundStyle(PadTheme.background)
                .frame(maxWidth: .infinity, minHeight: PadStyle.target)
                .background(
                    PadTheme.accent, in: RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous)
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Add \(procedure.humanTitle) to the route")
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.top, PadStyle.Space.small)
        .padding(.bottom, PadStyle.Space.large)
    }

    private func toggle(_ label: String, isOn: Binding<Bool>) -> some View {
        Toggle(label, isOn: isOn)
            .font(.padBody)
            .tint(PadTheme.accent)
            .padRow()
    }

    // MARK: - Route through the procedure

    @ViewBuilder
    private var start: some View {
        let fixes = procedure.enrouteOrFeederTransitions
        if procedure.kind == .approach {
            PadMenuRow(label: "Start", selection: approachStart) {
                Text("Vectors to final").tag(Start.vectors)
                Text(fixes.isEmpty ? "Full approach" : "Without a transition").tag(Start.published)
                ForEach(fixes) { fix in
                    Text(fix.ident).tag(Start.fix(fix.ident))
                }
            }
        } else if !fixes.isEmpty {
            PadMenuRow(label: "Transition", selection: $choice.transition) {
                Text("None").tag(String?.none)
                ForEach(fixes) { fix in
                    Text(fix.ident).tag(String?.some(fix.ident))
                }
            }
        }
    }

    private var approachStart: Binding<Start> {
        Binding {
            if choice.isVectorsToFinal { return .vectors }
            return choice.transition.map(Start.fix) ?? .published
        } set: { start in
            choice.isVectorsToFinal = start == .vectors
            if case .fix(let ident) = start {
                choice.transition = ident
            } else {
                choice.transition = nil
            }
        }
    }

    @ViewBuilder
    private var runway: some View {
        let runways = procedure.runwayTransitions
        if !runways.isEmpty {
            PadMenuRow(label: "Runway", selection: $choice.runway) {
                if (procedure.kind == .sid && runways.count > 1) || choice.runway == nil {
                    Text("Not known yet").tag(String?.none)
                }
                ForEach(runways) { runway in
                    Text(PadProcedureWords.runway(runway.ident)).tag(String?.some(runway.ident))
                }
            }
        }
    }

    /// Lets a departure be flown in part.
    @ViewBuilder
    private var trimming: some View {
        let idents = untrimmedIdents
        if idents.count >= 2 {
            PadMenuRow(label: "Join at", selection: $choice.joinAt) {
                Text("Beginning (\(idents[0]))").tag(String?.none)
                ForEach(idents.dropFirst(), id: \.self) { ident in
                    Text(ident).tag(String?.some(ident))
                }
            }
            let end = idents[idents.count - 1]
            let joined = choice.joinAt.flatMap { idents.firstIndex(of: $0) } ?? 0
            PadMenuRow(label: "Leave at", selection: $choice.leaveAt) {
                Text("End (\(end))").tag(String?.none)
                ForEach(idents[joined...].dropLast(), id: \.self) { ident in
                    Text(ident).tag(String?.some(ident))
                }
            }
            .onChange(of: choice.joinAt) { _, joinAt in
                // A departure cannot be left before it is joined.
                guard let joinAt, let leaveAt = choice.leaveAt,
                      let first = idents.firstIndex(of: joinAt), let last = idents.firstIndex(of: leaveAt),
                      last < first else { return }
                choice.leaveAt = nil
            }
        }
    }

    /// Every point of the departure once, in order.
    private var untrimmedIdents: [String] {
        let assembled = controller.activeCifpDatabase?.assemble(procedure, with: choice, trimmed: false)
        var seen = Set<String>()
        return (assembled?.waypoints ?? []).map(\.ident).filter { seen.insert($0).inserted }
    }

    // MARK: - Points

    @ViewBuilder
    private func points(_ assembled: CifpAssembledProcedure) -> some View {
        PadDivider()
        Button {
            withAnimation(.easeInOut(duration: 0.16)) { arePointsOpen.toggle() }
        } label: {
            PadRouteOpenerRow(
                label: "Points",
                detail: assembled.waypoints.map(\.ident).joined(separator: " "),
                value: "\(assembled.waypoints.count)",
                isOpen: arePointsOpen
            )
        }
        .buttonStyle(.plain)
        if arePointsOpen {
            ForEach(Array(assembled.waypoints.enumerated()), id: \.offset) { _, waypoint in
                pointRow(waypoint)
            }
        }
        if let missing = assembled.missingPointsNote {
            PadStatusLabel(status: .caution, text: missing)
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.bottom, PadStyle.Space.medium)
        }
        if let note = note(assembled) {
            PadStatusLabel(status: .note, text: note)
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.bottom, PadStyle.Space.medium)
        }
    }

    private func pointRow(_ waypoint: FlightPlanWaypoint) -> some View {
        let role = [
            PadRouteWords.roles(waypoint.procedureRoleTag),
            waypoint.turnType == .flyOver ? "Fly over" : "",
        ].filter { !$0.isEmpty }.joined(separator: ", ")
        return HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            VStack(alignment: .leading, spacing: 2) {
                Text(waypoint.ident).font(.padValue)
                if !role.isEmpty {
                    Text(role).font(.padNote).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: PadStyle.Space.medium)
            Text(PadRouteWords.shortLimit(waypoint.altitudeConstraint))
                .font(.padDetail)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.trailing)
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.tight)
        .accessibilityElement(children: .combine)
    }

    private func note(_ assembled: CifpAssembledProcedure) -> String? {
        if assembled.isVectorsToFinal {
            return "Starts on a 5 NM final to \(assembled.vtfFafIdent ?? "the final approach fix")."
        }
        var notes: [String] = []
        if assembled.isPartial { notes.append("Only a part of the departure. The panel gets it point by point.") }
        if assembled.hasVectorLegs { notes.append("Expect radar vectors.") }
        return notes.isEmpty ? nil : notes.joined(separator: " ")
    }

    // MARK: - Chart

    @ViewBuilder
    private func chartRows(_ chart: ProcedurePlateDescriptor?) -> some View {
        PadDivider()
        if let chart {
            PadChartRow(
                chart: chart,
                detail: "Chart from \(chart.providerBadge)",
                isOnMap: controller.shownMapPlate(chart) != nil,
                onOpen: { onOpenChart(chart) },
                onShowOnMap: { onPinChart(chart) }
            )
            if chart.supportsMapOverlay {
                toggle("Show chart on map when added", isOn: $pinsChart)
            }
        } else {
            PadPlaceholder(
                kind: .empty, title: "No chart on this \(PadDevice.name)", message: "Get the charts for this airport in Downloads."
            )
        }
    }
}
