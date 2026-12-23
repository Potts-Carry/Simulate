import FlightDeckKit
import SwiftUI

/// Everything the briefing says about the item on the map, and questions about it.
struct PadBriefingStopDetailSheet: View {
    @Bindable var controller: FlightDeckController
    let stop: BriefingTourStop
    let initialItemId: String?
    let onFocusItemId: (String) -> Void
    /// `nil` until the PDF is here.
    let onOpenPdf: ((BriefingAttentionItem?) -> Void)?

    @Environment(\.dismiss) private var dismiss
    @State private var selectedItemId: String?

    var body: some View {
        let entries = controller.briefingEntries(of: stop)
        let entry = selectedItemId.flatMap(controller.briefingEntry) ?? entries.first
        NavigationStack {
            VStack(spacing: 0) {
                if entries.count > 1 {
                    PadBriefingItemPicker(entries: entries, selectedId: entry?.id) { id in
                        selectedItemId = id
                        controller.pulseBriefingSubItem(id)
                    }
                    .padding(.vertical, PadStyle.Space.small)
                    PadDivider(inset: 0)
                }
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                            if let entry {
                                item(entry)
                                if let runways = entry.runways { PadBriefingRunwaysSection(runways: runways) }
                                PadBriefingReportSection(entry: entry)
                                text(of: entry)
                            } else {
                                PadPlaceholder(kind: .empty, title: "This item is no longer in the briefing").padCard()
                            }
                            questions(about: entry)
                        }
                        .padding(.horizontal, PadStyle.Space.medium)
                        .padding(.vertical, PadStyle.Space.large)
                    }
                    .scrollDismissesKeyboard(.interactively)
                    .onChange(of: controller.briefingAssistantMessages.count) { _, _ in
                        guard let last = controller.briefingAssistantMessages.last else { return }
                        withAnimation(.snappy) { proxy.scrollTo(last.id, anchor: .bottom) }
                    }
                }
                PadDivider(inset: 0)
                PadBriefingComposer(prompt: "Ask about this item", isBusy: controller.isBriefingAssistantThinking) {
                    ask($0, about: entry)
                }
            }
            .background(PadTheme.background.ignoresSafeArea())
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                        .keyboardShortcut(.cancelAction)
                }
            }
        }
        .preferredColorScheme(.dark)
        .onAppear {
            // The selection on the map can belong to an item that is not part of this stop.
            selectedItemId = [initialItemId, controller.briefingSubSelectedItemId].compactMap { $0 }
                .first(where: stop.itemIds.contains) ?? stop.itemIds.first
        }
        // An answer can lead to another item, and the map goes there too.
        .onChange(of: stop.id) { _, _ in
            let selected = controller.briefingSelectedItemId
            selectedItemId = stop.itemIds.first { $0 == selected } ?? stop.itemIds.first
        }
    }

    private var title: String {
        guard let stops = controller.activeBriefingTour?.stops, let index = stops.firstIndex(where: { $0.id == stop.id }) else {
            return "Briefing item"
        }
        return "Briefing item \(index + 1) of \(stops.count)"
    }

    private func item(_ entry: PadBriefingEntry) -> some View {
        PadSection {
            VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                PadBriefingHeadline(status: entry.status, title: entry.headline, detail: entry.statusLine)
                    .accessibilityAddTraits(.isHeader)
                PadBriefingItemFacts(entry: entry, isComplete: true)
            }
            .padRow()
            if entry.isOnMap {
                PadDivider()
                PadActionRow(title: "Show on the map") {
                    onFocusItemId(entry.id)
                    dismiss()
                }
            }
            if let onOpenPdf {
                PadDivider(inset: entry.isOnMap ? PadPlanFindingRow.textInset : PadStyle.Space.large)
                PadActionRow(title: "Show in the PDF") { onOpenPdf(entry.item) }
            }
        }
    }

    private func text(of entry: PadBriefingEntry) -> some View {
        // Text that was decoded here only strings together the values listed above it.
        let showsText = entry.hasPlainWording || entry.reportValues.isEmpty
        return PadSection("Text") {
            if showsText {
                Text(entry.text).font(.padBody).textSelection(.enabled).padRow()
            }
            if let issued = entry.issuedText {
                if showsText { PadDivider() }
                VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                    Text("As issued").font(.padNote).foregroundStyle(.secondary)
                    Text(issued).font(.padCode).textSelection(.enabled)
                }
                .padRow()
            }
        }
    }

    // MARK: - Questions

    private func questions(about entry: PadBriefingEntry?) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Questions")
                    .font(.padSection)
                    .accessibilityAddTraits(.isHeader)
                if controller.briefingAssistantMessages.isEmpty {
                    Text("An answer names the items it comes from. Read them before you rely on it.")
                        .font(.padNote)
                        .foregroundStyle(.secondary)
                }
            }
            .padding(.horizontal, PadStyle.Space.large)
            PadBriefingQuickQuestions(
                questions: Self.quickQuestions(for: entry?.item.category), isBusy: controller.isBriefingAssistantThinking
            ) { ask($0, about: entry) }
                // The row scrolls to the edges of the sheet.
                .padding(.horizontal, -PadStyle.Space.medium)
            PadBriefingMessages(controller: controller) { id in
                onFocusItemId(id)
                dismiss()
            }
        }
    }

    private func ask(_ question: String, about entry: PadBriefingEntry?) {
        Task { @MainActor in
            if let answer = await controller.askBriefingAssistant(question, focusedItem: entry?.item),
               let id = answer.focusedItemId {
                onFocusItemId(id)
            }
        }
    }

    private static func quickQuestions(for category: BriefingHazardCategory?) -> [String] {
        switch category {
        case .closedUnsafeNotam:
            ["Which runways are still open?", "What does it mean for landing and the alternate?", "When does it apply?"]
        case .metar, .taf:
            ["What are ceiling, visibility and wind?", "Do I need an alternate?", "Any icing or low-level hazards?"]
        case .tfr:
            ["What do I need to enter it?", "How far and how high does it reach?", "Does my route cross it?"]
        case .weatherAdvisory, .pirep:
            ["Does it reach my cruise altitude?", "Can I go around or above it?"]
        case .notam, .unclassified:
            ["What does it mean for my flight?", "Does it reach my cruise altitude?", "Are the runways affected?"]
        case nil:
            ["What does it mean for my flight?", "Does it affect the alternate?"]
        }
    }
}
