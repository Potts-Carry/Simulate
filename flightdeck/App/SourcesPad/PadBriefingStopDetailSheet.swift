import FlightDeckKit
import SwiftUI

/// Detailed inspection & inline Copilot Q&A sheet for the active guided briefing tour stop (`⏎` Return).
struct PadBriefingStopDetailSheet: View {
    @Bindable var controller: FlightDeckController
    let stop: BriefingTourStop
    let initialItemId: String?
    let onFocusItemId: (String) -> Void
    let onOpenPdf: ((BriefingAttentionItem?) -> Void)?

    @Environment(\.dismiss) private var dismiss
    @State private var selectedItemId: String = ""
    @State private var draftQuestion = ""

    private var activeItem: BriefingAttentionItem? {
        guard let items = controller.activeBriefing?.attentionItems else { return nil }
        return items.first(where: { $0.id == selectedItemId })
            ?? stop.itemIds.lazy.compactMap { id in items.first(where: { $0.id == id }) }.first
    }

    private var projectedItem: BriefingProjectedItem? {
        guard let id = activeItem?.id else { return nil }
        return controller.projectedBriefingItem(for: id)
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if stop.itemIds.count > 1 {
                    subItemPicker
                    Divider()
                }

                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 14) {
                            if let item = activeItem {
                                decodedCard(item: item)
                                rawEncodedCard(item: item)
                            }
                            askCopilotSection
                        }
                        .padding(16)
                    }
                    .onChange(of: controller.briefingAssistantMessages.count) { _, _ in
                        if let lastId = controller.briefingAssistantMessages.last?.id {
                            withAnimation {
                                proxy.scrollTo(lastId, anchor: .bottom)
                            }
                        }
                    }
                }

                Divider()
                composerBar
            }
            .navigationTitle(activeItem?.title ?? stop.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Text("\(stop.phase.shortTag) · \(stop.maxSeverity.rawValue.uppercased())")
                        .font(.system(size: 11, weight: .bold, design: .monospaced))
                        .foregroundStyle(severityColor(activeItem?.severity ?? stop.maxSeverity))
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                        .keyboardShortcut(.cancelAction)
                }
            }
            .onAppear {
                selectedItemId = initialItemId
                    ?? controller.briefingSubSelectedItemId
                    ?? stop.itemIds.first
                    ?? ""
            }
        }
    }

    private var subItemPicker: some View {
        let itemsById = Dictionary(
            uniqueKeysWithValues: (controller.activeBriefing?.attentionItems ?? []).map { ($0.id, $0) }
        )
        return ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(Array(stop.itemIds.enumerated()), id: \.element) { idx, itemId in
                    let label = idx < stop.subHighlightLabels.count
                        ? stop.subHighlightLabels[idx]
                        : (itemsById[itemId]?.title ?? itemId)
                    let isSelected = selectedItemId == itemId
                    Button {
                        selectedItemId = itemId
                        controller.pulseBriefingSubItem(itemId)
                    } label: {
                        Text(label)
                            .font(.system(size: 11, weight: .bold, design: .monospaced))
                            .foregroundStyle(isSelected ? .black : .white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(
                                isSelected ? Color.cyan : Color.white.opacity(0.12),
                                in: Capsule()
                            )
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
        }
        .background(Color.white.opacity(0.04))
    }

    private func decodedCard(item: BriefingAttentionItem) -> some View {
        let decoded = resolvedDecodedText(item: item)
        let fields = projectedItem?.decodedFields ?? []
        let adequacy = controller.briefingRunwayAdequacy(for: item.code)

        return VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Text("DECODED")
                    .font(.system(size: 10, weight: .black, design: .monospaced))
                    .foregroundStyle(.cyan)
                if !item.code.isEmpty {
                    Text(item.code)
                        .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.white.opacity(0.12), in: Capsule())
                }
                if let fcat = item.flightCategory {
                    Text(fcat)
                        .font(.system(size: 10.5, weight: .black, design: .monospaced))
                        .foregroundStyle(severityColor(item.severity))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(severityColor(item.severity).opacity(0.16), in: Capsule())
                }
                Spacer()
            }

            Text(decoded)
                .font(.system(size: 13.5, weight: .medium))
                .foregroundStyle(.primary)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)

            if !fields.isEmpty {
                LazyVGrid(
                    columns: [GridItem(.flexible(), alignment: .topLeading), GridItem(.flexible(), alignment: .topLeading)],
                    alignment: .leading,
                    spacing: 8
                ) {
                    ForEach(fields, id: \.self) { field in
                        VStack(alignment: .leading, spacing: 2) {
                            Text(field.label.uppercased())
                                .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                .foregroundStyle(.secondary)
                            Text(field.value)
                                .font(.system(size: 12, weight: .semibold, design: .monospaced))
                                .foregroundStyle(.primary)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(8)
                        .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 8))
                    }
                }
            }

            if let adequacy {
                HStack(spacing: 8) {
                    Image(systemName: adequacy.meetsRequiredLength == false ? "exclamationmark.triangle.fill" : "road.lanes")
                        .font(.system(size: 12))
                        .foregroundStyle(adequacy.meetsRequiredLength == false ? .red : .cyan)
                    Text(adequacy.summary)
                        .font(.system(size: 11.5, weight: .semibold, design: .monospaced))
                        .foregroundStyle(.primary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color.cyan.opacity(0.08), in: RoundedRectangle(cornerRadius: 8))
            }
        }
        .padding(14)
        .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
    }

    private func rawEncodedCard(item: BriefingAttentionItem) -> some View {
        let raw = item.encodedText.trimmingCharacters(in: .whitespacesAndNewlines)
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("RAW ENCODED")
                    .font(.system(size: 10, weight: .black, design: .monospaced))
                    .foregroundStyle(.secondary)
                Spacer()
                Button {
                    onFocusItemId(item.id)
                    dismiss()
                } label: {
                    Label("Focus Map", systemImage: "scope")
                        .font(.system(size: 11, weight: .bold, design: .monospaced))
                }
                .buttonStyle(.bordered)
                .tint(.cyan)
                .controlSize(.mini)

                if let onOpenPdf {
                    Button {
                        onOpenPdf(item)
                    } label: {
                        Label("Official PDF", systemImage: "doc.richtext")
                            .font(.system(size: 11, weight: .bold, design: .monospaced))
                    }
                    .buttonStyle(.bordered)
                    .tint(.white.opacity(0.85))
                    .controlSize(.mini)
                }
            }

            Text(raw.isEmpty ? item.summary : raw)
                .font(.system(size: 11.5, design: .monospaced))
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(14)
        .background(Color.white.opacity(0.04), in: RoundedRectangle(cornerRadius: 12))
    }

    private var askCopilotSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("ASK MODEL ABOUT THIS ITEM")
                .font(.system(size: 10, weight: .black, design: .monospaced))
                .foregroundStyle(.cyan)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(quickQuestions(for: activeItem), id: \.self) { q in
                        Button(q) {
                            send(question: q)
                        }
                        .buttonStyle(.bordered)
                        .tint(.cyan)
                        .controlSize(.small)
                        .disabled(controller.isBriefingAssistantThinking)
                    }
                }
            }

            if controller.briefingAssistantMessages.isEmpty {
                Text("Tap a prompt above or type a question below to query Apple FM / Rust tools specifically about this item.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else {
                LazyVStack(alignment: .leading, spacing: 10) {
                    ForEach(controller.briefingAssistantMessages) { msg in
                        VStack(alignment: msg.role == .pilot ? .trailing : .leading, spacing: 4) {
                            Text(msg.role == .pilot ? "PILOT" : (msg.provenance?.displayBadge ?? "COPILOT"))
                                .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                .foregroundStyle(.secondary)
                            Text(msg.text)
                                .font(.system(size: 13))
                                .foregroundStyle(.primary)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(
                                    msg.role == .pilot ? Color.cyan.opacity(0.22) : Color.white.opacity(0.08),
                                    in: RoundedRectangle(cornerRadius: 10)
                                )
                            if !msg.citedItemIds.isEmpty {
                                ScrollView(.horizontal, showsIndicators: false) {
                                    HStack(spacing: 6) {
                                        ForEach(msg.citedItemIds, id: \.self) { citedId in
                                            Button {
                                                onFocusItemId(citedId)
                                                dismiss()
                                            } label: {
                                                Label(citedId, systemImage: "scope")
                                                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                                            }
                                            .buttonStyle(.bordered)
                                            .tint(.cyan)
                                            .controlSize(.mini)
                                        }
                                    }
                                }
                            }
                        }
                        .id(msg.id)
                        .frame(maxWidth: .infinity, alignment: msg.role == .pilot ? .trailing : .leading)
                    }
                }
            }

            if controller.isBriefingAssistantThinking {
                HStack(spacing: 8) {
                    ProgressView().controlSize(.small)
                    Text("Analyzing item & verified Rust tools…")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(14)
        .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 12))
    }

    private var composerBar: some View {
        let placeholder = activeItem.map { "Ask model about \($0.title)…" } ?? "Ask about this briefing item…"
        return HStack(spacing: 10) {
            TextField(placeholder, text: $draftQuestion)
                .textFieldStyle(.roundedBorder)
                .onSubmit { send(question: draftQuestion) }
            Button {
                send(question: draftQuestion)
            } label: {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.system(size: 26))
            }
            .disabled(
                controller.isBriefingAssistantThinking
                    || draftQuestion.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            )
        }
        .padding(14)
    }

    private func send(question: String) {
        let trimmed = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        if trimmed == draftQuestion.trimmingCharacters(in: .whitespacesAndNewlines) {
            draftQuestion = ""
        }
        let targetItem = activeItem
        Task { @MainActor in
            if let resp = await controller.askBriefingAssistant(trimmed, focusedItem: targetItem),
               let focusedId = resp.focusedItemId {
                onFocusItemId(focusedId)
            }
        }
    }

    private func resolvedDecodedText(item: BriefingAttentionItem) -> String {
        if let decoded = projectedItem?.decodedText, !decoded.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return decoded
        }
        let plain = item.plainText.trimmingCharacters(in: .whitespacesAndNewlines)
        return plain.isEmpty ? item.summary : plain
    }

    private func quickQuestions(for item: BriefingAttentionItem?) -> [String] {
        guard let item else {
            return ["Summarize operational impact", "Any alternate impacts?"]
        }
        switch item.category {
        case .closedUnsafeNotam:
            return ["Which runways remain open?", "Landing & alternate impact?", "Decode times in plain English"]
        case .metar, .taf:
            return ["Explain ceiling, visibility & wind", "Is an alternate required?", "Any icing or low-level hazards?"]
        case .tfr:
            return ["Clearance & entry requirements?", "Vertical & lateral bounds?", "Does route cross this TFR?"]
        case .weatherAdvisory, .pirep:
            return ["Conflict with planned altitude?", "Deviation or climb options?"]
        case .notam, .unclassified:
            return ["Summarize operational impact", "Conflict with planned altitude?", "Check airport runways"]
        }
    }

    private func severityColor(_ sev: BriefingSeverity) -> Color {
        switch sev {
        case .warning: .red
        case .caution: .orange
        case .advisory: .cyan
        case .info: .secondary
        }
    }
}
