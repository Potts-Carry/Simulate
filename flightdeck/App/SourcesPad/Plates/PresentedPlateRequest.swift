import FlightDeckKit

/// Plate to show full screen, with the procedure it belongs to.
struct PresentedPlateRequest: Identifiable, Equatable {
    let descriptor: ProcedurePlateDescriptor
    let procedure: CifpProcedureSummary?
    let runwayTransitionIdent: String?
    let enrouteOrFeederTransitionIdent: String?
    var startWithChromeHidden: Bool = false

    var id: String { descriptor.id }
}
