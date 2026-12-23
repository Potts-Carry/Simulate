import FlightDeckKit
import SwiftUI

extension BriefingTourProvenance {
    /// Who wrote a text, when it was not taken from the briefing.
    var author: String? {
        switch self {
        case .deterministic: nil
        case .appleFoundationModel: "Written by the language model on this device."
        case .externalLlm: "Written by your AI server."
        }
    }
}

extension BriefingFlightTour {
    /// Items that a model leaves out are added as stops of their own, without its text.
    func isWrittenByModel(_ stop: BriefingTourStop) -> Bool {
        provenance != .deterministic && !stop.id.hasPrefix("guarded-")
    }
}

/// What a language model wrote about a stop, marked as such. Facts from the briefing need no mark.
struct PadBriefingWrittenSummary: View {
    let tour: BriefingFlightTour
    let stop: BriefingTourStop
    let isWriting: Bool

    var body: some View {
        if tour.isWrittenByModel(stop), let author = tour.provenance.author {
            PadBriefingFact(
                symbol: "text.quote", text: stop.pilotTakeaway, note: "\(author) What the briefing itself says decides."
            )
        } else if isWriting {
            HStack(spacing: PadStyle.Space.medium) {
                ProgressView().controlSize(.small)
                Text("Writing a summary of the items")
            }
            .font(.padNote)
            .foregroundStyle(.secondary)
            .accessibilityElement(children: .combine)
        }
    }
}
