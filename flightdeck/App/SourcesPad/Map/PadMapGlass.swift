import SwiftUI
import FlightDeckKit

extension View {
    /// The glass of everything that floats over the map and can be used. There is one kind, without a color of its
    /// own, so that all of it looks alike on every map. Its tone comes from `padMapTone`.
    func padGlass(_ shape: some Shape = .capsule, isInteractive: Bool = true) -> some View {
        modifier(PadGlass(shape: shape, isInteractive: isInteractive))
    }

    /// Gives the controls in this view the tone that suits the map. All of them over one map look alike, so this
    /// belongs to a whole group and not to one button.
    func padMapTone(_ camera: PadMapCamera) -> some View { modifier(PadMapTone(camera: camera)) }

    /// The glass of a map button. In a `PadGlassContainer` it grows out of the glass next to it, and melts
    /// back into that when it goes. `neighbour` is the button below, which this glass lets out or takes in.
    @ViewBuilder
    func padMapGlass(
        _ shape: some Shape, id: String, in namespace: Namespace.ID, neighbour: String? = nil
    ) -> some View {
        if #available(iOS 26.0, *) {
            modifier(PadGlassSwell(part: .label, trigger: neighbour))
                .padGlass(shape)
                .glassEffectID(id, in: namespace)
                .glassEffectTransition(.matchedGeometry)
                .modifier(PadGlassSwell(part: .glass, trigger: neighbour))
        } else {
            padGlass(shape)
                .transition(.blurReplace.combined(with: .opacity))
        }
    }
}

extension EnvironmentValues {
    @Entry fileprivate var isPadGlassShaded = false
}

private struct PadGlass<Outline: Shape>: ViewModifier {
    let shape: Outline
    let isInteractive: Bool

    @Environment(\.isPadGlassShaded) private var isShaded

    /// So dark that small white text on it can be read over white paper, and still clear.
    private static var shade: Color { Color.black.opacity(0.35) }
    /// The grey of the system is too faint for small print on glass, at 3:1.
    private static var grey: Color { Color.primary.opacity(0.75) }

    func body(content: Content) -> some View {
        let content = content.foregroundStyle(Color.primary, Self.grey)
        if #available(iOS 26.0, *) {
            content.glassEffect(
                .regular.tint(isShaded ? Self.shade : nil).interactive(isInteractive), in: shape
            )
        } else {
            content.background(isShaded ? Self.shade : .clear, in: shape).background(.regularMaterial, in: shape)
        }
    }
}

/// A view of its own, so that only the controls are drawn again when the map under them turns light or dark.
private struct PadMapTone: ViewModifier {
    let camera: PadMapCamera

    func body(content: Content) -> some View {
        content
            .environment(\.colorScheme, camera.controlsTone == .light ? .light : .dark)
            .environment(\.isPadGlassShaded, camera.controlsTone == .shaded)
            .animation(.easeInOut(duration: 0.25), value: camera.controlsTone)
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
