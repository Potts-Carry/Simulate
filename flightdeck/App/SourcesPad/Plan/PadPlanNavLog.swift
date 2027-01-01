import FlightDeckKit
import SwiftUI

/// A line of the nav log: a point with the leg that leads to it, or a change of phase on the way.
private enum PadNavLogLine: Identifiable {
    case point(FlightPlanWaypoint, leg: NavLog.Leg?, isActive: Bool, isPassed: Bool)
    case phase(String, NavLog.PhaseChange)

    var id: String {
        switch self {
        case let .point(waypoint, _, _, _): waypoint.id.uuidString
        case let .phase(name, _): name
        }
    }

    /// Puts the top of climb and descent where they are passed.
    static func lines(points: [FlightPlanWaypoint], log: NavLog?, activeIndex: Int?) -> [Self] {
        var phases = log.map { [("Top of climb", $0.topOfClimb), ("Top of descent", $0.topOfDescent)] } ?? []
        var lines: [Self] = []
        var flown = 0.0
        for (index, point) in points.enumerated() {
            let leg = index > 0 && !point.isMissedApproach ? log?.legs[safe: index - 1] : nil
            flown += leg?.distanceNm ?? 0
            while let phase = phases.first, index > 0, phase.1.distanceNm < flown - 0.05 {
                lines.append(.phase(phase.0, phase.1))
                phases.removeFirst()
            }
            lines.append(.point(
                point, leg: leg, isActive: index == activeIndex, isPassed: index < (activeIndex ?? 0) - 1
            ))
        }
        return lines
    }
}

extension Array {
    subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}

/// Every leg with the wind on it.
struct PadPlanNavLogSection: View {
    let controller: FlightDeckController
    let slot: PlanSlotId
    @Binding var presented: PadPlanPresentation?
    let onInspect: (NavigationPoint) -> Void
    @Environment(\.horizontalSizeClass) private var widthClass
    @Environment(\.dynamicTypeSize) private var textSize

    private var layout: PadNavLogRow.Layout {
        if textSize.isAccessibilitySize { return .stacked }
        return widthClass == .compact ? .narrow : .wide
    }

    var body: some View {
        let points = controller.waypoints(for: slot)
        let isActive = slot == .active
        let hold = isActive ? controller.panelStatus.panelGuidance.hold : nil
        let heldPoint = hold.flatMap { controller.holdingPoint($0, in: points) }
        let lines = PadNavLogLine.lines(
            points: points, log: controller.planEvaluation(for: slot)?.log,
            activeIndex: isActive ? controller.activeWaypointIndex : nil
        )
        PadSection("Nav log", note: "Courses and headings are magnetic.") {
            if let hold, heldPoint == nil {
                PadPanelRow(text: hold.text, stale: hold.stale)
            }
            if layout != .stacked {
                PadNavLogRow.header(layout, canGoDirect: isActive)
            }
            ForEach(lines) { line in
                if layout != .stacked || line.id != lines.first?.id { PadDivider() }
                switch line {
                case let .phase(name, change):
                    phaseRow(name, change)
                case let .point(waypoint, leg, isActiveLeg, isPassed):
                    PadNavLogRow(
                        controller: controller, waypoint: waypoint, leg: leg, isActive: isActiveLeg, isPassed: isPassed, layout: layout,
                        onEdit: isActive ? { presented = .waypoint(waypoint.id) } : nil,
                        // The departure starts the first leg and is never flown to.
                        onDirect: isActive && waypoint.id != points.first?.id
                            ? { controller.activateDirectTo(waypointId: waypoint.id) } : nil
                    )
                    if let hold, heldPoint == waypoint.id {
                        PadPanelRow(text: hold.text, stale: hold.stale)
                    }
                }
            }
        } accessory: {
            if isActive { PadPlanLoadedProcedures(controller: controller) }
        }
    }

    private func phaseRow(_ name: String, _ change: NavLog.PhaseChange) -> some View {
        HStack(spacing: PadStyle.Space.small) {
            Image(systemName: name.hasSuffix("climb") ? "arrow.up.right" : "arrow.down.right")
                .accessibilityHidden(true)
            Text(name)
            Spacer()
            Text("\(PadFormat.nearest(100, change.altitudeFt)), "
                + "\(String(format: "%.0f NM", change.distanceNm)) from departure, \(PadFormat.zulu(change.atUnix))")
                .multilineTextAlignment(.trailing)
        }
        .font(.padNote)
        .foregroundStyle(.secondary)
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.small)
        .accessibilityElement(children: .combine)
    }
}

