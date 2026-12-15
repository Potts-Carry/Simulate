import SwiftUI
import FlightDeckKit

/// Thin SwiftUI Flight Plan List strictly driven by Rust `FlightPlanListView` (F-01..F-04, E-01, I-01).
struct PadFlightPlanListSheet: View {
    @Bindable var controller: FlightDeckController
    var onOpenFiling: (FlightPlanRecord) -> Void
    @Environment(\.dismiss) private var dismiss

    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            List {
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
                                onOpenFiling(rec)
                            }
                        } label: {
                            VStack(alignment: .leading, spacing: 6) {
                                HStack {
                                    Text(item.routeTitle)
                                        .font(.headline.monospaced())
                                    Spacer()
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
                                    if let beacon = item.beaconCode, !beacon.isEmpty {
                                        Text("SQK \(beacon)")
                                            .font(.caption.weight(.semibold).monospaced())
                                            .foregroundStyle(.cyan)
                                    }
                                    if item.requiresArrivalLocationOnClose {
                                        Text("Arrival location needed to close")
                                            .font(.caption2)
                                            .foregroundStyle(.red)
                                    }
                                }
                                ForEach(item.alerts) { alert in
                                    Label(alert.summary, systemImage: "bell.badge.fill")
                                        .font(.caption2)
                                        .foregroundStyle(.orange)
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
            .navigationTitle("Flight Plans (\(controller.activeUserId))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { dismiss() }
                }
                ToolbarItem(placement: .primaryAction) {
                    Button {
                        if let draft = try? controller.createFlightPlanDraftFromActiveRoute() {
                            onOpenFiling(draft)
                        }
                    } label: {
                        Label("New Plan", systemImage: "plus")
                    }
                }
            }
            .onAppear {
                controller.refreshFlightPlanListView()
            }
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
}
