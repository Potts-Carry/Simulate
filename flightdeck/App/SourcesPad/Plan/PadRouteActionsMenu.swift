import FlightDeckKit
import SwiftUI
import UIKit

/// Everything done to the route as a whole: reversing, exchanging it with files, other apps and the
/// panel, and clearing it.
///
/// Files, other apps and the panel always exchange the active route, also while another one is edited.
struct PadRouteActionsMenu: View {
    @Environment(\.openURL) private var openURL
    @Bindable var controller: FlightDeckController
    /// Points of the route being edited.
    let waypoints: [FlightPlanWaypoint]
    let isActiveRoute: Bool
    /// Offers undo and redo here, for text sizes at which they have no room beside the title.
    let includesHistory: Bool
    @Binding var selectedIndex: Int?
    @Binding var insertionIndex: Int
    let onNotice: (PadRouteNotice) -> Void
    let onUndo: () -> Void
    let onRedo: () -> Void
    let onReverse: () -> Void
    let onImportFile: () -> Void
    let onClear: () -> Void

    private var isActiveRouteEmpty: Bool { controller.flightPlanWaypoints.isEmpty }

    private var hasProcedures: Bool {
        controller.activeDepartureProcedure != nil
            || controller.activeArrivalProcedure != nil
            || controller.activeApproachProcedure != nil
    }

    var body: some View {
        Menu {
            Section {
                if includesHistory {
                    Button("Undo", systemImage: "arrow.uturn.backward", action: onUndo)
                        .disabled(!controller.canUndoFlightPlan)
                    Button("Redo", systemImage: "arrow.uturn.forward", action: onRedo)
                        .disabled(!controller.canRedoFlightPlan)
                }
                Button("Reverse route", systemImage: "arrow.left.arrow.right", action: onReverse)
                    .disabled(waypoints.count < 2)
            }
            if controller.primaryBody == .earth {
                importSection
                exportSection
                panelSection
            }
            Section {
                Button("Clear route", systemImage: "trash", role: .destructive, action: onClear)
                    .disabled(waypoints.isEmpty)
            }
        } label: {
            PadRouteHeaderSymbol(name: "ellipsis.circle")
        }
        .accessibilityLabel("Route actions")
    }

    // MARK: - Sections

    private var importSection: some View {
        Section {
            Button("Import file…", systemImage: "folder", action: onImportFile)
            Button("Paste route", systemImage: "doc.on.clipboard") {
                selectedIndex = nil
                guard let text = clipboard(expecting: "a route or a ForeFlight link") else { return }
                onNotice(imported(controller.importExternalFlightPlan(textOrUrlString: text)))
            }
            Button(action: pasteAmendment) {
                Label {
                    Text("Paste ATC amendment")
                    Text("Goes to the standby route")
                } icon: {
                    Image(systemName: "doc.badge.clock")
                }
            }
        } header: {
            if !isActiveRoute { Text("Active route") }
        }
    }

    @ViewBuilder
    private var exportSection: some View {
        if !isActiveRouteEmpty {
            Section {
                if let link = foreFlightLink {
                    Button("Open in ForeFlight", systemImage: "arrow.up.forward.app") { openURL(link) }
                }
                PadRouteShareButton(controller: controller)
            }
        }
    }

    private var panelSection: some View {
        let status = controller.panelStatus
        return Section(status.panelModel.isEmpty ? "Panel" : status.panelModel) {
            Button("Send to panel", systemImage: "square.and.arrow.up") {
                onNotice(controller.sendRouteToPanel(.enrouteFixesOnly))
            }
            .disabled(isActiveRouteEmpty)
            if hasProcedures {
                Button("Send with procedures", systemImage: "square.and.arrow.up.on.square") {
                    onNotice(controller.sendRouteToPanel(.garminGfpProcedures))
                }
                .disabled(isActiveRouteEmpty)
            }
            if controller.isPanelConnected {
                Button("Paste route and send to panel", systemImage: "doc.on.clipboard.fill", action: pasteAndSend)
            }
            Button("Get from panel", systemImage: "square.and.arrow.down") {
                _ = getFromPanel()
            }
            if controller.isPanelConnected {
                Button("Get from panel and open in ForeFlight", systemImage: "arrow.triangle.swap") {
                    if getFromPanel(), let link = foreFlightLink { openURL(link) }
                }
            }
            Menu("Panel status") {
                Text(connectionWords)
                Text(controller.panelStatus.panelRoutePreview)
                if let departure = status.panelDepartureTag { Text("Departure: \(departure)") }
                if let arrival = status.panelArrivalTag { Text("Arrival: \(arrival)") }
                if let approach = status.panelApproachTag { Text("Approach: \(approach)") }
                if let from = status.panelActiveLegFrom, let to = status.panelActiveLegTo {
                    Text("Flying from \(from) to \(to)")
                }
                Text("Altitudes and turns are not sent")
            }
        }
    }

