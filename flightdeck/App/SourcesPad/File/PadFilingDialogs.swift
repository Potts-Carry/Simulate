import FlightDeckKit
import SwiftUI

/// Questions and other sheets of the filing form.
struct PadFilingDialogs: ViewModifier {
    @Bindable var model: PadFilingModel

    func body(content: Content) -> some View {
        content
            .alert(
                model.confirmation?.title ?? "", isPresented: isAsking, presenting: model.confirmation
            ) { confirmation in
                Button(confirmation.button, role: confirmation.role) { model.carryOut(confirmation.action) }
                Button("Back", role: .cancel) {}
            } message: { confirmation in
                Text(confirmation.message)
            }
            .sheet(item: $model.presented, onDismiss: model.reload) { item in
                Group {
                    switch item {
                    case .account: PadBriefingCredentialSheet(controller: model.controller)
                    case .aircraft:
                        PadVehicleEditorSheet(controller: model.controller, initialVehicle: model.aircraftToEdit)
                    case .pilot: PadPilotProfileSheet(controller: model.controller)
                    }
                }
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
            }
    }

    private var isAsking: Binding<Bool> {
        Binding { model.confirmation != nil } set: { if !$0 { model.confirmation = nil } }
    }
}
