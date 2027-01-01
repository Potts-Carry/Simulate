import FlightDeckKit
import SwiftUI

/// Saved aircraft and what goes into their flight plans.
struct PadVehicleEditorSheet: View {
    let controller: FlightDeckController
    var initialVehicle: UserVehicle?

    @Environment(\.dismiss) private var dismiss
    @State private var editor: PadAircraftEditor?
    @State private var guide: PadIcaoReferenceSection?

    var body: some View {
        NavigationStack {
            Group {
                if let editor {
                    PadAircraftForm(editor: editor, guide: $guide)
                } else {
                    Color.clear
                }
            }
            .padReadableGrey()
            .navigationTitle("Aircraft")
            .navigationBarTitleDisplayMode(.inline)
            .padFormBar()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { if editor?.save() == true { dismiss() } }
                        .disabled(editor?.state == nil)
                }
            }
        }
        .padSheet()
        .sheet(item: $guide) { section in
            PadIcaoCodeReferenceSheet(catalog: FplBridge.cachedVehicleCodeCatalog, section: section)
        }
        .onAppear {
            guard editor == nil else { return }
            editor = PadAircraftEditor(
                controller: controller, vehicle: initialVehicle ?? controller.selectedUserVehicle
            )
        }
    }
}
