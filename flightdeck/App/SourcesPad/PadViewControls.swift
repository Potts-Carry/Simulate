import SwiftUI
import FlightDeckKit

/// Standalone `Map | SVS` primary view-mode capsule for placement in the coordinated top chrome row.
struct PadPrimaryModeSwitcher: View {
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var svsLookOffset: SvsLookOffset
    @Binding var northLocked: Bool
    @Binding var orbit: OrbitCameraState
    let liveOrientation: PadLiveMapOrientation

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
            liveOrientation.update(bearingDeg: orbit.bearingDeg, pitchDeg: orbit.pitchDeg)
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
    let liveOrientation: PadLiveMapOrientation
    @Binding var showHudOverlay: Bool
    let layers: PadLayerConfiguration
    let effectiveZoom: Double
    /// When `false`, renders only the floating Map circles / SVS perspective stack so the
    /// `Map | SVS` capsule can sit cleanly inside `PadCockpitView`'s coordinated Row 1.
    var includePrimaryModeSwitcher: Bool = true

    @Environment(\.padLayoutContext) private var layoutContext
    private var mapCircleSize: CGFloat { layoutContext.isCompact ? 44 : 48 }
    private static let mapCircleSpacing: CGFloat = 8

    @Namespace private var controlsNamespace
    @State private var levelTransitionState: LevelPillState = .idle
    @State private var levelResetTask: Task<Void, Never>?

    private enum LevelPillState {
        case idle
        case flippingTo3D
        case hidingWhileFlattening
    }

