import FlightDeckKit
import SwiftUI
import UIKit

/// Saved flight plans with their state at Flight Service.
struct PadFlightPlanListSheet: View {
    let controller: FlightDeckController
    var onOpenFiling: ((FlightPlanRecord) -> Void)?

    @Environment(\.dismiss) private var dismiss
    @State private var failure: String?
    @State private var syncFailures: [String] = []
    @State private var lastSync: Date?
    @State private var isSyncing = false
    @State private var isRemovingDrafts = false
    @State private var wasIdleTimerDisabled = false

    private var items: [FlightPlanListItemView] { controller.flightPlanListView.items }
    private var isSignedIn: Bool { controller.filingAuthStatus.isAuthenticated }

    var body: some View {
        NavigationStack {
            List {
                Section { status }
                Section {
                    if items.isEmpty {
                        PadPlaceholder(
                            kind: .empty, title: "No saved plans",
                            message: "A new plan starts with your route, aircraft and pilot."
                        )
                        .padListRow(padded: false)
                    }
                    ForEach(items) { item in
                        Button { open(item) } label: {
                            PadFlightPlanListRow(item: item, isOpen: item.planId == controller.activeFlightPlanRecord?.id)
                        }
                            .buttonStyle(.plain)
                            .padListRow()
                            .swipeActions(edge: .trailing, allowsFullSwipe: false) { removeButton(for: item) }
                            .contextMenu { removeButton(for: item) }
                    }
                }
                if controller.otherDrafts.count > 1 {
                    Section {
                        PadActionRow(title: "Remove drafts") { isRemovingDrafts = true }
                            .confirmationDialog(
                                "Remove \(controller.otherDrafts.count) drafts?", isPresented: $isRemovingDrafts, titleVisibility: .visible
                            ) {
                                Button("Remove drafts", role: .destructive, action: removeDrafts)
                            } message: {
                                Text("The open plan and plans that were filed stay. With an account, the drafts go from your other devices too.")
                            }
                            .padListRow(padded: false)
                    }
                }
            }
            .padList()
            .refreshable { await sync(includingFinished: true) }
            .navigationTitle("Saved plans")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
        }
        .padSheet()
        .onAppear {
            wasIdleTimerDisabled = UIApplication.shared.isIdleTimerDisabled
            UIApplication.shared.isIdleTimerDisabled = true
        }
        .onDisappear { UIApplication.shared.isIdleTimerDisabled = wasIdleTimerDisabled }
        .task { await keepCurrent() }
    }

    @ViewBuilder
    private var status: some View {
        TimelineView(.everyMinute) { timeline in
            PadValueRow(label: "Time now", value: PadFormat.zuluDay(timeline.date), detail: age(at: timeline.date))
        }
        .padListRow(padded: false)
        ForEach(syncFailures + [failure].compactMap { $0 }, id: \.self) { text in
            PadStatusLabel(status: .caution, text: text).padListRow()
        }
    }

    private func age(at now: Date) -> String {
        guard isSignedIn else { return "Sign in to follow filed plans" }
        guard let lastSync else { return isSyncing ? "Asking Flight Service" : "Not compared with Flight Service yet" }
        return "Compared with Flight Service \(PadFormat.age(since: lastSync, now: now))"
    }

    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Button("Done") { dismiss() }
        }
        ToolbarItemGroup(placement: .primaryAction) {
            Button {
                Task { await sync(includingFinished: true) }
            } label: {
                if isSyncing {
                    ProgressView()
                } else {
                    Label("Update", systemImage: "arrow.clockwise")
                }
            }
            .disabled(isSyncing)
            Button("New plan", systemImage: "plus", action: startNew)
        }
    }

    @ViewBuilder
    private func removeButton(for item: FlightPlanListItemView) -> some View {
        if item.canRemove {
            Button("Remove", systemImage: "trash", role: .destructive) { remove(item) }
        }
    }
}

// MARK: - Actions

extension PadFlightPlanListSheet {
    private func open(_ item: FlightPlanListItemView) {
        guard let record = controller.flightPlanRecords.first(where: { $0.id == item.planId }) else { return }
        controller.activateFlightPlanRecord(record)
        dismiss()
    }

    private func remove(_ item: FlightPlanListItemView) {
        do {
            _ = try controller.removeFlightPlanRecord(id: item.planId)
            failure = nil
        } catch {
            failure = "The plan was not removed: \(error.localizedDescription)"
        }
    }

    private func removeDrafts() {
        do {
            try controller.removeOtherDrafts()
            failure = nil
        } catch {
            failure = "Not every draft was removed: \(error.localizedDescription)"
        }
    }

    private func startNew() {
        do {
            let draft = try controller.createFlightPlanDraftFromActiveRoute()
            failure = nil
            if let onOpenFiling {
                onOpenFiling(draft)
            } else {
                controller.activateFlightPlanRecord(draft)
                dismiss()
            }
        } catch {
            failure = "No plan was made: \(error.localizedDescription)"
        }
    }

    /// Plans that are over change no more, so only the first round asks for them.
    private func keepCurrent() async {
        controller.refreshFlightPlanListView()
        if isSignedIn { await sync(includingFinished: true) }
        while (try? await Task.sleep(for: .seconds(30))) != nil {
            controller.refreshFlightPlanListView()
            if isSignedIn { await sync(includingFinished: false) }
        }
    }

    private func sync(includingFinished: Bool) async {
        guard !isSyncing else { return }
        isSyncing = true
        defer { isSyncing = false }
        syncFailures = includingFinished
            ? await controller.syncAllFiledFlightPlansFromRelay()
            : await controller.syncNonTerminalFlightPlansFromRelay()
        if syncFailures.isEmpty, isSignedIn { lastSync = Date() }
    }
}
