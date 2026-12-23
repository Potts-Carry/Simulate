import FlightDeckKit

/// Something wrong with one row, in the words shown under it.
struct PadProblem: Equatable {
    let status: PadStatus
    let text: String

    init(status: PadStatus, text: String) {
        self.status = status
        self.text = text
    }

    init(_ issue: ValidationIssue) {
        text = issue.message
        status = switch issue.severity {
        case .error: .stop
        case .warning: .caution
        case .info: .note
        }
    }
}
