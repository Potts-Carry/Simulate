import FlightDeckKit
import SwiftUI
import UIKit

extension FlightDeckController {
    /// Routes the plan holds, the active one first.
    var plannedSlots: [PlanSlotId] {
        let record = authoritativePlanRecord
        var slots: [PlanSlotId] = [.active]
        if record?.standby != nil || activeFplEditingSlot == .standby { slots.append(.standby) }
        if record?.plan.alternate1 != nil || record?.alternate1Route != nil { slots.append(.alternate1) }
        if record?.plan.alternate2 != nil || record?.alternate2Route != nil { slots.append(.alternate2) }
        return slots
    }
}

/// Chooses which route of the plan is shown. Hidden while there is only one.
struct PadPlanSlotPicker: View {
    @Bindable var controller: FlightDeckController

    var body: some View {
        let slots = controller.plannedSlots
        if slots.count > 1 {
            Picker("Route shown", selection: $controller.activeFplEditingSlot) {
                ForEach(slots) { Text(name(of: $0)).tag($0) }
            }
            .pickerStyle(.segmented)
        }
    }

    private func name(of slot: PlanSlotId) -> String {
        let destination = controller.waypoints(for: slot).last?.ident
        switch slot {
        case .active: return "Active"
        case .standby: return "Standby"
        case .alternate1, .alternate2: return destination.map { "Alternate \($0)" } ?? slot.displayName
        }
    }
}

/// Shows the route on the map, adds a standby route or an alternate, and chooses which of them the map shows.
struct PadPlanSlotMenu: View {
    @Bindable var controller: FlightDeckController
    let onShowRoute: () -> Void
    @State private var addedAlternate: PlanSlotId?
    @State private var airport = ""
    @State private var problem: String?

    var body: some View {
        let slots = controller.plannedSlots
        Menu("Routes", systemImage: "arrow.triangle.branch") {
            Button("Show the route on the map", systemImage: "map", action: onShowRoute)
                .disabled(controller.waypoints(for: controller.activeFplEditingSlot).count < 2)
            if !slots.contains(.standby) {
                Section("Standby route") {
                    Button("Copy the active route", systemImage: "doc.on.doc", action: copyActive)
                    Button("Paste an ATC amendment", systemImage: "doc.on.clipboard", action: pasteAmendment)
                }
            }
            if let free = [PlanSlotId.alternate1, .alternate2].first(where: { !slots.contains($0) }) {
                Button("Add an alternate", systemImage: "plus") {
                    airport = ""
                    addedAlternate = free
                }
            }
            if slots.count > 1 {
                Section("Also draw on the map") {
                    if slots.contains(.standby) {
                        Toggle("Standby route", isOn: $controller.showStandbyOnMap)
                    }
                    if slots.contains(where: \.isAlternate) {
                        Toggle("Alternates", isOn: $controller.showAlternatesOnMap)
                    }
                }
            }
        }
        .alert("Add an alternate", isPresented: isPresent($addedAlternate)) {
            TextField("Airport, for example KABE", text: $airport)
                .textInputAutocapitalization(.characters)
                .autocorrectionDisabled()
            Button("Add", action: addAlternate)
            Button("Cancel", role: .cancel) {}
        }
        .alert("No amendment to paste", isPresented: isPresent($problem)) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(problem ?? "")
        }
    }

    private func isPresent<Value>(_ value: Binding<Value?>) -> Binding<Bool> {
        Binding { value.wrappedValue != nil } set: { if !$0 { value.wrappedValue = nil } }
    }

    private func copyActive() {
        controller.duplicateActiveToStandby(label: "Standby route")
        controller.activeFplEditingSlot = .standby
    }

    private func pasteAmendment() {
        let text = (UIPasteboard.general.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            problem = "Copy the amended route first, then paste it here."
            return
        }
        let plan = controller.authoritativePlanRecord?.plan
        let departure = plan?.departure?.icaoString
        let destination = plan?.destination?.icaoString
        let amendment = FplBridge.parseAtcAmendment(
            raw: text, activeDeparture: departure, activeDestination: destination
        )
        controller.stageStandbyRoute(
            departure: amendment?.departure ?? departure,
            routeRaw: amendment?.routeRaw ?? text,
            destination: amendment?.destination ?? destination,
            cruisingLevel: amendment?.cruisingLevel,
            source: .atcAmendment,
            label: "ATC amendment",
            note: "Pasted from the clipboard"
        )
        controller.activeFplEditingSlot = .standby
    }

    private func addAlternate() {
        let code = airport.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        guard let slot = addedAlternate, !code.isEmpty else { return }
        _ = controller.applyFormAction(slot == .alternate2 ? .setAlternate2(code) : .setAlternate1(code))
    }
}

