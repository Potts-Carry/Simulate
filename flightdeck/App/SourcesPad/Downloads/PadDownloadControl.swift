import FlightDeckKit
import SwiftUI

/// Control at the end of a download row: download, progress with a stop, or done.
struct PadDownloadControl: View {
    /// Spoken with the action.
    let name: String
    let phase: AeroDownloadPhase?
    let isInstalled: Bool
    let download: () -> Void
    /// Without it the progress is only shown.
    let cancel: (() -> Void)?

    @ScaledMetric(relativeTo: .body) private var size = 26

    var body: some View {
        switch phase {
        case .queued: progress(0, spoken: "\(name), waiting")
        case .downloading(let fraction): progress(fraction, spoken: "\(name), \(Int(fraction * 100)) percent")
        case .verifying:
            ProgressView()
                .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                .accessibilityLabel("Checking \(name)")
        case .failed: start("arrow.clockwise.circle", spoken: "Try \(name) again")
        case nil where isInstalled:
            Image(systemName: PadStatus.good.symbol)
                .font(.title2)
                .foregroundStyle(PadStatus.good.tint)
                .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                .accessibilityLabel("On this \(PadDevice.name)")
        case nil: start("arrow.down.circle", spoken: "Download \(name)")
        }
    }

    private func start(_ symbol: String, spoken: String) -> some View {
        Button(action: download) {
            Image(systemName: symbol)
                .font(.title2)
                .foregroundStyle(PadTheme.accent)
                .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(spoken)
    }

    @ViewBuilder
    private func progress(_ fraction: Double, spoken: String) -> some View {
        let ring = ZStack {
            Circle().stroke(Color.padLine, lineWidth: 2.5)
            Circle()
                .trim(from: 0, to: min(max(fraction, 0), 1))
                .stroke(PadTheme.label, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
                .rotationEffect(.degrees(-90))
            if cancel != nil {
                RoundedRectangle(cornerRadius: 1.5)
                    .fill(PadTheme.accent)
                    .frame(width: size / 3, height: size / 3)
            }
        }
        .frame(width: size, height: size)
        .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
        if let cancel {
            Button(action: cancel) { ring.contentShape(Rectangle()) }
                .buttonStyle(.plain)
                .accessibilityLabel("Stop \(spoken)")
        } else {
            ring.accessibilityElement().accessibilityLabel(spoken)
        }
    }
}
