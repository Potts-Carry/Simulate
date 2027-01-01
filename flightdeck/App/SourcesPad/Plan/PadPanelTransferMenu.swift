import FlightDeckKit
import SwiftUI
import UIKit

/// Dedicated ForeFlight-style `((✈))` toolbar menu for sending and receiving panel flight plans.
struct PadPanelTransferMenu: View {
    @Environment(\.openURL) private var openURL
    @Bindable var controller: FlightDeckController
    let onNotice: (PadRouteNotice) -> Void
    let onImportedFromPanel: () -> Void

    private var isActiveRouteEmpty: Bool { controller.flightPlanWaypoints.isEmpty }

    private var hasProcedures: Bool {
        controller.activeDepartureProcedure != nil
            || controller.activeArrivalProcedure != nil
            || controller.activeApproachProcedure != nil
    }

    var body: some View {
        let status = controller.panelStatus
        Menu {
            if status.receiver.routeControls {
                Section(status.panelModel.isEmpty ? "Panel" : status.panelModel) {
                    Button("Send to panel", systemImage: "square.and.arrow.up") {
                        send(.enrouteFixesOnly)
                    }
                    .disabled(isActiveRouteEmpty)
                    if hasProcedures {
                        Button("Send with procedures", systemImage: "square.and.arrow.up.on.square") {
                            send(.garminGfpProcedures)
                        }
                        .disabled(isActiveRouteEmpty)
                    }
                    Button {
                        _ = getFromPanel()
                    } label: {
                        Label {
                            Text("Get from panel")
                            if !status.panelWaypoints.isEmpty {
                                Text(status.panelRoutePreview)
                            }
                        } icon: {
                            Image(systemName: "square.and.arrow.down")
                        }
                    }
                }
                Section {
                    Toggle("Auto-sync from panel", systemImage: "arrow.down.circle", isOn: $controller.autoSyncPanelRoute)
                }
                if controller.isPanelConnected {
                    Section {
                        Button("Paste route and send to panel", systemImage: "doc.on.clipboard.fill", action: pasteAndSend)
                        Button("Get from panel and open in ForeFlight", systemImage: "arrow.triangle.swap") {
                            if getFromPanel(), let link = foreFlightLink { openURL(link) }
                        }
                    }
                }
            }
            if !controller.panelSetAside.isEmpty {
                Menu("Set aside") {
                    ForEach(controller.panelSetAside) { point in
                        Text("\(point.ident) · \(PadPanelSetAside.detail(point))")
                    }
                }
            }
            Menu("Panel status") {
                Text(connectionWords)
                Text(status.panelRoutePreview)
                if let departure = status.panelDepartureTag { Text("Departure: \(departure)") }
                if let arrival = status.panelArrivalTag { Text("Arrival: \(arrival)") }
                if let approach = status.panelApproachTag { Text("Approach: \(approach)") }
                if let line = status.panelGuidance.text {
                    Text(line).foregroundStyle(status.panelGuidance.stale ? PadTheme.disabled : PadTheme.plan)
                } else if let from = status.panelActiveLegFrom, let to = status.panelActiveLegTo {
                    Text("Flying from \(from) to \(to)")
                }
                if let hold = status.panelGuidance.hold {
                    Text(hold.text).foregroundStyle(hold.stale ? PadTheme.disabled : PadTheme.plan)
                }
                Text("Routes received: \(status.panelRouteRxCount), sent: \(status.panelRouteTxCount)")
                Text(
                    controller.autoSyncPanelRoute
                        ? "Panel edits load automatically (panel → \(PadDevice.name) only)"
                        : "Manual only — tap Get from panel to load"
                )
                Text("Altitudes and turns stay on this \(PadDevice.name)")
            }
        } label: {
            PadPanelTransferIcon(
                isConnected: controller.isPanelConnected && !status.receiver.silent,
                isAuthenticated: status.panelAuthenticated
            )
        }
        .accessibilityLabel("Panel route transfer")
        .accessibilityValue(connectionWords)
    }

