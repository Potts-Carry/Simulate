import FlightDeckKit
import SwiftUI

/// What the colours of the coverage map mean. Lists only those that can be on it now.
struct PadCoverageLegend: View {
    let items: [PadCoverageItem]
    let canSelect: Bool

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.large) { entries }
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) { entries }
        }
        .font(.padNote)
        .foregroundStyle(.secondary)
    }

    @ViewBuilder
    private var entries: some View {
        entry("On this \(PadDevice.name)", fill: PadCoverageState.installed.fill, line: PadCoverageState.installed.line)
        entry("Not downloaded", fill: PadCoverageState.available.fill, line: PadCoverageState.available.line)
        if items.contains(where: { $0.state == .downloading }) {
            entry("Downloading", fill: PadCoverageState.downloading.fill, line: PadCoverageState.downloading.line)
        }
        if items.contains(where: { $0.state == .failed }) {
            entry("Failed", fill: PadCoverageState.failed.fill, line: PadCoverageState.failed.line)
        }
        if canSelect {
            entry("Selected", fill: .padCoverageSelection.opacity(0.42), line: .padCoverageSelection)
            Text("Tap an area to select it")
        }
    }

    private func entry(_ label: String, fill: Color, line: Color) -> some View {
        Label {
            Text(label)
        } icon: {
            RoundedRectangle(cornerRadius: 2)
                .fill(fill)
                .stroke(line)
                .frame(width: 14, height: 10)
        }
    }
}