/// Procedures in the route, each of which can be taken out again.
private struct PadPlanLoadedProcedures: View {
    let controller: FlightDeckController

    var body: some View {
        let loaded = [
            controller.activeDepartureProcedure, controller.activeArrivalProcedure, controller.activeApproachProcedure,
        ].compactMap { $0 }
        if !loaded.isEmpty {
            Menu {
                ForEach(loaded) { procedure in
                    Button("Remove \(procedure.summaryLabel)", systemImage: "minus.circle", role: .destructive) {
                        controller.clearLoadedProcedure(kind: procedure.kind)
                    }
                }
            } label: {
                Text(loaded.map(\.summaryLabel).joined(separator: ", ")).font(.padDetail).lineLimit(1)
            }
            .accessibilityHint("Removes procedures from the route")
        }
    }
}

private struct PadNavLogColumns: ViewModifier {
    let isPassed: Bool

    func body(content: Content) -> some View {
        content
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .foregroundStyle(isPassed ? .secondary : .primary)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.small)
            .frame(minHeight: PadStyle.target)
    }
}

private struct PadNavLogRow: View {
    /// A phone has no room for the values beside the name, so `narrow` puts them below it. `stacked`
    /// gives every value a line, for the largest text sizes.
    enum Layout { case wide, narrow, stacked }

    /// Two values in one column, as on a paper nav log.
    struct Cell {
        let name: String
        let top: String
        let bottomName: String
        let bottom: String
        var needsWidth = false
    }

    let controller: FlightDeckController
    let waypoint: FlightPlanWaypoint
    let leg: NavLog.Leg?
    let isActive: Bool
    let isPassed: Bool
    let layout: Layout
    let onEdit: (() -> Void)?
    let onDirect: (() -> Void)?

    private static let nameWidth: CGFloat = 116
    private static let directWidth: CGFloat = 64

    var body: some View {
        switch layout {
        case .wide: columns
        case .narrow: folded
        case .stacked: stacked
        }
    }

    static func header(_ layout: Layout, canGoDirect: Bool) -> some View {
        HStack(alignment: .bottom, spacing: PadStyle.Space.small) {
            if layout == .wide { Text("Point").frame(width: nameWidth, alignment: .leading) }
            ForEach(shown(cells(nil), in: layout), id: \.name) { cell in
                VStack(alignment: .trailing, spacing: 0) {
                    Text(cell.name)
                    Text(cell.bottomName)
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
            }
            if canGoDirect, layout == .wide { Color.clear.frame(width: directWidth, height: 1) }
        }
        .lineLimit(1)
        .minimumScaleFactor(0.8)
        .font(.padNote)
        .foregroundStyle(.secondary)
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.small)
        .accessibilityHidden(true)
    }

    private var columns: some View {
        HStack(spacing: PadStyle.Space.small) {
            editable {
                HStack(spacing: PadStyle.Space.small) {
                    name.frame(width: Self.nameWidth, alignment: .leading)
                    values
                }
            }
            if let onDirect { direct(onDirect) }
        }
        .modifier(PadNavLogColumns(isPassed: isPassed))
    }