    private var connectionWords: String {
        guard controller.isPanelConnected else { return "Not connected" }
        if controller.panelStatus.receiver.silent { return "No panel messages" }
        return controller.panelStatus.panelAuthenticated
            ? "Connected"
            : "Connected, not yet accepted by the panel"
    }

    private var foreFlightLink: URL? {
        FlightPlanExchange.foreFlightLaunchURL(
            waypoints: controller.flightPlanWaypoints,
            cruiseKtas: controller.plannedCruiseKtas,
            cruiseAltitudeFt: controller.plannedCruiseAltitudeFt
        )
    }

    @discardableResult
    private func getFromPanel() -> Bool {
        let answer = controller.askPanelForRoute()
        if answer.isReceived { onImportedFromPanel() }
        onNotice(answer.notice)
        return answer.isReceived
    }

    private func send(_ mode: PanelFlightPlanTransferMode) {
        let notice = controller.sendRouteToPanel(mode)
        if controller.panelSendWarning == nil, !controller.waitingForPanel { onNotice(notice) }
    }

    private func pasteAndSend() {
        let text = UIPasteboard.general.string ?? ""
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            onNotice(.caution("Nothing to paste. Copy a route or a ForeFlight link first."))
            return
        }
        let result = controller.importExternalFlightPlan(textOrUrlString: text)
        let read = PadRouteNotice.imported(result, isActiveRoute: true)
        guard result.succeeded else {
            onNotice(read)
            return
        }
        onImportedFromPanel()
        guard result.isComplete else {
            onNotice(.caution("\(read.text) The route was not sent to the panel."))
            return
        }
        let sent = controller.sendRouteToPanel(.enrouteFixesOnly)
        guard controller.panelSendWarning == nil, !controller.waitingForPanel else { return }
        onNotice(PadRouteNotice(status: sent.status, text: "\(read.text) \(sent.text)"))
    }
}

/// Template-rendered airplane radiating symmetric radio waves (`((✈))`) matching cockpit panel transfer glyphs.
struct PadPanelTransferIcon: View {
    let isConnected: Bool
    let isAuthenticated: Bool

    var body: some View {
        Image(uiImage: Self.templateGlyph)
            .renderingMode(.template)
            .accessibilityHidden(true)
            .overlay(alignment: .topTrailing) {
                if isConnected {
                    Circle()
                        .fill(isAuthenticated ? PadTheme.active : PadTheme.caution)
                        .frame(width: 7, height: 7)
                        .offset(x: 3, y: -2)
                        .accessibilityHidden(true)
                }
            }
    }

    private static let templateGlyph: UIImage = {
        let size = CGSize(width: 26, height: 19)
        let renderer = UIGraphicsImageRenderer(size: size)
        let image = renderer.image { ctx in
            let gc = ctx.cgContext
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            gc.setStrokeColor(UIColor.label.cgColor)
            gc.setLineCap(.round)
            gc.setLineWidth(1.55)

            // Symmetric inner and outer radio arcs flanking the centered airplane.
            let arcs: [(radius: CGFloat, span: CGFloat)] = [
                (7.8, 0.78),
                (11.0, 0.88),
            ]
            for arc in arcs {
                gc.addArc(center: center, radius: arc.radius, startAngle: .pi - arc.span, endAngle: .pi + arc.span, clockwise: false)
                gc.strokePath()
                gc.addArc(center: center, radius: arc.radius, startAngle: -arc.span, endAngle: arc.span, clockwise: false)
                gc.strokePath()
            }

            if let plane = UIImage(
                systemName: "airplane",
                withConfiguration: UIImage.SymbolConfiguration(pointSize: 10.5, weight: .semibold)
            )?.withRenderingMode(.alwaysOriginal).withTintColor(.label) {
                let pSize = plane.size
                // Rotate SF Symbol airplane (points right) counter-clockwise 90° so nose points up.
                gc.saveGState()
                gc.translateBy(x: center.x, y: center.y)
                gc.rotate(by: -.pi / 2)
                plane.draw(in: CGRect(x: -pSize.width / 2, y: -pSize.height / 2, width: pSize.width, height: pSize.height))
                gc.restoreGState()
            }
        }
        return image.withRenderingMode(.alwaysTemplate)
    }()
}
