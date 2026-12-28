import SwiftUI
import FlightDeckKit

/// Standalone `Map | SVS` primary view-mode capsule for placement in the coordinated top chrome row.
struct PadPrimaryModeSwitcher: View {
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var svsLookOffset: SvsLookOffset
    @Binding var northLocked: Bool
    @Binding var orbit: OrbitCameraState
    let camera: PadMapCamera

    @Environment(\.padLayoutContext) private var layoutContext
    @Namespace private var switcherNamespace

    var body: some View {
        HStack(spacing: 2) {
            ForEach(PadPrimaryViewMode.allCases) { mode in
                let isActive = primaryMode == mode
                Button {
                    withAnimation(.snappy) { switchPrimaryMode(to: mode) }
                } label: {
                    Label(mode == .map ? "Map" : "3D view", systemImage: mode == .map ? "map" : "viewfinder")
                        .font(.padDetail.weight(.semibold))
                        .foregroundStyle(isActive ? PadTheme.value : PadTheme.label)
                        .lineLimit(1)
                        .fixedSize()
                        .padding(.horizontal, PadStyle.Space.medium)
                        .frame(minHeight: PadMetrics.buttonSize - 6)
                        .background(
                            isActive ? Color.padWell : Color.clear,
                            in: RoundedRectangle(cornerRadius: PadMetrics.buttonSize / 2, style: .continuous)
                        )
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityHint(mode == .svs ? "Synthetic vision from the aircraft" : "")
                .accessibilityAddTraits(isActive ? .isSelected : [])
            }
        }
        .padding(3)
        .padClearGlassRounded(cornerRadius: PadMetrics.buttonSize / 2)
        .padGlassEffectID("flightdeck.view.switcher", in: switcherNamespace)
        .fixedSize()
    }

    private func switchPrimaryMode(to next: PadPrimaryViewMode) {
        guard next != primaryMode else { return }
        if next == .svs {
            svsLookOffset.reset()
            primaryMode = .svs
        } else {
            let dev = controller.deviceSensors.latestDeviceHeading
            if let own = controller.latestFrame?.ownship,
               let lat = own.latitudeDeg,
               let lon = own.longitudeDeg {
                orbit.latitude = lat
                orbit.longitude = lon
                orbit.zoom = max(orbit.zoom, 9.2)
                orbit.pitchDeg = 0.0
                orbit.bearingDeg = northLocked
                    ? 0.0
                    : (OwnshipHeadingPolicy.headingForMapRotation(
                        ownship: own,
                        deviceHeadingDeg: dev?.degrees,
                        deviceHeadingIsTrue: dev?.isTrue ?? true
                    )?.degrees ?? 0.0)
            }
            camera.show(orbit, movingTo: nil)
            primaryMode = .map
        }
    }
}

/// Top-trailing view-mode switcher (`Map | SVS`) and context-specific perspective / orientation stack.
///
/// Design rationale:
/// - `Map` is the exocentric EFB/GCS situational globe (`Free` / `North Up` / `Track Up` follow lock,
///   dynamic `CompassRose`, and `2D/3D` tilt). Conformal boresight HUD never appears in `Map`.
/// - `SVS` is the egocentric vehicle viewport (`FPV` 1st-person cockpit camera vs. `Chase` 3rd-person
///   trail camera). Conformal `HUD` is strictly a 1st-person boresight instrument (`FPV` only);
///   Glance returns the first-person camera after touch release. Chase keeps its orbit.
struct PadViewControlsCluster: View {
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var svsSubMode: SvsSubMode
    @Binding var svsLookOffset: SvsLookOffset
    @Binding var followMode: MapFollowMode
    @Binding var preferredFollowOrientation: MapFollowMode
    @Binding var northLocked: Bool
    @Binding var orbit: OrbitCameraState
    let camera: PadMapCamera
    @Binding var showHudOverlay: Bool
    let layers: PadLayerConfiguration
    /// When `false`, renders only the floating Map circles / SVS perspective stack so the
    /// `Map | SVS` capsule can sit cleanly inside `PadCockpitView`'s coordinated Row 1.
    var includePrimaryModeSwitcher: Bool = true