extension PlanSlotId {
    var isAlternate: Bool { self == .alternate1 || self == .alternate2 }
}

/// Compares the standby route with the active one and says what to do with it.
struct PadPlanStandbySection: View {
    let controller: FlightDeckController
    let standby: StandbyPlanSlot
    @State private var confirmsDiscard = false

    var body: some View {
        PadSection(standby.source == .atcAmendment ? "ATC amendment" : "Standby route") {
            if let change {
                PadValueRow(label: "Compared with the active route", value: change)
                PadDivider()
            }
            ForEach(differences, id: \.self) { line in
                Text(line).font(.padBody).padRow()
                PadDivider()
            }
            if let unknown = controller.compiledRoute(for: .standby)?.unresolvedTokens, !unknown.isEmpty {
                PadStatusLabel(status: .caution, text: FlightPlanRustBridge.describeUnresolved(unknown)).padRow()
                PadDivider()
            }
            HStack(spacing: PadStyle.Space.medium) {
                Button("Activate") { controller.promoteStandbyToActive() }
                    .buttonStyle(.borderedProminent)
                Button("Swap with active") { controller.swapActiveAndStandby() }
                    .buttonStyle(.bordered)
                Spacer()
                Button("Discard", role: .destructive) { confirmsDiscard = true }
                    .buttonStyle(.borderless)
            }
            .controlSize(.large)
            .padRow()
        }
        .alert("Discard the standby route?", isPresented: $confirmsDiscard) {
            Button("Discard", role: .destructive) { controller.discardStandby() }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var differences: [String] {
        guard let record = controller.authoritativePlanRecord else { return [] }
        let form = try? FplBridge.planFormInit(record: record, authGate: controller.authSessionGate)
        return form?.standbyDiffSummary ?? []
    }

    /// Both flights with their own winds, or nothing while one of them is unknown.
    private var change: String? {
        guard let active = controller.planEvaluation(for: .active)?.log,
              let standby = controller.planEvaluation(for: .standby)?.log else { return nil }
        let minutes = Int(((standby.eteS - active.eteS) / 60).rounded())
        return [
            Self.signed(standby.distanceNm - active.distanceNm, "%.1f NM"),
            Self.signed(Double(minutes), "%.0f min"),
            Self.signed(standby.fuel.tripGal - active.fuel.tripGal, "%.1f gal"),
        ].joined(separator: ", ")
    }

    private static func signed(_ value: Double, _ format: String) -> String {
        let text = String(format: format, abs(value))
        guard abs(value) >= 0.05 else { return text }
        return (value < 0 ? "−" : "+") + text
    }
}

/// Offers a diversion to the alternate that is shown.
struct PadPlanAlternateSection: View {
    let controller: FlightDeckController
    let slot: PlanSlotId

    var body: some View {
        PadSection("Diversion", note: "The route is put in standby, so the active route stays until you activate it.") {
            Button {
                controller.divertToAlternate(slot)
                controller.activeFplEditingSlot = .standby
            } label: {
                Label("Plan a diversion to \(controller.waypoints(for: slot).last?.ident ?? "the alternate")",
                      systemImage: "arrow.uturn.right")
                    .font(.padBody)
                    .foregroundStyle(PadTheme.accent)
                    .padRow()
            }
            .buttonStyle(.plain)
        }
    }
}
