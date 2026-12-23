import FlightDeckKit
import SwiftUI

/// Questions about the whole briefing.
struct PadBriefingAssistantSheet: View {
    @Bindable var controller: FlightDeckController
    let onFocusItemId: (String) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                            if controller.briefingAssistantMessages.isEmpty { introduction }
                            PadBriefingMessages(controller: controller) { id in
                                onFocusItemId(id)
                                dismiss()
                            }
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
                PadBriefingQuickQuestions(
                    questions: [
                        "Are any runways closed?", "Which flight restrictions are on my route?",
                        "Any icing or other weather hazards?", "What is the weather at the destination?",
                    ],
                    isBusy: controller.isBriefingAssistantThinking, onAsk: ask
                )
                .padding(.top, PadStyle.Space.medium)
                PadBriefingComposer(
                    prompt: "Runways, restrictions, weather", isBusy: controller.isBriefingAssistantThinking, onAsk: ask
                )
            }
            .background(PadTheme.background.ignoresSafeArea())
            .navigationTitle("Ask about the briefing")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    NavigationLink {
                        PadBriefingServerSettings(controller: controller)
                    } label: {
                        Image(systemName: "gearshape")
                    }
                    .accessibilityLabel("Choose who answers")
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    private var introduction: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            if let tour = controller.activeBriefingTour, let author = tour.provenance.author {
                Text(tour.overallBriefing).font(.padBody)
                Text(author).font(.padNote).foregroundStyle(.secondary)
            } else if let items = controller.activeBriefing?.attentionItems {
                Text("The briefing has \(count(.warning, "warning", in: items)) and \(count(.caution, "caution", in: items)).")
                    .font(.padBody)
            }
            Text("An answer names the items it comes from. Read them before you rely on it. A tap on one shows it on the map.")
                .font(.padDetail)
                .foregroundStyle(.secondary)
        }
        .padRow()
        .padCard()
    }

    private func count(_ severity: BriefingSeverity, _ word: String, in items: [BriefingAttentionItem]) -> String {
        let number = items.count { $0.severity == severity }
        return number == 0 ? "no \(word)s" : PadBriefingCounts.count(number, word)
    }

    private func ask(_ question: String) {
        Task { @MainActor in
            if let answer = await controller.askBriefingAssistant(question), let id = answer.focusedItemId {
                onFocusItemId(id)
            }
        }
    }
}
