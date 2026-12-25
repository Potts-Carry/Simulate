import FlightDeckKit
import SwiftUI

/// A clearance in the order it is read out and copied down: limit, route, altitude, frequency,
/// squawk. Under each is how it differs from the filed plan.
struct PadClearanceRows: View {
    let clearance: DepartureClearance
    let desk: ClearanceDeskState

    @State private var showsMessage = false

    var body: some View {
        if desk.isSimulated {
            PadStatusLabel(status: .caution, text: "Simulated. ATC did not issue this. Do not fly it.").padRow()
            PadDivider()
        }
        PadClearanceValueRow(
            label: "Cleared to", value: clearance.clearanceLimit.ident,
            difference: desk.filedComparison?.changedLimit == nil ? nil : "Not the destination you filed"
        )
        PadDivider()
        route
        PadDivider()
        PadClearanceValueRow(
            label: "Altitude", value: PadClearanceWords.climb(clearance.initialClimb),
            detail: clearance.expectAltitude.map(PadClearanceWords.expect),
            difference: desk.filedComparison.flatMap {
                PadClearanceWords.difference($0.altitude, isExpected: clearance.expectAltitude != nil)
            }
        )
        PadDivider()
        PadClearanceValueRow(
            label: "Frequency",
            value: clearance.departureFrequencyKhz.map(PadClearanceWords.frequency) ?? "Not given"
        )
        PadDivider()
        PadClearanceValueRow(
            label: "Squawk", value: clearance.squawk, detail: desk.isSimulated ? "Simulated, do not set" : nil
        )
        release
        remarks
        PadClearanceRevisionRows(diff: desk.revisionDiff)
        message
    }

    // MARK: Route

    private var route: some View {
        let comparison = desk.filedComparison
        let isChanged = comparison?.route.contains { $0.change != .unchanged } ?? false
        return VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            Text("Route").font(.padBody)
            if let sid = clearance.sid {
                Text([sid.name, sid.transition].compactMap { $0 }.joined(separator: ", ") + " departure")
                    .font(.padValue)
            }
            if isChanged, let comparison {
                PadClearanceWords.marked(comparison.route).font(.padValue)
                PadStatusLabel(status: .caution, text: "Not the route you filed. New parts are underlined.")
            } else if case let .fullRoute(text) = clearance.route {
                Text(text).font(.padValue)
                Text("The route you filed").font(.padNote).foregroundStyle(.secondary)
            } else {
                Text("As filed").font(.padValue).foregroundStyle(.secondary)
            }
            if let unread {
                PadStatusLabel(status: .caution, text: unread)
            }
        }
        .padRow()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Route")
        .accessibilityValue(
            [spokenRoute(isChanged ? comparison?.route : nil), unread].compactMap { $0 }.joined(separator: ". ")
        )
    }

    /// The words of the route that the desk could not read, for the pilot to read.
    private var unread: String? {
        guard let words = desk.filedComparison?.unread, !words.isEmpty else { return nil }
        return "Not read: \(words.joined(separator: ", "))"
    }

    private func spokenRoute(_ changed: [ClearanceRouteElement]?) -> String {
        let sid = clearance.sid.map { "\($0.name) departure, " } ?? ""
        if let changed { return "\(sid)not the route you filed: \(PadClearanceWords.spoken(changed))" }
        if case let .fullRoute(text) = clearance.route { return "\(sid)\(text), the route you filed" }
        return "\(sid)as filed"
    }

    // MARK: Limits and remarks

    @ViewBuilder
    private var release: some View {
        let limits = clearance.release
        if limits.holdForRelease {
            PadDivider()
            PadStatusLabel(status: .stop, text: "Hold for release. Do not take off until ATC releases you.").padRow()
        }
        if let time = limits.releaseTimeUnix {
            PadDivider()
            PadClearanceValueRow(label: "Released", value: "at \(PadFormat.zulu(time))")
        }
        if let time = limits.voidTimeUnix {
            PadDivider()
            PadClearanceValueRow(label: "Void", value: "if not off by \(PadFormat.zulu(time))")
        }
        if let time = limits.edctUnix {
            PadDivider()
            PadClearanceValueRow(label: "Expected departure", value: PadFormat.zulu(time))
        }
    }

    @ViewBuilder
    private var remarks: some View {
        if let remarks = clearance.remarks, !remarks.isEmpty {
            PadDivider()
            PadClearanceValueRow(label: "Remarks", value: remarks)
        }
    }

    private var message: some View {
        VStack(alignment: .leading, spacing: 0) {
            PadDivider()
            Button { withAnimation(.snappy) { showsMessage.toggle() } } label: {
                HStack {
                    PadRowLabel(
                        text: "Message as received",
                        detail: "\(clearance.issuingFacility), \(PadFormat.zulu(clearance.issuedAtUnix)), revision \(clearance.revision)"
                    )
                    Spacer()
                    PadDisclosure(isOpen: showsMessage)
                }
                .padRow()
            }
            .buttonStyle(.plain)
            .accessibilityValue(showsMessage ? "Open" : "Closed")
            if showsMessage {
                Text(clearance.rawText)
                    .font(.padCode)
                    .textSelection(.enabled)
                    .padding(.horizontal, PadStyle.Space.large)
                    .padding(.bottom, PadStyle.Space.medium)
            }
        }
    }
}
