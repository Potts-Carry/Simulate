import FlightDeckKit
import SwiftUI

extension FlightDeckController {
    static let cruiseAltitudes = 500...45_000
    static let cruiseSpeeds = 45.0...480.0
    static let cruiseBurns = 2.0...180.0

    func setCruiseAltitude(_ feet: Int) {
        let feet = min(max(feet, Self.cruiseAltitudes.lowerBound), Self.cruiseAltitudes.upperBound)
        guard feet != plannedCruiseAltitudeFt else { return }
        plannedCruiseAltitudeFt = feet
        syncCruisePerformanceToActiveRecord(isAltitudeChosen: true)
    }

    func setCruiseSpeed(_ knots: Double) {
        let knots = min(max(knots, Self.cruiseSpeeds.lowerBound), Self.cruiseSpeeds.upperBound)
        guard knots != plannedCruiseKtas else { return }
        plannedCruiseKtas = knots
        syncCruisePerformanceToActiveRecord()
    }

    /// Keeps the fuel on board: it is filed as endurance, which depends on the burn.
    func setCruiseBurn(_ gallonsPerHour: Double) {
        let onBoard = plannedFuelOnBoardGal
        plannedFuelFlowGph = min(max(gallonsPerHour, Self.cruiseBurns.lowerBound), Self.cruiseBurns.upperBound)
        if let onBoard { setPlannedFuelOnBoard(gallons: onBoard) }
    }
}

/// A planned value that can be typed.
private enum PadPlanNumber: Identifiable {
    case altitude, speed, burn, fuel

    var id: Self { self }

    var question: String {
        switch self {
        case .altitude: "Cruise altitude in feet"
        case .speed: "True airspeed in knots"
        case .burn: "Cruise burn in gallons per hour"
        case .fuel: "Fuel on board in gallons"
        }
    }
}

private struct PadPlanNumberEditor: ViewModifier {
    let controller: FlightDeckController
    @Binding var edited: PadPlanNumber?
    @State private var text = ""

    func body(content: Content) -> some View {
        content.alert(
            edited?.question ?? "",
            isPresented: Binding { edited != nil } set: { if !$0 { edited = nil } },
            presenting: edited
        ) { number in
            TextField("Value", text: $text).keyboardType(.decimalPad)
            Button("Set") { apply(number) }
            Button("Cancel", role: .cancel) {}
        }
        .onChange(of: edited) { _, _ in text = "" }
    }

    private func apply(_ number: PadPlanNumber) {
        let typed = text.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: ",", with: ".")
        guard let value = Double(typed), value.isFinite, value >= 0 else { return }
        switch number {
        case .altitude: controller.setCruiseAltitude(Int(min(value, 1e6)))
        case .speed: controller.setCruiseSpeed(value)
        case .burn: controller.setCruiseBurn(value)
        case .fuel: controller.setPlannedFuelOnBoard(gallons: value)
        }
    }
}

/// Altitude, speed and burn, with the same flight at other altitudes.
struct PadPlanCruiseSection: View {
    let controller: FlightDeckController
    let slot: PlanSlotId
    @State private var edited: PadPlanNumber?

    var body: some View {
        PadSection("Cruise", note: note) {
            PadAdjustRow(
                label: "Altitude", value: PadFormat.altitude(Double(controller.plannedCruiseAltitudeFt)),
                onEdit: { edited = .altitude }, onStep: { controller.setCruiseAltitude(controller.plannedCruiseAltitudeFt + $0 * 500) }
            )
            PadDivider()
            PadAdjustRow(
                label: "True airspeed", value: String(format: "%.0f kt", controller.plannedCruiseKtas),
                onEdit: { edited = .speed }, onStep: { controller.setCruiseSpeed(controller.plannedCruiseKtas + Double($0) * 5) }
            )
            PadDivider()
            PadAdjustRow(
                label: "Burn", value: String(format: "%.1f gal/h", controller.plannedFuelFlowGph),
                onEdit: { edited = .burn }, onStep: { controller.setCruiseBurn(controller.plannedFuelFlowGph + Double($0) * 0.5) }
            )
            if let options = controller.planEvaluation(for: slot)?.altitudes, options.count > 1 {
                PadDivider()
                PadPlanAltitudeTable(options: options, plannedFt: Double(controller.plannedCruiseAltitudeFt)) {
                    controller.setCruiseAltitude(Int($0))
                }
            }
        }
        .modifier(PadPlanNumberEditor(controller: controller, edited: $edited))
    }

    private var note: String? {
        guard let log = controller.planEvaluation(for: slot)?.log else { return nil }
        if log.topAltitudeFt + 1 < Double(controller.plannedCruiseAltitudeFt) {
            return "The route is too short to reach the cruise altitude. The flight tops out at "
                + "\(PadFormat.nearest(100, log.topAltitudeFt))."
        }
        return log.climbDescentAssumed ? "Climb and descent use typical figures, not this aircraft's own." : nil
    }
}

/// The same flight at each altitude that suits its course. A tap plans that altitude.
struct PadPlanAltitudeTable: View {
    let options: [AltitudeOption]
    let plannedFt: Double
    let onSelect: (Double) -> Void

