import FlightDeckKit
import SwiftUI

/// Time and age of the radar on the map, with the loop.
///
/// Radar is always minutes old, and storms move in that time. So the time is on screen whenever
/// radar is, and turns into a warning when the frame is too old to act on.
struct PadRadarTimeline: View {
    /// Frames come every two to five minutes. After this long the feed has stopped.
    private static let staleAfter: TimeInterval = 20 * 60

    let radar: WeatherRadarModel

    var body: some View {
        TimelineView(.everyMinute) { timeline in
            PadMapNotice {
                if radar.frames.count > 1 {
                    Button { radar.togglePlaying() } label: {
                        Image(systemName: radar.isPlaying ? "pause.fill" : "play.fill")
                            .frame(width: PadStyle.target, height: PadStyle.target)
                    }
                    .accessibilityLabel(radar.isPlaying ? "Stop the radar loop" : "Play the radar loop")
                    frames
                }
                status(now: timeline.date)
                if radar.isLoading { ProgressView().controlSize(.small) }
            }
        }
        .buttonStyle(.plain)
    }

    private var frames: some View {
        HStack(spacing: PadStyle.Space.tight) {
            ForEach(radar.frames, id: \.self) { frame in
                RoundedRectangle(cornerRadius: 2)
                    .fill(frame == radar.selected ? AnyShapeStyle(.primary) : AnyShapeStyle(.tertiary))
                    .frame(width: 14, height: 4)
                    .frame(height: PadStyle.target)
                    .contentShape(Rectangle())
                    .onTapGesture { radar.select(frame) }
            }
        }
        .accessibilityElement()
        .accessibilityLabel("Radar time")
        .accessibilityValue(radar.selected.map { PadFormat.zulu($0 / 1_000) } ?? "None")
        .accessibilityAdjustableAction(step)
    }

    @ViewBuilder
    private func status(now: Date) -> some View {
        if let problem = radar.problem {
            PadStatusLabel(status: .caution, text: problem)
        } else if let selected = radar.selected {
            let age = radar.age(now: now) ?? 0
            let text = "Radar \(PadFormat.zulu(selected / 1_000)), "
                + PadFormat.age(since: Date(timeIntervalSince1970: Double(selected) / 1_000), now: now)
            if selected == radar.frames.last, age > Self.staleAfter {
                PadStatusLabel(status: .caution, text: text)
            } else if radar.image?.isPartial == true {
                PadStatusLabel(status: .caution, text: "\(text), parts are missing")
            } else {
                Text(text).font(.padDetail)
            }
        } else {
            Text("Loading radar").font(.padDetail).foregroundStyle(.secondary)
        }
    }

    private func step(_ direction: AccessibilityAdjustmentDirection) {
        guard let selected = radar.selected, let index = radar.frames.firstIndex(of: selected),
              let frame = radar.frames[safe: direction == .increment ? index + 1 : index - 1] else { return }
        radar.select(frame)
    }
}
