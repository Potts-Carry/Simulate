import FlightDeckKit
import SwiftUI

/// Player for a recorded track.
struct PadTrackPreviewStrip: View {
    private static let speeds: [Float] = [1, 2, 5, 10, 20]

    let controller: FlightDeckController
    let onClose: () -> Void

    var body: some View {
        let track = controller.kmlPlayback
        HStack(spacing: PadStyle.Space.medium) {
            Button {
                controller.setKmlPlayback(paused: !track.paused, speedMultiplier: max(track.speedMultiplier, 0.5))
            } label: {
                Image(systemName: track.paused ? "play.fill" : "pause.fill")
                    .frame(width: PadStyle.target, height: PadStyle.target)
            }
            .accessibilityLabel(track.paused ? "Play the track" : "Pause the track")
            Slider(
                value: Binding { track.progressFraction } set: { controller.seekKml(fraction: $0) }, in: 0...1
            ) {
                Text("Position in the track")
            }
            Text("\(Self.time(track.elapsedSeconds)) of \(Self.time(track.durationSeconds))")
                .font(.padDetail)
                .lineLimit(1)
                .fixedSize()
            Menu {
                Picker("Speed", selection: Binding {
                    Self.speeds.min { abs($0 - track.speedMultiplier) < abs($1 - track.speedMultiplier) } ?? 1
                } set: {
                    controller.setKmlPlayback(paused: track.paused, speedMultiplier: $0)
                }) {
                    ForEach(Self.speeds, id: \.self) { Text("\(Int($0))×").tag($0) }
                }
            } label: {
                Text("\(Int(max(track.speedMultiplier, 1).rounded()))×")
                    .font(.padDetail.weight(.semibold))
                    .frame(minWidth: 32, minHeight: PadStyle.target)
            }
            .accessibilityLabel("Playback speed")
            Button(action: onClose) {
                Image(systemName: "xmark").frame(width: PadStyle.target, height: PadStyle.target)
            }
            .accessibilityLabel("Close the track")
        }
        .padding(.horizontal, PadStyle.Space.small)
        .padLiquidGlassCapsule(interactive: true)
    }

    private static func time(_ seconds: Double) -> String {
        let whole = max(Int(seconds.rounded()), 0)
        return String(format: "%d:%02d", whole / 60, whole % 60)
    }
}
