import FlightDeckKit
import SwiftUI

/// Interactive aviation briefing Q&A sheet backed by Rust `BriefingToolExecutor` and pluggable LLM backends.
struct PadBriefingAssistantSheet: View {
    @Bindable var controller: FlightDeckController
    let onFocusItemId: (String) -> Void
    @Environment(\.dismiss) private var dismiss

    @State private var draftQuestion = ""
    @State private var showBackendConfig = false
    @State private var extConfig: BriefingExternalLLMConfig = BriefingExternalLLMConfig()

    private let quickQuestions = [
        "Any runway closures?",
        "Active TFRs along route?",
        "Weather hazards & icing?",
        "Destination METAR and TAF?",
    ]

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if showBackendConfig {
                    backendConfigSection
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                        .background(Color.white.opacity(0.05))
                    Divider()
                }

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(quickQuestions, id: \.self) { q in
                            Button(q) {
                                send(question: q)
                            }
                            .buttonStyle(.bordered)
                            .tint(.cyan)
                            .controlSize(.small)
                            .disabled(controller.isBriefingAssistantThinking)
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                }

                Divider()

                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 12) {
                            if controller.briefingAssistantMessages.isEmpty {
                                emptyStateCard
                            } else {
                                ForEach(controller.briefingAssistantMessages) { msg in
                                    messageBubble(msg)
                                        .id(msg.id)
                                }
                            }
                            if controller.isBriefingAssistantThinking {
                                HStack(spacing: 8) {
                                    ProgressView()
                                        .controlSize(.small)
                                    Text("Querying briefing hazards…")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                .padding(.top, 4)
                            }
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

                HStack(spacing: 10) {
                    TextField("Ask about NOTAMs, runways, TFRs, or weather…", text: $draftQuestion)
                        .textFieldStyle(.roundedBorder)
                        .onSubmit {
                            send(question: draftQuestion)
                        }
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
            .navigationTitle("Briefing Copilot")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button {
                        withAnimation(.easeOut(duration: 0.16)) {
                            showBackendConfig.toggle()
                        }
                    } label: {
                        Image(systemName: showBackendConfig ? "slider.horizontal.3" : "cpu")
                    }
                    .accessibilityLabel("Configure external or local LLM endpoint")
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                }
            }
            .onAppear {
                extConfig = controller.briefingExternalLLMConfig
            }
        }
    }

    private var emptyStateCard: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let tour = controller.activeBriefingTour {
                Text(tour.overallBriefing)
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(.primary)
            }
            Text("Ask about specific airports, runways, TFRs, icing/turbulence advisories, or altitude conflicts. Answers query verified Rust tools and can fly the map directly to cited hazards.")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
        .padding(12)
        .background(Color.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
    }

    private func messageBubble(_ msg: BriefingAssistantMessage) -> some View {
        VStack(alignment: msg.role == .pilot ? .trailing : .leading, spacing: 6) {
            HStack {
                if msg.role == .pilot { Spacer() }
                Text(msg.role == .pilot ? "PILOT" : (msg.provenance?.displayBadge ?? "COPILOT"))
                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
                if msg.role == .assistant { Spacer() }
            }

            Text(msg.text)
                .font(.system(size: 13.5))
                .foregroundStyle(.primary)
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(
                    msg.role == .pilot
                        ? Color.cyan.opacity(0.22)
                        : Color.white.opacity(0.08),
                    in: RoundedRectangle(cornerRadius: 12)
                )

            if !msg.citedItemIds.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(msg.citedItemIds, id: \.self) { itemId in
                            Button {
                                onFocusItemId(itemId)
                                dismiss()
                            } label: {
                                Label(itemId, systemImage: "scope")
                                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                            }
                            .buttonStyle(.bordered)
                            .tint(.cyan)
                            .controlSize(.mini)
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: msg.role == .pilot ? .trailing : .leading)
    }

    private var backendConfigSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Toggle("Enable OpenAI-Compatible / Local LLM Server", isOn: $extConfig.enabled)
                .font(.caption.weight(.semibold))
            TextField("Base URL (e.g. http://127.0.0.1:11434/v1)", text: $extConfig.baseURLString)
                .textFieldStyle(.roundedBorder)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .font(.caption)
            HStack(spacing: 8) {
                TextField("Model (e.g. qwen3:8b)", text: $extConfig.model)
                    .textFieldStyle(.roundedBorder)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .font(.caption)
                SecureField("API Key (optional)", text: $extConfig.apiKey)
                    .textFieldStyle(.roundedBorder)
                    .font(.caption)
                Button("Save") {
                    controller.saveBriefingExternalLLMConfig(extConfig)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
            }
        }
    }

    private func send(question: String) {
        let trimmed = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        if trimmed == draftQuestion.trimmingCharacters(in: .whitespacesAndNewlines) {
            draftQuestion = ""
        }
        Task { @MainActor in
            if let resp = await controller.askBriefingAssistant(trimmed),
               let focusedId = resp.focusedItemId {
                onFocusItemId(focusedId)
            }
        }
    }
}