    @Environment(\.padLayoutContext) private var layoutContext
    private var mapCircleSize: CGFloat { layoutContext.isCompact ? 44 : 48 }
    private static let mapCircleSpacing: CGFloat = 8

    @Namespace private var controlsNamespace

    var body: some View {
        VStack(alignment: .trailing, spacing: 12) {
            if includePrimaryModeSwitcher {
                PadPrimaryModeSwitcher(
                    controller: controller,
                    primaryMode: $primaryMode,
                    svsLookOffset: $svsLookOffset,
                    northLocked: $northLocked,
                    orbit: $orbit,
                    camera: camera
                )
            }

            if primaryMode == .map {
                mapControlsGroup
            } else {
                PadGlassContainer(spacing: PadMetrics.controlSpacing) {
                    svsPerspectivePill
                }
            }
        }
    }

    // MARK: - Map controls

    private var mapControlsScheme: ColorScheme {
        (controller.primaryBody == .earth && layers.aeroChart != .none) ? .light : .dark
    }

    /// Three circles as in Apple Maps. Each shows at once what the pilot asked for, and the map follows.
    private var mapControlsGroup: some View {
        let scheme = mapControlsScheme
        let isCompassShown = !camera.isNorthUp || followMode == .trackUp
        return PadGlassContainer(spacing: 4) {
            VStack(spacing: Self.mapCircleSpacing) {
                mapCircle(colorScheme: scheme, action: follow) {
                    Image(systemName: followMode.symbolName)
                        .font(.headline)
                        .foregroundStyle(followMode == .free ? AnyShapeStyle(.primary) : AnyShapeStyle(PadTheme.accent))
                        .contentTransition(.symbolEffect(.replace))
                }
                .accessibilityLabel(followAccessibilityLabel)

                mapCircle(colorScheme: scheme, action: tilt) {
                    Text(camera.isTilted ? "2D" : "3D")
                        .font(.headline)
                        .foregroundStyle(canTilt ? .primary : .tertiary)
                        .contentTransition(.numericText())
                }
                .disabled(!canTilt)
                .accessibilityLabel(camera.isTilted ? "Look straight down" : "Tilt the map")

                if isCompassShown {
                    mapCircle(colorScheme: scheme, action: turnNorth) {
                        CompassRose(camera: camera, diameter: mapCircleSize)
                    }
                    .transition(.blurReplace.combined(with: .opacity))
                    .accessibilityLabel("Turn the map north up")
                    .accessibilityValue("Facing \(CompassHeading.spokenHeading(camera.bearingDeg))")
                }
            }
        }
        .animation(.easeOut(duration: 0.25), value: isCompassShown)
        .animation(.snappy(duration: 0.25), value: camera.isTilted)
        .animation(.snappy(duration: 0.25), value: followMode)
    }

    /// A leaning map can always be laid flat again.
    private var canTilt: Bool { camera.canTilt || camera.isTilted }

