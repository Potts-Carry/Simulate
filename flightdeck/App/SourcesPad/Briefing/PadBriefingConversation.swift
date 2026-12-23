import FlightDeckKit
import SwiftUI

/// Questions about the briefing and their answers. Every item an answer names can be opened on the map.
struct PadBriefingMessages: View {
    let controller: FlightDeckController
    let onOpenItem: (String) -> Void

    var body: some View {
        ForEach(controller.briefingAssistantMessages) { message in
            Group {
                switch message.role {
                case .pilot: question(message.text)
                case .assistant: answer(message)
                }
            }
            .id(message.id)
        }
        if controller.isBriefingAssistantThinking {
            HStack(spacing: PadStyle.Space.medium) {
                ProgressView().controlSize(.small)
                Text("Looking through the briefing")
            }
            .font(.padDetail)
            .foregroundStyle(.secondary)
            .padding(.horizontal, PadStyle.Space.large)
            .accessibilityElement(children: .combine)
        }
    }

    private func question(_ text: String) -> some View {
        Text(text)
            .font(.padBody)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
            .background(Color.padWell, in: RoundedRectangle(cornerRadius: PadStyle.cardRadius, style: .continuous))
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.leading, PadStyle.Space.section)
            .accessibilityLabel("You asked: \(text)")
    }

    private func answer(_ message: BriefingAssistantMessage) -> some View {
        let items = message.citedItemIds.compactMap(controller.briefingEntry)
        // Without a model the answer is a list of items, one per line, and the rows below say the same in words.
        let isList = message.provenance?.author == nil && !items.isEmpty && items.count == message.citedItemIds.count
        let introduction = message.text.split(separator: "\n").first.flatMap { $0.hasPrefix("- ") ? nil : String($0) }
        return VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                Text(isList ? introduction ?? matches(items.count) : message.text)
                    .font(.padBody)
                    .textSelection(.enabled)
                if let author = message.provenance?.author {
                    Text("\(author) \(items.isEmpty ? "It names no item of the briefing." : "Check the items it names.")")
                        .font(.padNote)
                        .foregroundStyle(.secondary)
                }
            }
            .padRow()
            ForEach(items) { entry in
                PadDivider()
                row(entry, isComplete: isList)
            }
        }
        .padCard()
    }

    private func matches(_ count: Int) -> String {
        count == 1 ? "This item matches your question" : "These items match your question"
    }

    private func row(_ entry: PadBriefingEntry, isComplete: Bool) -> some View {
        Button { onOpenItem(entry.id) } label: {
            HStack(spacing: PadStyle.Space.medium) {
                VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                    PadBriefingHeadline(status: entry.status, title: entry.headline, detail: entry.statusLine, font: .padBody)
                    if isComplete {
                        PadBriefingItemFacts(entry: entry)
                        PadBriefingFact(symbol: "text.alignleft", text: entry.shortText)
                            .foregroundStyle(.secondary)
                            .lineLimit(3)
                    }
                }
                Spacer(minLength: 0)
                Image(systemName: "scope").foregroundStyle(PadTheme.accent).accessibilityHidden(true)
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityHint("Shows it on the map")
    }
}

/// Questions that can be asked with one tap.
struct PadBriefingQuickQuestions: View {
    let questions: [String]
    let isBusy: Bool
    let onAsk: (String) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: PadStyle.Space.small) {
                ForEach(questions, id: \.self) { question in
                    Button { onAsk(question) } label: {
                        Text(question).font(.padDetail).lineLimit(1).frame(minHeight: PadStyle.target - 12)
                    }
                }
            }
            .buttonStyle(.bordered)
            .buttonBorderShape(.capsule)
            .fixedSize()
        }
        .contentMargins(.horizontal, PadStyle.Space.large, for: .scrollContent)
        .disabled(isBusy)
    }
}

/// Field for a question in the pilot's own words.
struct PadBriefingComposer: View {
    let prompt: String
    let isBusy: Bool
    let onAsk: (String) -> Void

    @State private var draft = ""

    private var question: String { draft.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        HStack(alignment: .bottom, spacing: PadStyle.Space.small) {
            TextField(prompt, text: $draft, axis: .vertical)
                .font(.padBody)
                .lineLimit(1...4)
                .submitLabel(.send)
                .onChange(of: draft) { _, text in
                    // A field that grows with its text takes Return as a line break instead of sending.
                    guard text.contains(where: \.isNewline) else { return }
                    draft = text.split(whereSeparator: \.isNewline).joined(separator: " ")
                    send()
                }
                .padding(.horizontal, PadStyle.Space.medium)
                .padding(.vertical, PadStyle.Space.small)
                .frame(minHeight: PadStyle.target)
                .padField()
            Button(action: send) {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.title)
                    .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            }
            .disabled(isBusy || question.isEmpty)
            .accessibilityLabel("Ask")
        }
        .padding(PadStyle.Space.medium)
    }

    private func send() {
        guard !isBusy, !question.isEmpty else { return }
        onAsk(question)
        draft = ""
    }
}
