import FlightDeckKit
import SwiftUI

extension PlanProfile.Abeam {
    var distance: String { String(format: "%.0f NM", max(distanceNm, 1)) }

    var words: String { "\(distance) \(side.rawValue) of the path" }
}

extension PlanProfile.Airspace {
    /// Where it begins and ends, or where it lies beside the path.
    var place: String {
        abeam?.words ?? PadPlanWords.stretch(from: startNm, to: endNm)
    }

    /// What the planned path does with it.
    var passage: String? {
        if let entered {
            return entered.startNm < 0.5
                ? "The path starts inside"
                : "Entered at \(PadFormat.msl(entered.altitudeFt)), \(String(format: "%.0f NM", entered.startNm)) out"
        }
        guard abeam == nil, let passesByFt else { return nil }
        return "The path passes \(PadFormat.nearest(100, abs(passesByFt))) \(passesByFt < 0 ? "under" : "over") it"
    }

    /// Limits after the kind of airspace, unless the kind is part of the name.
    func words(for limits: String) -> String {
        name.localizedCaseInsensitiveContains(kind) ? limits : "\(kind), \(PadAirspaceWords.continued(limits))"
    }
}

enum PadPlanWords {
    static func stretch(from startNm: Double, to endNm: Double) -> String {
        let (start, end) = (startNm.rounded(), endNm.rounded())
        return start == end ? String(format: "At %.0f NM", start) : String(format: "%.0f to %.0f NM", start, end)
    }
}

/// Every airspace of the corridor once, with its sectors, in the order they are met.
struct PadPlanAirspaceSection: View {
    let profile: PlanProfile
    let onOpen: (PlanProfile.Airspace, PlanProfile.Airspace.Shelf) -> Void

    var body: some View {
        PadSection("Airspace along the route") {
            ForEach(profile.airspaces) { airspace in
                if airspace.id != profile.airspaces.first?.id { PadDivider() }
                PadPlanAirspaceRow(airspace: airspace, onOpen: onOpen)
            }
            if !profile.airspaceCharted {
                if !profile.airspaces.isEmpty { PadDivider() }
                PadPlaceholder(
                    kind: .failed, title: "Airspace data is not installed",
                    message: "Class B, C and D and special use airspace are missing here. Flight restrictions are shown."
                )
            } else if profile.airspaces.isEmpty {
                PadPlaceholder(kind: .empty, title: "None on this route")
            }
        }
    }
}

private struct PadPlanAirspaceRow: View {
    let airspace: PlanProfile.Airspace
    let onOpen: (PlanProfile.Airspace, PlanProfile.Airspace.Shelf) -> Void
    @State private var isOpen = false

    var body: some View {
        if let only = airspace.shelves.first, airspace.shelves.count == 1 {
            Button { onOpen(airspace, only) } label: {
                PadValueRow(
                    label: airspace.name, value: airspace.place, detail: detail(airspace.words(for: only.altitudeSummary)), opens: true
                )
            }
            .buttonStyle(.plain)
        } else {
            PadDisclosureRow(
                label: airspace.name,
                detail: detail(airspace.words(for: "\(airspace.shelves.count) sectors, \(airspace.place)")), isOpen: $isOpen
            )
            if isOpen {
                ForEach(Array(airspace.shelves.enumerated()), id: \.offset) { _, shelf in
                    PadDivider(inset: PadStyle.Space.large * 2)
                    Button { onOpen(airspace, shelf) } label: {
                        PadValueRow(
                            label: shelf.altitudeSummary,
                            value: PadPlanWords.stretch(from: shelf.startNm, to: shelf.endNm), opens: true
                        )
                        .padding(.leading, PadStyle.Space.large)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private func detail(_ limits: String) -> String {
        let hours = PadAirspaceWords.isContinuous(airspace.hours) ? nil : PadAirspaceWords.hours(airspace.hours)
        return [limits, airspace.agency, hours ?? "", airspace.passage ?? ""]
            .filter { !$0.isEmpty }.joined(separator: ". ")
    }
}

/// Everything at the point the pilot touched. Where airspaces overlap, each has its own row.
struct PadProfilePickRows: View {
    let airspaces: [PadProfilePick.Airspace]
    let hazards: [PlanProfile.Hazard]
    let onOpen: (PlanProfile.Airspace, PlanProfile.Airspace.Shelf) -> Void

    var body: some View {
        ForEach(airspaces) { found in
            if let shelf = found.shelf {
                Button { onOpen(found.airspace, shelf) } label: {
                    PadValueRow(
                        label: found.airspace.name, value: place(found.airspace, shelf),
                        detail: found.airspace.words(for: shelf.altitudeSummary), opens: true
                    )
                }
                .buttonStyle(.plain)
            } else {
                PadValueRow(
                    label: found.airspace.name, value: "",
                    detail: "\(found.airspace.kind), in the corridor beside the path"
                )
            }
            PadDivider()
        }
        ForEach(hazards) { hazard in
            PadValueRow(
                label: hazard.hazard.words, value: PadPlanWords.stretch(from: hazard.startNm, to: hazard.endNm),
                detail: "\(hazard.name), \(hazard.limits), until \(PadFormat.zuluDay(hazard.toUnix))"
            )
            PadDivider()
        }
    }

    private func place(_ airspace: PlanProfile.Airspace, _ shelf: PlanProfile.Airspace.Shelf) -> String {
        airspace.abeam?.words ?? PadPlanWords.stretch(from: shelf.startNm, to: shelf.endNm)
    }
}
