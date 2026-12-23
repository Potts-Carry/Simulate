import FlightDeckKit
import SwiftUI

/// Sections of the aircraft editor, in the order a new aircraft is entered.
struct PadAircraftForm: View {
    let editor: PadAircraftEditor
    @Binding var guide: PadIcaoReferenceSection?

    var body: some View {
        ScrollViewReader { scroller in
            PadPage {
                PadAircraftChoiceSection(editor: editor)
                if let vehicle = editor.vehicle, let state = editor.state {
                    PadAircraftIdentitySection(editor: editor, state: state, guide: $guide)
                    PadAircraftRadioSection(editor: editor, state: state, guide: $guide)
                    PadAircraftSurveillanceSection(
                        editor: editor, equipment: vehicle.avionics.surveillance, sentAs: state.encoded10bPreview,
                        guide: $guide
                    )
                    PadAircraftRescueSection(editor: editor, vehicle: vehicle)
                    PadAircraftOtherSection(editor: editor, state: state)
                }
            }
            .onChange(of: editor.arrival) { _, arrival in
                guard let arrival else { return }
                withAnimation(.snappy) { scroller.scrollTo(arrival.field, anchor: .center) }
            }
        }
    }
}
