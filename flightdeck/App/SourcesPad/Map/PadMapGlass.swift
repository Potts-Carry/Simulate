import SwiftUI

extension View {
    /// The glass of a map button. In a `PadGlassContainer` it grows out of the glass next to it, and melts
    /// back into that when it goes. `neighbour` is the button below, which this glass lets out or takes in.
    @ViewBuilder
    func padMapGlass(
        _ shape: some Shape, id: String, in namespace: Namespace.ID, neighbour: String? = nil
    ) -> some View {
        if #available(iOS 26.0, *) {
            modifier(PadGlassSwell(part: .label, trigger: neighbour))
                .glassEffect(.regular.interactive(), in: shape)
                .glassEffectID(id, in: namespace)
                .glassEffectTransition(.matchedGeometry)
                .modifier(PadGlassSwell(part: .glass, trigger: neighbour))
        } else {
            background(.regularMaterial, in: shape)
                .transition(.blurReplace.combined(with: .opacity))
        }
    }
}

/// Glass that lets a button out or takes one in swells for a moment while its label dissolves and forms
/// again, as in Apple Maps. A morph moves only the button that comes or goes, so this moves the other one.
private struct PadGlassSwell: ViewModifier {
    enum Part {
        /// Dissolves. This has to be inside the glass.
        case label
        /// Swells, with the label on it.
        case glass
    }

    let part: Part
    let trigger: String?

    @Environment(\.accessibilityReduceMotion) private var isMotionReduced

    private nonisolated static let widest = 1.2
    private nonisolated static let blur = 7.0
    /// Seconds to the widest, and back.
    private static let rise = 0.15
    private static let fall = 0.3

    func body(content: Content) -> some View {
        content.keyframeAnimator(initialValue: 0.0, trigger: isMotionReduced ? nil : trigger) { view, swell in
            view
                .blur(radius: part == .label ? Self.blur * swell : 0)
                .scaleEffect(part == .glass ? 1 + (Self.widest - 1) * swell : 1)
        } keyframes: { _ in
            CubicKeyframe(1, duration: Self.rise)
            SpringKeyframe(0, duration: Self.fall, spring: .smooth(duration: Self.fall))
        }
    }
}
