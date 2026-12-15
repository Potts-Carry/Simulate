import SwiftUI
import FlightDeckKit

/// Thin SwiftUI view strictly driven by Rust `PilotProfileEditorState` & `PilotProfileEditorAction` (H-01).
struct PadPilotProfileSheet: View {
    @Bindable var controller: FlightDeckController
    @Environment(\.dismiss) private var dismiss

    @State private var vm: PilotProfileEditorState?
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            Form {
                if let vm {
                    Section("Pilot in Command (pilotData / Item 19)") {
                        TextField("Full Name", text: binding(
                            get: { vm.profile.contact.fullName },
                            action: { .setFullName($0) }
                        ))
                        TextField("Phone Number", text: binding(
                            get: { vm.profile.contact.phone },
                            action: { .setPhone($0) }
                        ))
                        TextField("Home Base (e.g. N51)", text: binding(
                            get: { vm.profile.contact.homeBase },
                            action: { .setHomeBase($0) }
                        ))
                        .textInputAutocapitalization(.characters)
                        TextField("Home Base Phone (Optional)", text: binding(
                            get: { vm.profile.contact.homeBasePhone ?? "" },
                            action: { .setHomeBasePhone($0) }
                        ))
                    }

                    Section("Preferred Departure Time Zone") {
                        Picker("Time Zone", selection: Binding(
                            get: { vm.profile.preferredTzLabel },
                            set: { label in
                                let offset: Int32 = switch label {
                                case "EST": -300
                                case "EDT": -240
                                case "CST": -360
                                case "PST": -480
                                default: 0
                                }
                                dispatch(.setTimezone(offsetMinutes: offset, label: label))
                            }
                        )) {
                            Text("UTC (Zulu)").tag("UTC")
                            Text("EST (UTC-5)").tag("EST")
                            Text("EDT (UTC-4)").tag("EDT")
                            Text("CST (UTC-6)").tag("CST")
                            Text("PST (UTC-8)").tag("PST")
                        }
                    }

                    Section("Formatted Output Previews") {
                        LabeledContent("pilotData") {
                            Text(vm.pilotDataPreview.isEmpty ? "—" : vm.pilotDataPreview)
                                .font(.caption.monospaced())
                                .foregroundStyle(.secondary)
                        }
                        LabeledContent("Item 19 PIC") {
                            Text(vm.picPreview ?? "—")
                                .font(.caption.monospaced())
                                .foregroundStyle(.secondary)
                        }
                    }

                    if !vm.issues.isEmpty {
                        Section("Validation") {
                            ForEach(vm.issues) { issue in
                                Label(issue.message, systemImage: "exclamationmark.triangle.fill")
                                    .font(.caption)
                                    .foregroundStyle(.orange)
                            }
                        }
                    }

                    if let errorMessage {
                        Section {
                            Text(errorMessage)
                                .font(.caption)
                                .foregroundStyle(.red)
                        }
                    }
                }
            }
            .navigationTitle("Pilot Profile (\(controller.activeUserId))")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        guard let profile = vm?.profile else { return }
                        do {
                            try controller.savePilotProfile(profile)
                            dismiss()
                        } catch {
                            errorMessage = error.localizedDescription
                        }
                    }
                    .disabled(vm?.canSave != true)
                }
            }
            .onAppear {
                vm = try? FplBridge.pilotEditorInit(controller.pilotProfile)
            }
        }
    }

    private func binding(get: @escaping () -> String, action: @escaping (String) -> PilotProfileEditorAction) -> Binding<String> {
        Binding(
            get: get,
            set: { dispatch(action($0)) }
        )
    }

    private func dispatch(_ action: PilotProfileEditorAction) {
        guard let current = vm else { return }
        do {
            vm = try FplBridge.pilotEditorReduce(current, action: action)
            errorMessage = nil
        } catch {
            errorMessage = error.localizedDescription
        }
    }
}