    private var folded: some View {
        editable {
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                name
                    .padding(.trailing, onDirect == nil ? 0 : Self.directWidth + PadStyle.Space.small)
                    .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
                if leg != nil { HStack(spacing: PadStyle.Space.small) { values } }
            }
        }
        // The button stands beside the name, and is read after the leg as it is in the wide layout.
        .accessibilitySortPriority(1)
        .overlay(alignment: .topTrailing) { if let onDirect { direct(onDirect) } }
        .modifier(PadNavLogColumns(isPassed: isPassed))
        .accessibilityElement(children: .contain)
    }

    private var values: some View {
        ForEach(Self.shown(Self.cells(leg), in: layout), id: \.name) { cell in
            VStack(alignment: .trailing, spacing: 2) {
                Text(cell.top).font(.padValue)
                Text(cell.bottom).font(.padNote).foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
        }
    }

    private func editable(@ViewBuilder _ content: () -> some View) -> some View {
        PadRowButton(action: onEdit) { content().contentShape(Rectangle()) }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(spoken)
            .accessibilityHint(onEdit == nil ? "" : "Changes altitude and turn")
    }

    private var stacked: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            name
            ForEach(leg == nil ? [] : Self.cells(leg), id: \.name) { cell in
                ForEach([(cell.name, cell.top), (cell.bottomName, cell.bottom)], id: \.0) { name, value in
                    HStack {
                        Text(name).foregroundStyle(.secondary)
                        Spacer()
                        Text(value)
                    }
                }
            }
            .font(.padDetail)
            HStack {
                if let onEdit { Button("Edit", action: onEdit).frame(minHeight: PadStyle.target) }
                Spacer()
                if let onDirect { direct(onDirect) }
            }
        }
        .padRow()
    }

    private var name: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(waypoint.icaoDefinition ?? waypoint.ident)
                .font(.padValue.weight(.semibold))
                .foregroundStyle(isActive ? PadTheme.plan : (isPassed ? .secondary : .primary))
            if !notes.isEmpty {
                Text(notes).font(.padNote).foregroundStyle(.secondary)
            }
            if waypoint.totUtcS != nil {
                PadTimeOnTargetLabel(controller: controller, waypoint: waypoint).font(.padNote).lineLimit(2)
            }
        }
    }

    /// Airway or procedure, altitude and turn instructions, and speed or level changes.
    private var notes: String {
        [
            waypoint.airwayOrProcedureTag, waypoint.effectiveAltitudeDisplayTag,
            waypoint.altitudeConstraint.isAssigned ? "EFB only" : "", waypoint.turnBadgeText,
            waypoint.routeModifier ?? "", waypoint.speedLevelChange ?? "",
            waypoint.isMissedApproach ? "Missed approach" : "",
        ].filter { !$0.isEmpty }.joined(separator: ", ")
    }

    private var spoken: String {
        let values = leg == nil ? [] : Self.cells(leg).flatMap {
            ["\($0.name) \($0.top)", "\($0.bottomName) \($0.bottom)"]
        }
        let target = waypoint.totUtcS.map { "time on target \(FlightDeckController.clock(utcS: $0, isLocal: false))" }
        return ([waypoint.ident, isActive ? "active" : "", notes, target ?? ""] + values)
            .filter { !$0.isEmpty }.joined(separator: ", ")
    }

    @ViewBuilder
    private func direct(_ action: @escaping () -> Void) -> some View {
        Group {
            if isActive {
                Text("Active").font(.padDetail).foregroundStyle(PadTheme.plan)
            } else {
                Button("Direct", action: action)
                    .font(.padDetail)
                    .foregroundStyle(PadTheme.accent)
                    .buttonStyle(.plain)
                    .accessibilityLabel("Fly direct to \(waypoint.ident)")
            }
        }
        .fixedSize(horizontal: layout == .stacked, vertical: false)
        .frame(width: layout == .stacked ? nil : Self.directWidth, alignment: .trailing)
        .frame(minHeight: PadStyle.target)
    }

    private static func shown(_ cells: [Cell], in layout: Layout) -> [Cell] {
        layout == .narrow ? cells.filter { !$0.needsWidth } : cells
    }

    private static func cells(_ leg: NavLog.Leg?) -> [Cell] {
        let wind = leg?.wind.map { wind in
            wind.speedKt < 0.5 ? "Calm" : "\(PadFormat.course(wind.fromTrueDeg))/\(String(format: "%.0f", wind.speedKt))"
        }
        func text(_ value: Double?, _ format: String) -> String { value.map { String(format: format, $0) } ?? "" }
        return [
            Cell(
                name: "Altitude", top: leg.map { PadFormat.nearest(100, $0.altitudeFt) } ?? "",
                bottomName: "Wind, true", bottom: leg == nil ? "" : (wind ?? "No forecast"), needsWidth: true
            ),
            Cell(
                name: "Course", top: leg.map { PadFormat.course($0.courseMagneticDeg) } ?? "",
                bottomName: "Heading", bottom: leg.map { PadFormat.course($0.headingMagneticDeg) } ?? ""
            ),
            Cell(
                name: "Distance", top: text(leg?.distanceNm, "%.1f NM"),
                bottomName: "Groundspeed", bottom: text(leg?.groundspeedKt, "%.0f kt")
            ),
            Cell(
                name: "Time", top: leg.map { PadFormat.duration($0.eteS) } ?? "",
                bottomName: "Arrival", bottom: leg.map { PadFormat.zulu($0.etaUnix) } ?? ""
            ),
            Cell(
                name: "Fuel used", top: text(leg?.fuelGal, "%.1f gal"),
                bottomName: "Left", bottom: text(leg?.fuelRemainingGal, "%.1f gal"), needsWidth: true
            ),
        ]
    }
}