    var body: some View {
        VStack(alignment: .trailing, spacing: 12) {
            if includePrimaryModeSwitcher {
                PadPrimaryModeSwitcher(
                    controller: controller,
                    primaryMode: $primaryMode,
                    svsLookOffset: $svsLookOffset,
                    northLocked: $northLocked,
                    orbit: $orbit,
                    liveOrientation: liveOrientation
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
        .onChange(of: liveOrientation.is3DPerspective) { _, is3D in
            if !is3D {
                levelResetTask?.cancel()
                levelResetTask = nil
                levelTransitionState = .idle
            }
        }
        .onChange(of: liveOrientation.pitchDeg) { oldPitch, newPitch in
            if levelTransitionState == .hidingWhileFlattening, newPitch > oldPitch + 0.8 {
                levelResetTask?.cancel()
                levelResetTask = nil
                withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
                    levelTransitionState = .idle
                }
            }
        }
    }

    // MARK: - `Map` Controls (Apple Maps iOS 26: isolated Liquid Glass circles + animated emergence)

    private var mapControlsScheme: ColorScheme {
        (controller.primaryBody == .earth && layers.aeroChart != .none) ? .light : .dark
    }

    private var mapControlsGroup: some View {
        let is3DPitched = liveOrientation.is3DPerspective
        let showLevelCircle = (is3DPitched && levelTransitionState != .hidingWhileFlattening)
            || levelTransitionState == .flippingTo3D
        let isRotated = abs(PadLiveMapOrientation.shortestSignedAngleToNorth(liveOrientation.bearingDeg)) > 0.5
            || followMode == .trackUp
        let scheme = mapControlsScheme
        let circleSize = mapCircleSize

        return PadGlassContainer(spacing: 4) {
            VStack(spacing: Self.mapCircleSpacing) {
                Button {
                    handleFollowOrHomeTap()
                } label: {
                    Image(systemName: followMode.symbolName)
                        .font(.headline)
                        .foregroundStyle(followMode == .free ? AnyShapeStyle(.primary) : AnyShapeStyle(PadTheme.accent))
                        .contentTransition(.symbolEffect(.replace.downUp))
                        .frame(width: circleSize, height: circleSize)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .padAppleMapGlassCircle(id: "flightdeck.map.location", in: controlsNamespace, colorScheme: scheme)
                .accessibilityLabel(followAccessibilityLabel)

                if showLevelCircle {
                    Button {
                        triggerFlattenTo2D()
                    } label: {
                        Text(levelTransitionState == .flippingTo3D ? "3D" : "2D")
                            .font(.headline)
                            .foregroundStyle(.primary)
                            .contentTransition(.numericText())
                            .rotation3DEffect(
                                .degrees(levelTransitionState == .flippingTo3D ? 360 : 0),
                                axis: (x: 0, y: 1, z: 0),
                                perspective: 0.45
                            )
                            .frame(width: circleSize, height: circleSize)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .padAppleMapGlassCircle(id: "flightdeck.map.level", in: controlsNamespace, colorScheme: scheme)
                    .transition(.offset(y: -56).combined(with: .scale(scale: 0.72)).combined(with: .opacity))
                    .accessibilityLabel("Look straight down, return to 2D")
                }

                if isRotated {
                    Button {
                        triggerResetToNorth()
                    } label: {
                        CompassRose(
                            headingDegrees: liveOrientation.bearingDeg,
                            diameter: circleSize
                        )
                        .frame(width: circleSize, height: circleSize)
                        .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .padAppleMapGlassCircle(id: "flightdeck.map.compass", in: controlsNamespace, colorScheme: scheme)
                    .transition(.offset(y: -56).combined(with: .scale(scale: 0.72)).combined(with: .opacity))
                    .accessibilityLabel("Facing \(CompassHeading.spokenHeading(liveOrientation.bearingDeg)), turn back to north")
                }
            }
        }
        .animation(.spring(response: 0.34, dampingFraction: 0.82), value: showLevelCircle)
        .animation(.spring(response: 0.34, dampingFraction: 0.82), value: isRotated)
        .animation(.spring(response: 0.32, dampingFraction: 0.84), value: followMode)
    }

    private func triggerFlattenTo2D() {
        levelResetTask?.cancel()
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        withAnimation(.spring(response: 0.22, dampingFraction: 0.80)) {
            levelTransitionState = .flippingTo3D
        }
        NotificationCenter.default.post(
            name: .flightDeckAnimatePitch,
            object: nil,
            userInfo: [
                "pitchDeg": 0.0,
                "zoom": orbit.zoom,
            ]
        )
        levelResetTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(170))
            guard !Task.isCancelled else { return }
            withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
                levelTransitionState = .hidingWhileFlattening
            }
        }
    }

    private func triggerResetToNorth() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        withAnimation(.spring(response: 0.34, dampingFraction: 0.82)) {
            if followMode == .trackUp {
                followMode = .northUp
                preferredFollowOrientation = .northUp
                northLocked = true
                orbit.bearingDeg = 0.0
                orbit.globePose = nil
                liveOrientation.update(bearingDeg: orbit.bearingDeg, pitchDeg: orbit.pitchDeg)
                centerOrbitOnOwnshipIfValid()
            } else {
                NotificationCenter.default.post(
                    name: .flightDeckAnimateBearing,
                    object: nil,
                    userInfo: [
                        "bearingDeg": 0.0,
                        "lockNorth": true,
                        "duration": 0.34,
                    ]
                )
            }
        }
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

    /// Apple Maps location & heading tracking cycle:
    /// - Off ownship (`free`) -> Center on ownship in `North Up` (`location.fill`).
    /// - Centered (`northUp`) -> `Track / Heading Up` (`location.north.line.fill`).
    /// - `Track / Heading Up` -> `North Up` (`location.fill`).
    private func handleFollowOrHomeTap() {
        if controller.latestFrame?.ownship.gnssValid != true,
           (controller.sourceMode == .connextLiveTcp || controller.sourceMode == .gdl90LiveUdp) {
            controller.allowDeviceGnssFallback = true
            controller.syncDeviceSensorsActivation()
        }

        let targetMode: MapFollowMode = switch followMode {
        case .free, .trackUp: .northUp
        case .northUp: .trackUp
        }
        preferredFollowOrientation = targetMode
        followMode = targetMode
        switch targetMode {
        case .northUp:
            northLocked = true
            orbit.bearingDeg = 0.0
            centerOrbitOnOwnshipIfValid()
        case .trackUp:
            northLocked = false
            applyTrackUpBearingFromOwnship()
            centerOrbitOnOwnshipIfValid()
        case .free:
            break
        }
        liveOrientation.update(bearingDeg: orbit.bearingDeg, pitchDeg: orbit.pitchDeg)
    }

    private func applyTrackUpBearingFromOwnship() {
        let dev = controller.deviceSensors.latestDeviceHeading
        if let resolved = OwnshipHeadingPolicy.headingForMapRotation(
            ownship: controller.latestFrame?.ownship,
            deviceHeadingDeg: dev?.degrees,
            deviceHeadingIsTrue: dev?.isTrue ?? true
        ) {
            orbit.bearingDeg = resolved.degrees
        }
    }

    private func centerOrbitOnOwnshipIfValid() {
        guard let own = controller.latestFrame?.ownship,
              let lat = own.latitudeDeg,
              let lon = own.longitudeDeg,
              abs(lat) > 1e-4 || abs(lon) > 1e-4 else {
            return
        }
        orbit.latitude = lat
        orbit.longitude = lon
        if orbit.zoom < 8.0 {
            orbit.zoom = 10.2
        }
    }
}

/// Apple Maps-inspired subtle rotating compass rose with crisp red north needle and upright cardinal label.
private struct CompassRose: View {
    let headingDegrees: Double
    var diameter: CGFloat = 48

    var body: some View {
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
