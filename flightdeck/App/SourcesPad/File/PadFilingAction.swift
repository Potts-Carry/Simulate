import FlightDeckKit

/// What a pilot can do with a flight plan. The raw value is the name Rust uses.
enum PadFilingAction: String, CaseIterable, Identifiable {
    case file, activate, close, brief, amend, cancel

    var id: String { rawValue }

    var title: String {
        switch self {
        case .file: "File flight plan"
        case .activate: "Activate"
        case .close: "Close flight plan"
        case .brief: "Get briefing"
        case .amend: "Send amendment"
        case .cancel: "Cancel flight plan"
        }
    }

    /// Actions that send the plan, and therefore need every field to be usable.
    var sendsPlan: Bool {
        switch self {
        case .file, .activate, .amend: true
        case .close, .brief, .cancel: false
        }
    }

    /// The step that comes next in this state of the plan.
    static func main(for record: FlightPlanRecord) -> PadFilingAction? {
        guard case let .filed(meta) = record.filing else { return .file }
        return switch meta.status {
        case .proposed: record.plan.flightRules == .vfr ? .activate : nil
        case .active, .overdue: record.plan.flightRules == .vfr ? .close : nil
        case .closed, .cancelled: nil
        }
    }

    /// Other steps that make sense in this state. Amending is offered beside the unsent changes.
    static func others(for record: FlightPlanRecord) -> [PadFilingAction] {
        guard case let .filed(meta) = record.filing else { return [.brief] }
        return switch meta.status {
        case .proposed: [.brief, .cancel]
        case .active: [.brief]
        case .overdue, .closed, .cancelled: []
        }
    }
}
