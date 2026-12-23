import FlightDeckKit
import SwiftUI

/// The state of the official briefing over the map: how much there is to look at, or why it can no
/// longer be relied on. A tap opens it.
struct PadBriefingResultBar: View {
    let summary: BriefingSummary
    let isPdfLoading: Bool
    /// Why the PDF did not arrive. The briefing itself is complete without it.
    var pdfError: String?
    var onRetryPdf: (() -> Void)?
    let onOpen: () -> Void
    let onRebrief: () -> Void
    var onToggleMapOverlay: (() -> Void)?
    var isMapOverlayVisible = true
    var onDismiss: (() -> Void)?

    var body: some View {
        PadMapNotice {
            Button(action: onOpen) {
                HStack(spacing: PadStyle.Space.medium) { state }
                    .frame(minHeight: PadStyle.target)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(!hasContent)
            .accessibilityElement(children: .combine)
            .accessibilityHint("Opens the briefing")
        } actions: {
            actions
        }
    }

    @ViewBuilder
    private var state: some View {
        switch summary.state {
        case .fetching:
            ProgressView().controlSize(.small)
            Text("Getting the briefing").font(.padDetail)
        case let .failed(message):
            PadStatusLabel(status: .caution, text: message)
        case .normal:
            Text("Briefing").font(.padDetail.weight(.semibold))
            PadBriefingCounts(summary: summary)
        case let .stale(minutes):
            PadStatusLabel(status: .caution, text: "The briefing is \(minutes) min old")
        case .routeChanged:
            PadStatusLabel(status: .caution, text: "The route changed since the briefing")
        }
    }

    @ViewBuilder
    private var actions: some View {
        switch summary.state {
        case .fetching: EmptyView()
        case .failed: Button("Try again", action: onRebrief)
        case .stale, .routeChanged: Button("Update", action: onRebrief)
        case .normal:
            if isPdfLoading {
                ProgressView().controlSize(.small).accessibilityLabel("Loading the PDF")
            } else if let pdfError, let onRetryPdf {
                Button("Load the PDF", action: onRetryPdf).accessibilityHint("It did not arrive. \(pdfError)")
            }
        }
        if hasContent, let onToggleMapOverlay {
            Button(action: onToggleMapOverlay) {
                Image(systemName: isMapOverlayVisible ? "eye" : "eye.slash").frame(width: 32)
            }
            .accessibilityLabel(isMapOverlayVisible ? "Hide the briefing on the map" : "Show the briefing on the map")
        }
        if let onDismiss {
            Button(action: onDismiss) { Image(systemName: "xmark").frame(width: 32) }
                .accessibilityLabel("Hide this bar")
                .accessibilityHint("The briefing stays")
        }
    }

    private var hasContent: Bool {
        switch summary.state {
        case .normal, .stale, .routeChanged: true
        case .fetching, .failed: false
        }
    }
}
