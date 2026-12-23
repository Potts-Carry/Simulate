import FlightDeckKit
import SwiftUI

/// Chooses the aircraft to edit, and says what still keeps it from being saved.
struct PadAircraftChoiceSection: View {
    let editor: PadAircraftEditor

    private var saved: [UserVehicle] { editor.controller.userVehicles }

    var body: some View {
        PadSection("Saved aircraft") {
            if saved.isEmpty {
                PadPlaceholder(kind: .empty, title: "No saved aircraft yet", message: "Enter the first one below.")
            } else {
                PadMenuRow(label: "Aircraft", detail: defaultNote, selection: selection) {
                    if !editor.isSaved { Text("New aircraft").tag(editor.vehicle?.id ?? "") }
                    ForEach(saved) { Text(name(of: $0)).tag($0.id) }
                }
                if editor.isSaved, editor.vehicle?.isDefault == false {
                    PadDivider()
                    PadActionRow(title: "Use for new flight plans", action: editor.makeDefault)
                }
            }
            if let count = PadProblemCount.text(for: editor.allProblems) {
                PadDivider()
                Button(action: editor.goToFirstProblem) {
                    HStack {
                        PadStatusLabel(status: count.status, text: count.text)
                        Spacer()
                        PadDisclosure()
                    }
                    .padRow()
                }
                .buttonStyle(.plain)
                .accessibilityHint("Goes to the first one")
            }
            PadProblemList(problems: editor.homelessProblems)
            if let failure = editor.failure {
                PadDivider()
                PadStatusLabel(status: .stop, text: failure).padRow()
            }
        } accessory: {
            Button("New aircraft", action: editor.startNew)
                .font(.padBody)
                .frame(minHeight: PadStyle.target)
        }
    }

    private var defaultNote: String? {
        editor.vehicle?.isDefault == true && editor.isSaved ? "Used for new flight plans" : nil
    }

    private var selection: Binding<String> {
        Binding { editor.vehicle?.id ?? "" } set: { id in
            guard id != editor.vehicle?.id, let vehicle = saved.first(where: { $0.id == id }) else { return }
            editor.load(vehicle)
        }
    }

    private func name(of vehicle: UserVehicle) -> String {
        let tail = vehicle.identity.registration
        let type = vehicle.identity.aircraftType.displayCode
        return [tail.isEmpty ? "No tail number" : tail, type].filter { !$0.isEmpty }.joined(separator: ", ")
    }
}