    private func mapCircle(
        colorScheme: ColorScheme, action: @escaping () -> Void, @ViewBuilder label: () -> some View
    ) -> some View {
        Button(action: action) {
            label()
                // The circles keep their size, and larger text does not fit in them.
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .frame(width: mapCircleSize, height: mapCircleSize)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .padAppleMapGlassCircle(colorScheme: colorScheme)
    }

    private func tilt() {
        camera.move(to: PadMapCameraMove(pitchDeg: camera.isTilted ? 0 : PadMapCamera.tilt))
    }

    private func turnNorth() {
        if followMode == .trackUp {
            preferredFollowOrientation = .northUp
            followMode = .northUp
        }
        camera.move(to: PadMapCameraMove(bearingDeg: 0))
    }

    // MARK: - `SVS` Controls (`FPV | Chase` + `HUD` in `FPV` + `Recenter` when offset)

    private var svsPerspectivePill: some View {
        VStack(spacing: 2) {
            ForEach(SvsSubMode.allCases) { mode in
                svsButton(
                    mode == .fpv ? "Cockpit" : "Chase",
                    symbol: mode == .fpv ? "airplane.circle" : "camera.metering.center.weighted", isOn: svsSubMode == mode
                ) {
                    withAnimation(.snappy) { svsSubMode = mode }
                }
            }
            if svsSubMode == .fpv {
                pillDivider
                svsButton("HUD", symbol: "scope", isOn: showHudOverlay) { showHudOverlay.toggle() }
                    .accessibilityLabel("Head-up display")
                if controller.panelStatus.imuActive {
                    svsButton("Zero", symbol: "level", isOn: controller.panelStatus.mountCaged) {
                        _ = controller.cageAttitudeZero()
                    }
                    .accessibilityLabel("Set pitch and roll to zero as mounted now")
                }
                if showHudOverlay {
                    svsButton("Return", symbol: "arrow.uturn.backward.circle", isOn: svsLookOffset.automaticReturn) {
                        svsLookOffset.automaticReturn.toggle()
                        if svsLookOffset.automaticReturn { svsLookOffset.reset() }
                    }
                    .accessibilityLabel("Return to the forward view after a glance")
                }
            }
            if svsLookOffset.isNonDefault {
                pillDivider
                svsButton("Center", symbol: "dot.scope", isOn: false) {
                    withAnimation(.snappy) { svsLookOffset.reset() }
                }
                .accessibilityLabel("Look straight ahead again")
            }
        }
        .padding(PadStyle.Space.tight)
        .padClearGlassRounded(cornerRadius: 20)
        .padGlassEffectID("flightdeck.svs.pill", in: controlsNamespace)
    }

    private func svsButton(_ name: String, symbol: String, isOn: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: 2) {
                Image(systemName: symbol).font(.padDetail)
                Text(name).font(.caption2.weight(.semibold)).lineLimit(1)
            }
            .foregroundStyle(isOn ? PadTheme.value : PadTheme.label)
            .padding(.horizontal, PadStyle.Space.small)
            .frame(minWidth: 60, minHeight: PadStyle.target)
            .background(
                isOn ? Color.padWell : Color.clear, in: RoundedRectangle(cornerRadius: 16, style: .continuous)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private var pillDivider: some View {
        Rectangle()
            .fill(PadTheme.separator)
            .frame(width: 28, height: 1)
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
}

/// Apple Maps-inspired subtle rotating compass rose with crisp red north needle and upright cardinal label.
private struct CompassRose: View {
    let camera: PadMapCamera
    var diameter: CGFloat = 48

    var body: some View {
        let headingDegrees = camera.bearingDeg
        let label = CompassHeading.cardinal(headingDegrees)
        let isSingleChar = label.count <= 1
        return ZStack {
            ZStack {
                ForEach(1..<16, id: \.self) { tick in
                    let isCardinal = tick.isMultiple(of: 4)
                    Rectangle()
                        .fill(Color.primary.opacity(isCardinal ? 0.95 : 0.32))
                        .frame(
                            width: isCardinal ? 2.0 : 1.4,
                            height: isCardinal ? 5.5 : 4.0
                        )
                        .offset(y: -diameter * 0.39)
                        .rotationEffect(.degrees(Double(tick) * 22.5))
                }
                TrianglePointer()
                    .fill(PadTheme.warning)
                    .frame(width: 5.5, height: 5.0)
                    .offset(y: -diameter * 0.39)
            }
            .rotationEffect(.degrees(-headingDegrees))

            Text(label)
                .font(isSingleChar ? .title3 : .footnote.weight(.medium))
                .foregroundStyle(.primary)
        }
        .frame(width: diameter, height: diameter)
        .transaction { $0.animation = nil }
    }
}

private struct TrianglePointer: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.midX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}
