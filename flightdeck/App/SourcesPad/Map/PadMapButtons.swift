import FlightDeckKit
import SwiftUI

/// The buttons at the side of the map, as in Apple Maps. The capsule is always there. What undoes a turned
/// or leaning map grows out of the capsule when there is something to undo, and melts back into it
/// afterwards, so a flat map with north at the top shows the capsule alone.
struct PadMapButtons: View {
    let controller: FlightDeckController
    let camera: PadMapCamera
    let layers: PadLayerConfiguration
    @Binding var isLayersPanelExpanded: Bool
    @Binding var followMode: MapFollowMode
    @Binding var preferredFollowOrientation: MapFollowMode

    @Namespace private var glass

    /// Glass closer than this flows together. The buttons at rest are just far enough apart.
    private static let spacing: CGFloat = 8
    /// With every button there is.
    static let fullHeight = 4 * PadMetrics.mapButtonSize + 2 * spacing

    var body: some View {
        PadGlassContainer(spacing: Self.spacing) {
            VStack(spacing: Self.spacing) {
                VStack(spacing: 0) {
                    PadLayersButton(controller: controller, layers: layers, isExpanded: $isLayersPanelExpanded)
                    followButton
                }
                .padMapGlass(.capsule, id: "always", in: glass, neighbour: isLeanShown ? "lean" : compassID)

                if isLeanShown {
                    PadLeanButton(camera: camera).padMapGlass(.circle, id: "lean", in: glass, neighbour: compassID)
                }
                if let compassID {
                    compass.padMapGlass(.circle, id: compassID, in: glass)
                }
            }
        }
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { camera.buttonsFrame = $0 }
        .environment(\.colorScheme, camera.isBrightUnderButtons ? .light : .dark)
        .animation(.smooth(duration: 0.4), value: camera.buttons)
        .animation(.easeInOut(duration: 0.25), value: camera.isBrightUnderButtons)
        .animation(.snappy(duration: 0.25), value: followMode)
    }

    private var isLeanShown: Bool { !camera.buttons.isDisjoint(with: [.layFlat, .lean]) }

    private var compassID: String? { camera.buttons.contains(.compass) ? "compass" : nil }

    private var followButton: some View {
        Button(action: follow) {
            Image(systemName: followMode.symbolName)
                .font(.headline)
                .foregroundStyle(followMode == .free ? AnyShapeStyle(.primary) : AnyShapeStyle(PadTheme.accent))
                .contentTransition(.symbolEffect(.replace))
                .padMapButtonSize()
        }
        .buttonStyle(.plain)
        .accessibilityLabel(followAccessibilityLabel)
    }

    private var compass: some View {
        Button(action: turnNorth) {
            PadCompassRose(camera: camera).padMapButtonSize()
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Turn the map north up")
        .accessibilityValue("Facing \(CompassHeading.spokenHeading(camera.bearingDeg))")
    }

    private var followAccessibilityLabel: String {
        switch followMode {
        case .free: "Center the map on the aircraft, north up"
        case .northUp: "Turn the map with the track"
        case .trackUp: "Turn the map north up"
        }
    }

    /// The first tap goes to the aircraft with north up, the next turns the map with the aircraft, and
    /// one more turns it back.
    private func follow() {
        if controller.latestFrame?.ownship.gnssValid != true,
           controller.sourceMode == .connextLiveTcp || controller.sourceMode == .gdl90LiveUdp {
            controller.allowDeviceGnssFallback = true
            controller.syncDeviceSensorsActivation()
        }
        let next = followMode == .northUp ? MapFollowMode.trackUp : .northUp
        preferredFollowOrientation = next
        followMode = next
    }

    private func turnNorth() {
        if followMode == .trackUp {
            preferredFollowOrientation = .northUp
            followMode = .northUp
        }
        camera.move(to: PadMapCameraMove(bearingDeg: 0))
    }
}

/// Says what a tap does. It reads the camera itself, so it says so while it leaves as well.
private struct PadLeanButton: View {
    let camera: PadMapCamera

    var body: some View {
        let isLeaning = camera.buttons.contains(.layFlat)
        Button(action: camera.toggleLean) {
            Text(isLeaning ? "2D" : "3D")
                .font(.headline)
                .contentTransition(.numericText())
                .padMapButtonSize()
        }
        .buttonStyle(.plain)
        .accessibilityLabel(isLeaning ? "Look straight down" : "Tilt the map")
    }
}

/// A compass rose with a red needle to the north and the direction that is up in letters.
private struct PadCompassRose: View {
    let camera: PadMapCamera

    var body: some View {
        let bearing = camera.bearingDeg
        let label = CompassHeading.cardinal(bearing)
        ZStack {
            ZStack {
                ForEach(1..<16, id: \.self) { tick in
                    let isCardinal = tick.isMultiple(of: 4)
                    Rectangle()
                        .fill(Color.primary.opacity(isCardinal ? 0.95 : 0.32))
                        .frame(width: isCardinal ? 2.0 : 1.4, height: isCardinal ? 5.5 : 4.0)
                        .offset(y: -PadMetrics.mapButtonSize * 0.39)
                        .rotationEffect(.degrees(Double(tick) * 22.5))
                }
                PadNeedle()
                    .fill(PadTheme.warning)
                    .frame(width: 5.5, height: 5.0)
                    .offset(y: -PadMetrics.mapButtonSize * 0.39)
            }
            .rotationEffect(.degrees(-bearing))
            Text(label)
                .font(label.count <= 1 ? .title3 : .footnote.weight(.medium))
                .foregroundStyle(.primary)
        }
        .transaction { $0.animation = nil }
    }
}

private struct PadNeedle: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.midX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}
