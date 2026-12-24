import FlightDeckKit
import SwiftUI

/// The groups of the filing form in the order a pilot thinks of them.
struct PadFilingSections: View {
    let model: PadFilingModel
    let clearance: PadClearanceModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    var body: some View {
        #if FLIGHTDECK_STAGING
        PadStagingEnvironmentBanner(subtitle: "Filings go to a test service, not to ATC")
        #endif
        PadFilingStatusSection(model: model, state: state, focus: focus)
        if let filing = state.dcFrz { PadFilingFrzSection(model: model, filing: filing) }
        if model.filedMeta != nil {
            if state.hasUnfiledLocalChanges { PadFilingChangesSection(model: model, state: state) }
            PadClearanceSection(model: clearance, form: model)
        }
        PadFilingFlightSection(model: model, state: state, focus: focus)
        PadFilingDepartureSection(model: model, state: state, focus: focus)
        PadFilingRouteSection(model: model, focus: focus)
        PadFilingDestinationSection(model: model, state: state, focus: focus)
        PadFilingFuelSection(model: model, focus: focus)
        PadFilingOtherSection(model: model, state: state, focus: focus)
        PadFilingRescueSection(model: model, state: state, focus: focus)
        PadFilingPilotSection(model: model, state: state, focus: focus)
        PadFilingStandbySection(model: model, state: state, focus: focus)
        if model.filedMeta == nil {
            PadClearanceSection(model: clearance, form: model)
        }
        #if FLIGHTDECK_STAGING
        PadTransmissionPreviewSection(model: model, state: state)
        #endif
    }
}
