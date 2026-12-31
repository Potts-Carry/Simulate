import FlightDeckKit
import SwiftUI

/// The HUD is touch-transparent. Only these controls beside it accept settings.
struct PadBaroDial: View {
    let controller: FlightDeckController
    @State private var isOpen = false
    @AppStorage("sokoly.efb.altimeterUnit") private var unit: AltimeterUnit = .inHg
    @State private var clicks = 0

    var body: some View {
        if let tape = controller.hudAltimetry {
            VStack(alignment: .trailing, spacing: PadMetrics.controlSpacing) {
                if let notice = tape.notice {
                    PadMapNotice {
                        PadStatusLabel(status: .caution, text: notice.rawValue)
                    }
                }
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: PadMetrics.controlSpacing) { controls(tape) }
                    VStack(alignment: .trailing, spacing: PadMetrics.controlSpacing) { controls(tape) }
                }
            }
            .font(.padDetail.weight(.semibold))
            .buttonStyle(.plain)
            .sensoryFeedback(.selection, trigger: clicks)
            .transaction { $0.animation = nil }
            .sheet(isPresented: $isOpen) {
                BaroControls(controller: controller, unit: $unit)
                    .padSheet()
                    .padSheetHeights([.medium, .large])
            }
        }
    }

    @ViewBuilder
    private func controls(_ tape: HudAltimetry) -> some View {
        if let offer = tape.offer, let command = unit.accept(offer) {
            Button {
                if controller.dialAltimeter(command.action, value: command.value) {
                    clicks &+= 1
                }
            } label: {
                Text("\(offer.id) \(unit.text(offer)) · Use").padDockButton()
            }
        } else if tape.offerStd {
            Button {
                if controller.dialAltimeter(.standard) { clicks &+= 1 }
            } label: {
                Text("STD").padDockButton()
            }
        }
        Button { isOpen = true } label: {
            HStack(spacing: PadStyle.Space.small) {
                Image(systemName: "dial.medium")
                if let setting = tape.setting {
                    Text(setting.standard ? "STD" : unit.text(setting))
                    Text("· GPS \(tape.gpsFt.map(PadFormat.feet) ?? "–")")
                } else {
                    Text("Set baro")
                }
            }
            .padDockButton()
        }
        .accessibilityHint("Open the altimeter dial")
    }
}

private struct BaroControls: View {
    let controller: FlightDeckController
    @Binding var unit: AltimeterUnit
    @Environment(\.dismiss) private var dismiss
    @State private var interaction = 0
    @State private var clicks = 0
    @State private var dragged = 0

    var body: some View {
        NavigationStack {
            PadPage {
                if let tape = controller.hudAltimetry {
                    PadSection(note: "This dial can’t read or change the panel altimeter setting.") {
                        Picker("Pressure units", selection: $unit) {
                            Text("inHg").tag(AltimeterUnit.inHg)
                            Text("hPa").tag(AltimeterUnit.hpa)
                        }
                        .pickerStyle(.segmented)
                        .padRow()
                        .onChange(of: unit) { interaction &+= 1 }
                        dial(tape)
                        PadDivider()
                        PadMetricGrid {
                            PadMetric(label: tape.setting == nil ? "Baro preview" : tape.dial.standard ? "STD" : "Baro",
                                      value: tape.previewFt.map(PadFormat.feet), usual: "12,345 ft")
                            PadMetric(label: "GPS", value: tape.gpsFt.map(PadFormat.feet), usual: "12,345 ft")
                        }
                        .padRow()
                        if let notice = tape.notice {
                            PadStatusLabel(status: .caution, text: notice.rawValue).padRow()
                        }
                    }
                    reports(tape)
                }
            }
            .navigationTitle("Altimeter")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { PadCloseItem { dismiss() } }
        }
        .sensoryFeedback(.selection, trigger: clicks)
        .simultaneousGesture(DragGesture(minimumDistance: 0).onChanged { _ in interaction &+= 1 })
        .task(id: interaction) {
            do { try await Task.sleep(for: .seconds(5)) } catch { return }
            guard !Task.isCancelled else { return }
            dismiss()
        }
    }

    private func dial(_ tape: HudAltimetry) -> some View {
        HStack(spacing: PadStyle.Space.small) {
            Button { step(-1) } label: {
                Image(systemName: "minus").padRoundButton(diameter: PadStyle.target)
            }
            .accessibilityLabel("Decrease setting")
            Text(unit.text(tape.dial))
                .font(.padTitle.monospacedDigit())
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity, minHeight: PadStyle.target)
                .padField()
                .contentShape(Rectangle())
                .gesture(DragGesture().onChanged { drag in
                    let ticks = Int(drag.translation.width / PadStyle.Space.small)
                    if ticks != dragged {
                        step(ticks - dragged)
                        dragged = ticks
                    }
                }.onEnded { _ in dragged = 0 })
                .accessibilityLabel("Altimeter setting")
                .accessibilityValue(unit.text(tape.dial))
                .accessibilityHint("Drag left or right to adjust")
                .accessibilityAdjustableAction { direction in
                    switch direction {
                    case .increment: step(1)
                    case .decrement: step(-1)
                    @unknown default: break
                    }
                }
            Button { step(1) } label: {
                Image(systemName: "plus").padRoundButton(diameter: PadStyle.target)
            }
            .accessibilityLabel("Increase setting")
        }
        .buttonStyle(.plain)
        .padRow()
    }

    private func reports(_ tape: HudAltimetry) -> some View {
        PadSection {
            if let station = tape.station {
                let source = "\(station.id) · \(PadFormat.zulu(station.observed))"
                if let offer = tape.offer, let command = unit.accept(offer) {
                    Button {
                        select(command.action, command.value)
                    } label: {
                        PadValueRow(label: source, value: "\(unit.text(offer)) · Use")
                    }
                } else {
                    PadValueRow(label: source, value: unit.text(station))
                }
                PadDivider()
            }
            if let field = tape.field {
                PadValueRow(label: "For \(field.id) elevation", value: unit.text(field),
                            detail: PadFormat.feet(field.elevationFt))
                PadDivider()
            }
            Button { select(.standard, 0) } label: {
                PadValueRow(label: "STD", value: unit == .hpa ? "1013.25 hPa" : "29.92 inHg")
            }
            if tape.setting != nil {
                PadDivider()
                Button("Use GPS altitude") { select(.useGps, 0) }
                    .padRow()
            }
        }
    }

    private func step(_ ticks: Int) {
        select(unit == .hpa ? .stepHpa : .stepInches, Int32(clamping: ticks))
    }

    private func select(_ action: AltimeterAction, _ value: Int32) {
        interaction &+= 1
        if controller.dialAltimeter(action, value: value) { clicks &+= 1 }
    }
}
