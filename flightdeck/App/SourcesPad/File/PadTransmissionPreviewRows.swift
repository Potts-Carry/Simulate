#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// The parts of a transmission preview: the verdict, the ICAO message and the request around it.
struct PadTransmissionPreviewRows: View {
    let preview: TransmissionPreview

    var body: some View {
        verdict
        if let message = preview.atsMessage {
            PadDivider()
            PadTransmissionTextRow(title: "ICAO message", text: message.text, startsOpen: true)
            if !message.missing.isEmpty {
                PadStatusLabel(
                    status: .caution,
                    text: "???? stands for \(message.missing.count == 1 ? "a value" : "values") the plan does not have."
                )
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.bottom, PadStyle.Space.medium)
            }
            if !message.supplementary.isEmpty {
                PadDivider()
                PadTransmissionTextRow(
                    title: "Supplementary information", detail: "Kept by Flight Service, not part of the message",
                    text: message.supplementary, startsOpen: false
                )
            }
        }
        if let request = preview.request { requestRows(request) }
    }

    private var verdict: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            PadStatusLabel(
                status: preview.wouldTransmit ? .good : .stop,
                text: preview.wouldTransmit ? "This would be sent" : "This would not be sent"
            )
            ForEach(Array(preview.blocks.enumerated()), id: \.offset) { _, block in
                Text(reason(of: block)).font(.padDetail).foregroundStyle(.secondary)
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }

    /// The problems themselves are shown at their fields.
    private func reason(of block: TransmissionPreview.Block) -> String {
        let count = block.issues.count { $0.severity == .error }
        guard block.kind == .validation, count > 0 else { return block.message }
        return count == 1 ? "1 field needs attention" : "\(count) fields need attention"
    }

    @ViewBuilder
    private func requestRows(_ request: TransmissionPreview.Request) -> some View {
        PadDivider()
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            Text("Request").font(.padBody)
            Text("\(request.method) \(request.path)").font(.padCode).textSelection(.enabled)
            ForEach(Array(request.headers.enumerated()), id: \.offset) { _, header in
                Text(header.isCredential ? "\(header.name): hidden" : header.name)
                    .font(.padCode)
                    .foregroundStyle(.secondary)
            }
        }
        .padRow()
        if let body = request.bodyJson {
            PadDivider()
            PadTransmissionTextRow(title: "Request body", text: body, startsOpen: false)
        }
    }
}
#endif
