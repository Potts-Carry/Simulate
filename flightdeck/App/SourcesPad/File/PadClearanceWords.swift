import FlightDeckKit
import SwiftUI

extension ClearancePhase {
    var status: PadStatus {
        switch self {
        case .acknowledged: .good
        case .superseded, .expired, .failed: .caution
        case .notEligible, .availabilityUnknown, .notOffered, .tooEarly, .readyToRequest, .requested, .received: .note
        }
    }

    /// True while there is something to ask for or a wait for the time to ask.
    var offersRequest: Bool {
        switch self {
        case .tooEarly, .readyToRequest, .failed, .expired: true
        case .notEligible, .availabilityUnknown, .notOffered, .requested, .received, .superseded, .acknowledged:
            false
        }
    }
}

/// Clearance values in the words a controller would use.
enum PadClearanceWords {
    static func frequency(_ khz: UInt32) -> String {
        String(format: "%.3f MHz", Double(khz) / 1000)
    }

    static func climb(_ climb: InitialClimb) -> String {
        switch climb {
        case let .maintain(feet): "Maintain \(altitude(feet))"
        case let .climbViaSid(top?): "Climb via the departure procedure, top altitude \(altitude(top))"
        case .climbViaSid(nil): "Climb via the departure procedure"
        }
    }

    static func altitude(_ feet: UInt32) -> String { PadFormat.altitude(Double(feet)) }

    static func expect(_ expected: ExpectAltitude) -> String {
        "Expect \(altitude(expected.altitudeFt)) \(expected.minutesAfterDeparture) min after departure"
    }

    /// An expected altitude is no clearance to climb to it, so the two are never called the same.
    static func difference(_ altitude: ClearanceAltitudeComparison, isExpected: Bool) -> String? {
        let verb = isExpected ? "expect" : "cleared to"
        return switch altitude {
        case .notStated, .asFiled: nil
        case let .changed(filed?, final): "You filed \(self.altitude(filed)), \(verb) \(self.altitude(final))"
        case let .changed(nil, final): "You filed no altitude, \(verb) \(self.altitude(final))"
        }
    }

    static func name(of field: ClearanceRevisionDiff.FieldChange.Field) -> String {
        switch field {
        case .clearanceLimit: "Cleared to"
        case .sid: "Departure procedure"
        case .initialClimb: "Climb"
        case .expectAltitude: "Expected altitude"
        case .departureFrequency: "Frequency"
        case .squawk: "Squawk"
        case .holdForRelease: "Hold for release"
        case .releaseTime: "Released"
        case .voidTime: "Void time"
        case .edct: "Expected departure"
        case .remarks: "Remarks"
        }
    }

    /// A route with what was added and removed marked by more than color.
    static func marked(_ route: [ClearanceRouteElement]) -> Text {
        route.enumerated().reduce(Text(verbatim: "")) { text, element in
            let gap = element.offset == 0 ? "" : " "
            let part = Text(verbatim: element.element.text)
            let marked: Text = switch element.element.change {
            case .unchanged: part
            case .added: part.fontWeight(.semibold).underline()
            case .removed: part.strikethrough().foregroundStyle(.secondary)
            }
            return text + Text(verbatim: gap) + marked
        }
    }

    static func spoken(_ route: [ClearanceRouteElement]) -> String {
        route.map { element in
            switch element.change {
            case .unchanged: element.text
            case .added: "added \(element.text)"
            case .removed: "removed \(element.text)"
            }
        }.joined(separator: ", ")
    }
}
