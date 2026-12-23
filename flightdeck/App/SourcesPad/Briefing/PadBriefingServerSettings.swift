import FlightDeckKit
import SwiftUI

/// Lets a server of the pilot's own answer questions and write summaries.
struct PadBriefingServerSettings: View {
    let controller: FlightDeckController

    @Environment(\.dismiss) private var dismiss
    @State private var config = BriefingExternalLLMConfig()

    var body: some View {
        ScrollView {
            PadSection(note: note) {
                Toggle("Use my own AI server", isOn: $config.enabled).font(.padBody).padRow()
                PadDivider()
                field("Address") {
                    TextField("Address", text: $config.baseURLString, prompt: example("http://192.168.1.20:11434/v1"))
                        .keyboardType(.URL)
                }
                PadDivider()
                field("Model") {
                    TextField("Model", text: $config.model, prompt: example("qwen3:8b"))
                }
                PadDivider()
                field("Access key") {
                    SecureField("Access key", text: $config.apiKey, prompt: example("Only if the server asks for one"))
                }
                if config.enabled, !config.isConfigured {
                    PadDivider()
                    PadStatusLabel(status: .caution, text: "Without an address and a model the server is not used").padRow()
                }
            }
            .padding(.horizontal, PadStyle.Space.medium)
            .padding(.vertical, PadStyle.Space.large)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(PadTheme.background.ignoresSafeArea())
        .navigationTitle("Who answers")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button("Save") {
                    controller.saveBriefingExternalLLMConfig(config)
                    dismiss()
                }
                .disabled(config == controller.briefingExternalLLMConfig)
            }
        }
        .onAppear { config = controller.briefingExternalLLMConfig }
    }

    private var note: String {
        "Your questions and the briefing go to this server. It has to offer the OpenAI chat interface, as most local "
            + "model servers do. Without it, or when it does not answer, this device answers."
    }

    private func field(_ label: String, @ViewBuilder input: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            Text(label).font(.padNote).foregroundStyle(.secondary).accessibilityHidden(true)
            input()
                .font(.padBody)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
        }
        .padRow()
    }

    private func example(_ text: String) -> Text { Text(text).foregroundStyle(.tertiary) }
}
