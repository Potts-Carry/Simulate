import FlightDeckKit
import SwiftUI

/// The flight plan on one line: where to, how far and when, and its state when that needs attention.
struct PadDockPlan: View {
    let controller: FlightDeckController

    var body: some View {
        let summary = controller.compactFlightPlanSummary(from: controller.latestFrame?.ownship)
        HStack(spacing: PadStyle.Space.medium) {
            if controller.isPreviewingTrack, !controller.kmlPlayback.route.isEmpty {
                Text(controller.kmlPlayback.route).font(.padDetail.weight(.semibold)).lineLimit(1)
                Spacer(minLength: 0)
            } else if summary.hasRoute, let next = summary.currentIdent {
                let values = values(summary)
                ViewThatFits(in: .horizontal) {
                    line(route(summary, next), values, state(summary))
                    line(route(summary, next), Array(values.suffix(3)), state(summary))
                    line(route(summary, next), Array(values.suffix(2)), nil)
                    line([next], Array(values.suffix(2)), nil)
                    line([next], [], nil)
                }
            } else {
                Text("Plan a route").font(.padDetail.weight(.medium))
                Spacer(minLength: 0)
            }
            Image(systemName: "chevron.up").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity)
    }

    private struct Value: Identifiable {
        let label: String
        let value: String
        var tint: Color = .primary
        var id: String { label }
    }

    private func line(_ route: [String], _ values: [Value], _ state: (PadStatus, String)?) -> some View {
        HStack(spacing: PadStyle.Space.medium) {
            HStack(spacing: PadStyle.Space.small) {
                ForEach(Array(route.enumerated()), id: \.offset) { index, ident in
                    if index > 0 {
                        Image(systemName: "chevron.forward").font(.caption2).foregroundStyle(.tertiary)
                    }
                    Text(ident)
                        .foregroundStyle(ident == route[safe: activeIndex(route)] ? PadTheme.plan : .primary)
                }
            }
            .font(.padDetail.weight(.semibold))
            .accessibilityElement(children: .combine)
            if let state { PadStatusLabel(status: state.0, text: state.1) }
            Spacer(minLength: PadStyle.Space.small)
            ForEach(values) { PadDockValue(label: $0.label, value: $0.value, tint: $0.tint) }
        }
        .lineLimit(1)
    }

    /// The point being flown to comes right after the departure, when that is shown.
    private func activeIndex(_ route: [String]) -> Int {
        let summary = controller.compactFlightPlanSummary(from: controller.latestFrame?.ownship)
        return summary.currentIdent.flatMap { route.firstIndex(of: $0) } ?? 0
    }

    private func route(_ summary: CompactFlightPlanSummary, _ next: String) -> [String] {
        let end = summary.destinationIdent ?? summary.nextIdent
        return [summary.originIdent, next, end].compactMap { $0 }
    }

    /// Times come from the plan with its forecast winds until the aircraft moves, then from its speed.
    private func values(_ summary: CompactFlightPlanSummary) -> [Value] {
        let log = summary.usesLiveGroundSpeed ? nil : controller.planEvaluation(for: .active)?.log
        var values: [Value] = []
        if let code = summary.squawkCode, !code.isEmpty { values.append(Value(label: "Squawk", value: code)) }
        if let offTrack = summary.xtkNm, abs(offTrack) > 0.1 {
            values.append(Value(
                label: "Off track", value: String(format: "%.1f NM %@", abs(offTrack), offTrack < 0 ? "left" : "right"),
                tint: abs(offTrack) > 1 ? PadTheme.caution : .primary
            ))
        }
        if let course = summary.bearingMagDeg {
            values.append(Value(label: summary.usesLiveGroundSpeed ? "Bearing" : "Course", value: PadFormat.course(course)))
        }
        if let distance = log?.distanceNm ?? summary.remainingDistanceNm ?? summary.legDistanceNm {
            values.append(Value(label: "Distance", value: String(format: distance < 10 ? "%.1f NM" : "%.0f NM", distance)))
        }
        if let time = log.map({ PadFormat.duration($0.eteS) }) ?? summary.eteFormatted {
            values.append(Value(label: "Time", value: time))
        }
        if let arrival = log.map({ PadFormat.zulu($0.arrivalUnix) }) ?? summary.etaUtcDate.map({ PadFormat.zulu($0) }) {
            values.append(Value(label: "Arrival", value: arrival))
        }
        return values
    }

    /// The one state of the plan that matters most.
    private func state(_ summary: CompactFlightPlanSummary) -> (PadStatus, String)? {
        guard controller.primaryBody == .earth else { return nil }
        let filed: FilingStatus? = controller.activeMatchingFlightPlanRecord().flatMap {
            if case let .filed(details) = $0.filing { details.status } else { nil }
        }
        if filed == .overdue { return (.stop, "Overdue") }
        if summary.sequencingSuspended { return (.caution, "Suspended") }
        if summary.standbyIsAtcAmendment { return (.caution, "ATC amendment") }
        if summary.hasUnfiledLocalChanges { return (.caution, "Not amended") }
        switch filed {
        case .active: return (.good, "Active")
        case .proposed: return (.good, "Filed")
        default: return nil
        }
    }
}
