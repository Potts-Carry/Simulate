import FlightDeckKit
import SwiftUI
import UIKit

/// Everything done to the route as a whole: reversing, exchanging it with files and other apps,
/// and clearing it.
///
/// Files and other apps always exchange the active route, also while another one is edited.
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

    // MARK: - Words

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
        guard let text = clipboard(expecting: "the amended route") else { return }
        do {
            let reading = try controller.stageAtcAmendment(text)
            insertionIndex = Int.max
            let level = reading.amendment.cruisingLevel.map { ", cruising \($0.icaoString)" } ?? ""
            let done = "The amendment is the standby route\(level). The active route has not changed. \(reading.note)."
            onNotice(reading.amendment.unread.isEmpty ? .good(done) : .caution(done))
        } catch {
            onNotice(.caution(error.localizedDescription))
        }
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
        let missing = result.unresolvedNote
        if result.succeeded {
            let place = isActiveRoute ? "" : " to the active route"
            let text = "Imported \(PadRouteWords.points(result.waypointCount))\(place)."
            return result.isComplete ? .good(text) : .caution("\(text) \(missing)")
        }
        return .caution(missing.isEmpty ? "\(result.message)." : "No route imported. \(missing)")
    }
}
