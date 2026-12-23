import SwiftUI

/// Steps through the briefing items. Next is the one action most pilots need, so it stands out.
struct PadBriefingTourControls: View {
    /// Counted from zero.
    let position: Int
    let count: Int
    let isPlaying: Bool
    let canPlay: Bool
    /// In flight the map stays with the aircraft.
    let canCenter: Bool
    let onStep: (Int) -> Void
    let onPlay: () -> Void
    let onCenter: () -> Void

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.small) {
                steps(previous: true, next: true)
                Spacer(minLength: PadStyle.Space.medium)
                play(isNamed: true)
                center
            }
            HStack(spacing: PadStyle.Space.small) {
                steps(previous: false, next: true)
                Spacer(minLength: 0)
                play(isNamed: false)
                center
            }
            VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                if count > 1 { counter }
                HStack(spacing: PadStyle.Space.small) {
                    if count > 1 {
                        previous(isNamed: false)
                        next(isNamed: false)
                    }
                    play(isNamed: false)
                    center
                }
            }
        }
        .buttonBorderShape(.capsule)
    }

    @ViewBuilder
    private func steps(previous isPreviousNamed: Bool, next isNextNamed: Bool) -> some View {
        if count > 1 {
            previous(isNamed: isPreviousNamed)
            counter
            next(isNamed: isNextNamed)
        }
    }

    private var counter: some View {
        Text("\(position + 1) of \(count)")
            .font(.padDetail)
            .foregroundStyle(.secondary)
            .fixedSize()
            .accessibilityLabel("Item \(position + 1) of \(count)")
    }

    private func previous(isNamed: Bool) -> some View {
        button("Previous", symbol: "chevron.left", isNamed: isNamed) { onStep(-1) }
    }

    private func next(isNamed: Bool) -> some View {
        let isLast = position == count - 1
        return Button { onStep(1) } label: {
            label(isLast ? "Start over" : "Next", symbol: isLast ? "arrow.counterclockwise" : "chevron.right", isNamed: isNamed)
        }
        .buttonStyle(.borderedProminent)
        .fixedSize()
    }

    @ViewBuilder
    private func play(isNamed: Bool) -> some View {
        if count > 1 {
            button(isPlaying ? "Pause" : "Play", symbol: isPlaying ? "pause.fill" : "play.fill", isNamed: isNamed, action: onPlay)
                .disabled(!canPlay)
                .accessibilityHint("Flies to one item after the other. Works on the ground only.")
        }
    }

    private var center: some View {
        button("Center the map on this item", symbol: "scope", isNamed: false, action: onCenter)
            .disabled(!canCenter)
    }

    private func button(_ title: String, symbol: String, isNamed: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) { label(title, symbol: symbol, isNamed: isNamed) }
            .buttonStyle(.bordered)
            .fixedSize()
    }

    private func label(_ title: String, symbol: String, isNamed: Bool) -> some View {
        Group {
            if isNamed { Label(title, systemImage: symbol) } else { Image(systemName: symbol) }
        }
        .font(.padDetail.weight(.medium))
        .lineLimit(1)
        // The button style adds the rest of the 44 points.
        .frame(minWidth: PadStyle.target - 24, minHeight: PadStyle.target - 12)
        .accessibilityLabel(title)
    }
}