    var body: some View {
        let quickest = options.filter(\.reached).min { $0.eteS < $1.eteS }
        VStack(spacing: 0) {
            row(cells: ["Altitude", "Wind", "Air", "Time", "Fuel"])
                .font(.padNote)
                .foregroundStyle(.secondary)
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.vertical, PadStyle.Space.small)
                .accessibilityHidden(true)
            ForEach(options) { option in
                PadDivider()
                Button { onSelect(option.altitudeFt) } label: { label(for: option, isQuickest: option == quickest) }
                    .buttonStyle(.plain)
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(isPlanned(option) ? [.isButton, .isSelected] : .isButton)
            }
        }
    }

    private func label(for option: AltitudeOption, isQuickest: Bool) -> some View {
        row(cells: [
            PadFormat.altitude(option.altitudeFt),
            option.meanHeadwindKt.map(PadFormat.headwind) ?? "–",
            option.temperatureC.map(PadFormat.temperature) ?? "–",
            option.reached ? PadFormat.duration(option.eteS) : "Too high",
            option.reached ? String(format: "%.1f gal", option.fuelGal) : "",
        ], isPlanned: isPlanned(option), isQuickest: isQuickest)
        .font(.padDetail)
        .foregroundStyle(option.reached ? .primary : .secondary)
        .padding(.horizontal, PadStyle.Space.large)
        .frame(minHeight: PadStyle.target)
        .contentShape(Rectangle())
    }

    private func row(cells: [String], isPlanned: Bool = false, isQuickest: Bool = false) -> some View {
        HStack(spacing: PadStyle.Space.small) {
            HStack(spacing: PadStyle.Space.tight) {
                Text(cells.first ?? "")
                if isPlanned {
                    Image(systemName: "checkmark").foregroundStyle(PadTheme.accent).accessibilityLabel("Planned")
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            ForEach(Array(cells.dropFirst().enumerated()), id: \.offset) { index, cell in
                HStack(spacing: PadStyle.Space.tight) {
                    if isQuickest, index == 2 {
                        Image(systemName: "hare")
                            .imageScale(.small)
                            .foregroundStyle(.secondary)
                            .accessibilityLabel("Quickest")
                    }
                    Text(cell).layoutPriority(1)
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
        .lineLimit(1)
        .minimumScaleFactor(0.8)
    }

    private func isPlanned(_ option: AltitudeOption) -> Bool { abs(option.altitudeFt - plannedFt) < 1 }
}

/// Fuel on board against what the flight needs.
struct PadPlanFuelSection: View {
    let controller: FlightDeckController
    let slot: PlanSlotId
    @State private var edited: PadPlanNumber?
    @State private var showsParts = false

    var body: some View {
        let fuel = controller.planEvaluation(for: slot)?.log.fuel
        PadSection("Fuel", note: fuel.map { "Reserve: \(PadFormat.duration($0.reserveMin * 60)) h, \($0.reserveCitation)." }) {
            if !slot.isAlternate {
                onBoard
                PadDivider()
            }
            if let fuel {
                Button { withAnimation(.snappy) { showsParts.toggle() } } label: {
                    HStack {
                        Text("Needed").font(.padBody)
                        Spacer()
                        Text(PadFormat.gallons(fuel.requiredGal)).font(.padValue).foregroundStyle(.secondary)
                        PadDisclosure(isOpen: showsParts)
                    }
                    .padRow()
                }
                .buttonStyle(.plain)
                if showsParts { parts(of: fuel) }
                if let landing = fuel.landingGal {
                    PadDivider()
                    PadValueRow(
                        label: "Left at landing", value: PadFormat.gallons(landing),
                        detail: fuel.landingEnduranceMin.map { "\(PadFormat.duration($0 * 60)) h at cruise burn" },
                        status: (fuel.marginGal ?? 0) < 0 ? .stop : nil
                    )
                }
            } else {
                PadPlaceholder(kind: .loading, title: "Working out the fuel")
            }
        }
        .modifier(PadPlanNumberEditor(controller: controller, edited: $edited))
    }

    private var onBoard: some View {
        let gallons = controller.plannedFuelOnBoardGal
        let usable = controller.usableFuelGal
        return PadAdjustRow(
            label: "On board", value: gallons.map(PadFormat.gallons) ?? "Not set",
            detail: usable.map { "\(PadFormat.gallons($0)) usable" },
            onEdit: { edited = .fuel }
        ) { step in
            let next = max((gallons ?? usable ?? 0).rounded() + Double(gallons == nil ? 0 : step), 0)
            controller.setPlannedFuelOnBoard(gallons: min(next, usable ?? .infinity))
        }
    }

    @ViewBuilder
    private func parts(of fuel: NavLog.Fuel) -> some View {
        let rows: [(String, Double)] = [
            ("Taxi", fuel.taxiGal), ("Trip", fuel.tripGal),
        ] + (fuel.alternateGal.map { [("To the alternate", $0)] } ?? []) + [("Reserve", fuel.reserveGal)]
        ForEach(rows, id: \.0) { name, gallons in
            HStack {
                Text(name)
                Spacer()
                Text(PadFormat.gallons(gallons))
            }
            .font(.padDetail)
            .foregroundStyle(.secondary)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.small)
            .accessibilityElement(children: .combine)
        }
    }
}
