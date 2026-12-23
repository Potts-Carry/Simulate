#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// Chooses an invented clearance service in staging builds, where no real one exists.
///
/// The choice is not kept: after a relaunch the section shows what production shows.
struct PadClearanceSimulationRow: View {
    /// The raw value is the name the desk is stored under.
    private enum Service: String, CaseIterable {
        case live
        case answers = "simulated-answers"
        case fails = "simulated-fails"
        case refuses = "simulated-refuses"

        var words: String {
            switch self {
            case .live: "None, as in production"
            case .answers: "Simulated, answers"
            case .fails: "Simulated, fails"
            case .refuses: "Simulated, refuses"
            }
        }

        var outcome: PadSimulatedClearanceProvider.Outcome? {
            switch self {
            case .live: nil
            case .answers: .clearance
            case .fails: .failure(retryable: true)
            case .refuses: .failure(retryable: false)
            }
        }
    }

    let model: PadClearanceModel

    var body: some View {
        PadMenuRow(
            label: "Clearance service", detail: "Staging only. A simulated service contacts nobody.",
            selection: service
        ) {
            ForEach(Service.allCases, id: \.self) { Text($0.words).tag($0) }
        }
    }

    /// Read from the model, which outlives this row when the section closes or moves.
    private var service: Binding<Service> {
        Binding { Service(rawValue: model.source) ?? .live } set: { service in
            guard let outcome = service.outcome else { return model.useLiveService() }
            model.use(source: service.rawValue) { lastRevision in
                PadSimulatedClearanceProvider(outcome: outcome, lastRevision: lastRevision)
            }
        }
    }
}
#endif