    // MARK: - Words

    private var connectionWords: String {
        guard controller.isPanelConnected else { return "Not connected" }
        return controller.panelStatus.panelAuthenticated ? "Connected" : "Connected, not yet accepted by the panel"
    }

    private func imported(_ result: ExternalFlightPlanImportResult) -> PadRouteNotice {
        if result.succeeded { insertionIndex = Int.max }
        return .imported(result, isActiveRoute: isActiveRoute)
    }

    /// Text on the clipboard. Tells the pilot what to copy when there is none.
    private func clipboard(expecting content: String) -> String? {
        let text = UIPasteboard.general.string ?? ""
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            onNotice(.caution("Nothing to paste. Copy \(content) first."))
            return nil
        }
        return text
    }

    private var foreFlightLink: URL? {
        FlightPlanExchange.foreFlightLaunchURL(
            waypoints: controller.flightPlanWaypoints,
            cruiseKtas: controller.plannedCruiseKtas,
            cruiseAltitudeFt: controller.plannedCruiseAltitudeFt
        )
    }

    // MARK: - Exchange

    private func pasteAmendment() {
        selectedIndex = nil
        guard let text = clipboard(expecting: "the amended route")?
            .trimmingCharacters(in: .whitespacesAndNewlines) else { return }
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
            note: "Pasted from clipboard"
        )
        controller.activeFplEditingSlot = .standby
        insertionIndex = Int.max
        let level = amendment?.cruisingLevel.map { ", cruising \($0.icaoString)" } ?? ""
        onNotice(.good("The amendment is the standby route\(level). The active route has not changed."))
    }

    private func pasteAndSend() {
        selectedIndex = nil
        guard let text = clipboard(expecting: "a route or a ForeFlight link") else { return }
        let result = controller.importExternalFlightPlan(textOrUrlString: text)
        let read = imported(result)
        guard result.succeeded else {
            onNotice(read)
            return
        }
        // Points that were skipped matter more once the route has left the iPad.
        let sent = controller.sendRouteToPanel(.enrouteFixesOnly)
        onNotice(
            PadRouteNotice(
                status: read.status == .caution ? .caution : sent.status, text: "\(read.text) \(sent.text)"
            )
        )
    }

    private func getFromPanel() -> Bool {
        selectedIndex = nil
        let answer = controller.askPanelForRoute()
        if answer.isReceived { insertionIndex = Int.max }
        onNotice(answer.notice)
        return answer.isReceived
    }
}

/// Shares the active route as a file.
///
/// Its own view, because the file is written whenever the body runs, and it should run only when
/// the route changes and not with every typed letter.
private struct PadRouteShareButton: View {
    let controller: FlightDeckController

    var body: some View {
        if let file = controller.exportGarminFplTemporaryFile() {
            ShareLink(item: file) {
                Label("Share file…", systemImage: "square.and.arrow.up")
            }
        }
    }
}

/// Symbol button in the title line of the section. The target is larger than the title line.
struct PadRouteHeaderSymbol: View {
    let name: String

    var body: some View {
        Image(systemName: name)
            .font(.body)
            .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            .contentShape(Rectangle())
            .padding(.vertical, -PadStyle.Space.medium)
    }
}

extension PadRouteNotice {
    /// Outcome of reading a route from a file, a link or pasted text.
    static func imported(_ result: ExternalFlightPlanImportResult, isActiveRoute: Bool) -> Self {
        let missing = result.unresolvedTokens.isEmpty
            ? "" : " Not found: \(result.unresolvedTokens.joined(separator: ", "))."
        if result.succeeded {
            let place = isActiveRoute ? "" : " to the active route"
            let text = "Imported \(PadRouteWords.points(result.waypointCount))\(place).\(missing)"
            return missing.isEmpty ? .good(text) : .caution(text)
        }
        return .caution(missing.isEmpty ? "\(result.message)." : "No route imported.\(missing)")
    }
}
