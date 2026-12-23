import SwiftUI
import FlightDeckKit
#if canImport(UIKit)
import UIKit
#endif

/// Thin SwiftUI Flight Plan List strictly driven by Rust `FlightPlanListView` (F-01..F-04, E-01, I-01).
struct PadFlightPlanListSheet: View {
    @Bindable var controller: FlightDeckController
    var onOpenFiling: ((FlightPlanRecord) -> Void)? = nil
    @Environment(\.dismiss) private var dismiss

    @State private var errorMessage: String?
    @State private var syncStatusMessage: String?
    @State private var isSyncing: Bool = false
    @State private var previousIdleTimerDisabled: Bool = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    TimelineView(.periodic(from: .now, by: 1)) { context in
                        HStack {
                            Label("UTC (Zulu)", systemImage: "clock")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                            Spacer()
                            Text(Self.formatUtcDateTime(context.date))
                                .font(.subheadline.weight(.semibold).monospacedDigit())
                        }
                    }
                    if let syncStatusMessage {
                        Text(syncStatusMessage)
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                    }
                }

                if controller.flightPlanListView.items.isEmpty {
                    ContentUnavailableView(
                        "No Saved Flight Plans",
                        systemImage: "doc.plaintext",
                        description: Text("Create a flight plan from your selected aircraft and pilot profile.")
                    )
                } else {
                    ForEach(controller.flightPlanListView.items) { item in
                        Button {
                            if let rec = controller.flightPlanRecords.first(where: { $0.id == item.planId }) {
                                controller.activateFlightPlanRecord(rec)
                                dismiss()
                            }
                        } label: {
                            VStack(alignment: .leading, spacing: 6) {
                                HStack(spacing: 6) {
                                    Text(item.routeTitle)
                                        .font(.headline.monospaced())
                                    Spacer()
                                    if item.hasUnfiledLocalChanges {
                                        Text("MODIFIED")
                                            .font(.caption2.weight(.bold))
                                            .padding(.horizontal, 7)
                                            .padding(.vertical, 3)
                                            .background(Color.orange.opacity(0.20))
                                            .foregroundStyle(.orange)
                                            .clipShape(Capsule())
                                    }
                                    if item.hasStandby {
                                        let stbyColor: Color = item.standbyIsAtcAmendment
                                            ? Color(red: 0.96, green: 0.69, blue: 0.25)
                                            : Color.cyan
                                        Text(item.standbyIsAtcAmendment ? "ATC STBY" : "STANDBY")
                                            .font(.caption2.weight(.bold))
                                            .padding(.horizontal, 7)
                                            .padding(.vertical, 3)
                                            .background(stbyColor.opacity(0.20))
                                            .foregroundStyle(stbyColor)
                                            .clipShape(Capsule())
                                    }
                                    if item.statusBadge == .overdue {
                                        Text("SAR ACTIVE")
                                            .font(.caption2.weight(.bold))
                                            .padding(.horizontal, 7)
                                            .padding(.vertical, 3)
                                            .background(Color.red)
                                            .foregroundStyle(.white)
                                            .clipShape(Capsule())
                                    }
                                    Text(item.statusBadge.rawValue)
                                        .font(.caption.weight(.bold))
                                        .padding(.horizontal, 8)
                                        .padding(.vertical, 3)
                                        .background(badgeColor(item.statusBadge).opacity(0.2))
                                        .foregroundStyle(badgeColor(item.statusBadge))
                                        .clipShape(Capsule())
                                }
                                HStack(spacing: 12) {
                                    Text("\(item.aircraftId) · \(item.flightRules.rawValue)")
                                        .font(.caption.monospaced())
                                        .foregroundStyle(.secondary)
                                    if let providerPlanId = item.providerPlanId, !providerPlanId.isEmpty {
                                        Text("ID \(providerPlanId)")
                                            .font(.caption.monospaced())
                                            .foregroundStyle(.secondary)
                                    }
                                    if let beacon = item.beaconCode, !beacon.isEmpty {
                                        Text("SQK \(beacon)")
                                            .font(.caption.weight(.semibold).monospaced())
                                            .foregroundStyle(.cyan)
                                    }
                                }
                                if item.requiresArrivalLocationOnClose {
                                    Text("Arrival location needed to close")
                                        .font(.caption2.weight(.semibold))
                                        .foregroundStyle(.red)
                                }
                                ForEach(item.alerts) { alert in
                                    VStack(alignment: .leading, spacing: 2) {
                                        HStack(spacing: 6) {
                                            Image(systemName: "bell.badge.fill")
                                            Text(alert.kind.displayName)
                                                .fontWeight(.semibold)
                                            Spacer()
                                            Text(Self.formatUtcUnix(alert.receivedAtUnix))
                                                .monospacedDigit()
                                        }
                                        .font(.caption2)
                                        Text(alert.summary)
                                            .font(.caption2)
                                    }
                                    .foregroundStyle(alert.kind.isHighPriority ? .red : .orange)
                                }
                            }
                        }
                        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                            if item.canRemove {
                                Button(role: .destructive) {
                                    do {
                                        _ = try controller.removeFlightPlanRecord(id: item.planId)
                                        errorMessage = nil
                                    } catch {
                                        errorMessage = error.localizedDescription
                                    }
                                } label: {
                                    Label("Remove", systemImage: "trash")
                                }
                            }
                        }
                    }
                }

                if let errorMessage {
                    Section {
                        Text(errorMessage).font(.caption).foregroundStyle(.red)
                    }
                }
            }
            .refreshable {
                await runManualSync()
            }
            .navigationTitle("Flight Plans (\(controller.activeUserId))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { dismiss() }
                }
                ToolbarItemGroup(placement: .primaryAction) {
                    Button {
                        Task { @MainActor in
                            await runManualSync()
                        }
                    } label: {
                        if isSyncing {
                            ProgressView()
                        } else {
                            Label("Sync", systemImage: "arrow.clockwise")
                        }
                    }
                    .disabled(isSyncing)

                    Button {
                        if let draft = try? controller.createFlightPlanDraftFromActiveRoute() {
                            if let onOpenFiling {
                                onOpenFiling(draft)
                            } else {
                                controller.activateFlightPlanRecord(draft)
                                dismiss()
                            }
                        }
                    } label: {
                        Label("New Plan", systemImage: "plus")
                    }
                }
            }
            .onAppear {
                controller.refreshFlightPlanListView()
                #if canImport(UIKit)
                previousIdleTimerDisabled = UIApplication.shared.isIdleTimerDisabled
                UIApplication.shared.isIdleTimerDisabled = true
                #endif
            }
            .onDisappear {
                #if canImport(UIKit)
                UIApplication.shared.isIdleTimerDisabled = previousIdleTimerDisabled
                #endif
            }
            .task {
                controller.refreshFlightPlanListView()
                if controller.filingAuthStatus.isAuthenticated {
                    await runSync(includeTerminal: true)
                }
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(30))
                    if Task.isCancelled { break }
                    controller.refreshFlightPlanListView()
                    if controller.filingAuthStatus.isAuthenticated {
                        await runSync(includeTerminal: false)
                    }
                }
            }
        }
    }

    @MainActor
    private func runManualSync() async {
        await runSync(includeTerminal: true)
    }

    @MainActor
    private func runSync(includeTerminal: Bool) async {
        guard !isSyncing else { return }
        isSyncing = true
        defer { isSyncing = false }
        let errors = includeTerminal
            ? await controller.syncAllFiledFlightPlansFromRelay()
            : await controller.syncNonTerminalFlightPlansFromRelay()
        if errors.isEmpty {
            errorMessage = nil
            if controller.filingAuthStatus.isAuthenticated {
                syncStatusMessage = "Synced \(Self.formatUtcDateTime(Date()))"
            }
        } else {
            errorMessage = errors.joined(separator: "\n")
            syncStatusMessage = "Sync completed with warnings at \(Self.formatUtcDateTime(Date()))"
        }
    }

    private func badgeColor(_ badge: PlanListStatusBadge) -> Color {
        switch badge {
        case .draft: return .secondary
        case .proposed: return .blue
        case .active: return .green
        case .overdue: return .red
        case .closed: return .teal
        case .cancelled: return .gray
        }
    }

    private static func formatUtcDateTime(_ date: Date) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = TimeZone(secondsFromGMT: 0)
        f.dateFormat = "yyyy-MM-dd HH:mm:ss 'Z'"
        return f.string(from: date)
    }

    private static func formatUtcUnix(_ unix: Int64) -> String {
        formatUtcDateTime(Date(timeIntervalSince1970: TimeInterval(unix)))
    }
}
