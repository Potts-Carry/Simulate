import ARKit
import CompositorServices
import CoreGraphics
import Darwin
import FlightDeckKit
import Foundation
import Metal
import QuartzCore
import Spatial
import SwiftUI
import os
import simd

/// Thread-safe holder preserving the `maplibre_visionos` instance across compositor layer invalidations.
private final class XrParkedMapStore: @unchecked Sendable {
    static let shared = XrParkedMapStore()
    private let lock = NSLock()
    private var primaryEntry: (map: OpaquePointer, width: Int, height: Int)?
    private var ssiEntry: (map: OpaquePointer, width: Int, height: Int)?

    func park(map: OpaquePointer, width: Int, height: Int, isSsi: Bool = false) {
        lock.withLock {
            if isSsi {
                ssiEntry = (map, width, height)
            } else {
                primaryEntry = (map, width, height)
            }
        }
    }

    func take(width: Int, height: Int, isSsi: Bool = false) -> OpaquePointer? {
        lock.withLock {
            let current = isSsi ? ssiEntry : primaryEntry
            guard let existing = current, existing.width == width, existing.height == height else {
                return nil
            }
            if isSsi {
                ssiEntry = nil
            } else {
                primaryEntry = nil
            }
            return existing.map
        }
    }
}

/// Thread-safe state backing `XrSpatialMenuGate` between `onSpatialEvent` and the 90 Hz render thread.
private final class XrMenuGateHolder: @unchecked Sendable {
    private let lock = NSLock()
    private var gate = XrSpatialMenuGate()
    private var headMatrix: simd_float4x4 = matrix_identity_float4x4
    private var ssiCenterWorld: SIMD3<Float> = .zero
    private var ssiRadiusM: Float = XrSsiMath.defaultSsiRadiusM
    private var ssiMode: XrSsiMode = .hidden

    func updateContext(
        headMatrix: simd_float4x4,
        ssiCenterWorld: SIMD3<Float>,
        ssiRadiusM: Float,
        ssiMode: XrSsiMode
    ) {
        lock.withLock {
            self.headMatrix = headMatrix
            self.ssiCenterWorld = ssiCenterWorld
            self.ssiRadiusM = ssiRadiusM
            self.ssiMode = ssiMode
        }
    }

    func noteHandInteraction(nowTime: TimeInterval) {
        lock.withLock {
            gate.noteHandInteraction(nowTime: nowTime)
        }
    }

    func handleSpatialTap(rayOrigin: SIMD3<Float>, rayDir: SIMD3<Float>, nowTime: TimeInterval) -> Bool {
        lock.withLock {
            let hitsSsi = (ssiMode == .floatingGlobe)
                && XrSsiMath.rayIntersectSsiSphere(
                    rayOrigin: rayOrigin,
                    rayDir: rayDir,
                    center: ssiCenterWorld,
                    radius: ssiRadiusM + 0.04
                ) != nil
            return gate.shouldOpenPreflight(
                nowTime: nowTime,
                rayHitsSsi: hitsSsi,
                isVrPlanning: (ssiMode == .vrPlanning)
            )
        }
    }
}

/// Compositor configuration dynamically negotiating supported format, depth, and layout
/// with `LayerRenderer.Capabilities` for both physical Vision Pro and visionOS Simulator.
struct XrCompositorConfiguration: CompositorLayerConfiguration {
    private static let logger = Logger(subsystem: "systems.sokoly.efb", category: "XrCompositor")

    func makeConfiguration(
        capabilities: LayerRenderer.Capabilities,
        configuration: inout LayerRenderer.Configuration
    ) {
        let colorFormats = capabilities.supportedColorFormats
        let depthFormats = capabilities.supportedDepthFormats
        let layouts = capabilities.supportedLayouts(options: [])

        if colorFormats.contains(.bgra8Unorm_srgb) {
            configuration.colorFormat = .bgra8Unorm_srgb
        } else if colorFormats.contains(.rgba16Float) {
            configuration.colorFormat = .rgba16Float
        } else if let first = colorFormats.first {
            configuration.colorFormat = first
        }

        if depthFormats.contains(.depth32Float) {
            configuration.depthFormat = .depth32Float
        } else if let first = depthFormats.first {
            configuration.depthFormat = first
        }

        if layouts.contains(.dedicated) {
            configuration.layout = .dedicated
        } else if layouts.contains(.layered) {
            configuration.layout = .layered
        } else if layouts.contains(.shared) {
            configuration.layout = .shared
        } else if let first = layouts.first {
            configuration.layout = first
        }

        configuration.isFoveationEnabled = false

        let chosenColor = configuration.colorFormat.rawValue
        let chosenDepth = configuration.depthFormat.rawValue
        let chosenLayout = String(describing: configuration.layout)
        let chosenFoveation = configuration.isFoveationEnabled
        let layoutDesc = layouts.map { String(describing: $0) }.joined(separator: ",")
        let colorDesc = colorFormats.map { String(describing: $0.rawValue) }.joined(separator: ",")
        let depthDesc = depthFormats.map { String(describing: $0.rawValue) }.joined(separator: ",")
        Self.logger.info(
            "XrCompositorConfiguration chosen color=\(chosenColor) depth=\(chosenDepth) layout=\(chosenLayout) foveation=\(chosenFoveation) | supported layouts=[\(layoutDesc)] colors=[\(colorDesc)] depths=[\(depthDesc)]"
        )
    }
}

/// Dedicated 90 Hz stereo Metal render loop for `FlightDeckXR`:
/// - Pass 1: `maplibre_visionos_render_frame` composited with `safeVirtualOpacity` (`<= 0.85` XR, `1.0` VR Planning).
/// - Pass 2: `XrSsiMetalRenderer` (floating 3D `SSI` real clipped Earth slice + d-TPP + AA capsule overlays).
/// - Pass 3: `XrHwdMetalRenderer` (optical-infinity `Indicate` 2D HUD, `hwd3dStrokesEnu`, `-W-`,
///   runways/HITS, Panel-priority traffic, `PANEL_GLYPHS` labels, status cues).
final class XrCompositorRenderer: @unchecked Sendable {
    private static let logger = Logger(subsystem: "systems.sokoly.efb", category: "XrCompositor")
    private static let maxFramesInFlight = 2
    private static let requestOverscan: Float = 1.5
    private static let infiniteNearPlaneM: Float = 0.1

    private let layerRenderer: LayerRenderer
    private let controller: FlightDeckController
    private let bridge: XrCompositorBridge
    private let initialStyleJson: String
    private let device: MTLDevice
    private let recoveryQueue: MTLCommandQueue?
    private let arSession = ARKitSession()
    private let worldTracking = WorldTrackingProvider()
    private let handTracker = XrHandTracker()
    private let menuGate = XrMenuGateHolder()
    private let eyeTargets = XrEyeTargets()
    private let ssiEyeTargets = XrEyeTargets()
    private let framesInFlight = DispatchSemaphore(value: XrCompositorRenderer.maxFramesInFlight)
    private let hwdRenderer: XrHwdMetalRenderer?
    private let ssiRenderer: XrSsiMetalRenderer?

    private static let ssiRenderSize: (width: Int, height: Int) = (1024, 1024)

    private var map: OpaquePointer?
    private var mapSize: (width: Int, height: Int) = (0, 0)
    private var mapQueue: MTLCommandQueue?
    private var lastMapOpaque: Bool = false
    private var ssiMap: OpaquePointer?
    private var ssiMapSize: (width: Int, height: Int) = (0, 0)
    private var ssiMapQueue: MTLCommandQueue?
    private var ssiMapCreateFailed: Bool = false
    private let ssiSyncEvent: MTLSharedEvent?
    private var ssiSyncEventValue: UInt64 = 0
    private var lastStyleRevision: UInt64 = 0
    private var trackingGuard = XrTrackingGuard()
    private var lastResetSequence: UInt64 = 0
    private var lastDegradedReported: Bool = false
    private var lastSsiModeReported: XrSsiMode = .hidden
    private var lastSsiOrientationReported: XrSsiOrientationMode = .northUp
    private var lastFocusSent: (focused: Bool, gestureActive: Bool)?
    private var lastFocusSendTime: CFTimeInterval = -100.0
    private var lastHeadPublishTime: CFTimeInterval = -100.0
    private var lastBarrierSyncTime: CFTimeInterval = -100.0
    private var lastPlateRevision: UInt64 = UInt64.max
    private var lastFrameTime: CFTimeInterval = CACurrentMediaTime()
    private var ssiAnchorOriginWorld: SIMD3<Float>?
    private var skippedFrames: Int = 0
    private var mapCreateFailed: Bool = false
    private var didLogPass1Diag: Bool = false
    private let testHeadYawRad: Float?
    private let testHeadPitchRad: Float?

    init(
        layerRenderer: LayerRenderer,
        controller: FlightDeckController,
        bridge: XrCompositorBridge,
        initialStyleJson: String,
        glyphAtlas: InstrumentGlyphAtlas
    ) {
        self.layerRenderer = layerRenderer
        self.controller = controller
        self.bridge = bridge
        self.initialStyleJson = initialStyleJson
        self.device = layerRenderer.device
        self.recoveryQueue = layerRenderer.device.makeCommandQueue()
        self.ssiSyncEvent = layerRenderer.device.makeSharedEvent()
        self.lastResetSequence = bridge.trackingResetSequence
        self.lastStyleRevision = bridge.styleRevision
        self.testHeadYawRad = Self.parseTestAngleRad(named: "--test-head-yaw-deg")
        self.testHeadPitchRad = Self.parseTestAngleRad(named: "--test-head-pitch-deg")
        let colorFormat = layerRenderer.configuration.colorFormat
        let depthFormat = layerRenderer.configuration.depthFormat
        do {
            self.hwdRenderer = try XrHwdMetalRenderer(
                device: layerRenderer.device,
                glyphAtlas: glyphAtlas,
                colorFormat: colorFormat,
                depthFormat: depthFormat
            )
        } catch {
            Self.logger.error("Failed to initialize XrHwdMetalRenderer: \(error.localizedDescription)")
            self.hwdRenderer = nil
        }
        do {
            self.ssiRenderer = try XrSsiMetalRenderer(
                device: layerRenderer.device,
                colorFormat: colorFormat,
                depthFormat: depthFormat
            )
        } catch {
            Self.logger.error("Failed to initialize XrSsiMetalRenderer: \(error.localizedDescription)")
            self.ssiRenderer = nil
        }
    }

    /// Builds the handler that routes an empty-space double-tap to the in-flight controls request.
    ///
    /// Built outside the main actor on purpose: the handler touches no main-actor state directly,
    /// so it must not be inferred as main-actor-isolated and checked on whichever thread calls it.
    private func makeSpatialEventHandler() -> (SpatialEventCollection) -> Void {
        { [weak bridge, weak menuGate] events in
            guard let bridge, let menuGate else { return }
            let now = CACurrentMediaTime()
            for event in events where event.phase == .ended {
                guard let ray = event.selectionRay else { continue }
                let origin = SIMD3<Float>(Float(ray.origin.x), Float(ray.origin.y), Float(ray.origin.z))
                let dirRaw = SIMD3<Float>(Float(ray.direction.x), Float(ray.direction.y), Float(ray.direction.z))
                let len = simd_length(dirRaw)
                guard len > 1e-5 else { continue }
                let dir = dirRaw / len
                if menuGate.handleSpatialTap(rayOrigin: origin, rayDir: dir, nowTime: now) {
                    Task { @MainActor in
                        bridge.controlsRequest &+= 1
                    }
                    break
                }
            }
        }
    }

    func start() {
        // An empty-space double-tap away from the SSI (outside VR Planning) asks for the in-flight
        // controls; it never dismisses XR, and single taps / SSI hand gestures do nothing here.
        bridge.noteImmersiveSpaceOpened()
        // `start()` runs inside the `CompositorLayer` closure on the main thread, the same context
        // in which `FlightDeckXRApp` already reads main-actor state before calling it.
        let spatialEventHandler = makeSpatialEventHandler()
        MainActor.assumeIsolated { layerRenderer.onSpatialEvent = spatialEventHandler }
        Task {
            var providers: [any DataProvider] = []
            if WorldTrackingProvider.isSupported {
                providers.append(worldTracking)
            }
            if let hand = handTracker.provider,
               Bundle.main.object(forInfoDictionaryKey: "NSHandsTrackingUsageDescription") != nil {
                providers.append(hand)
            }
            guard !providers.isEmpty else { return }
            do {
                try await arSession.run(providers)
            } catch {
                if WorldTrackingProvider.isSupported {
                    try? await arSession.run([worldTracking])
                }
                Self.logger.error("ARKit session warning: \(error.localizedDescription)")
            }
        }
        let thread = Thread { [self] in renderLoop() }
        thread.name = "sokoly.xr.compositor"
        thread.qualityOfService = .userInteractive
        thread.start()
    }

    private func renderLoop() {
        defer {
            arSession.stop()
            // Single source of truth for "the immersive space is gone", whatever dismissed it.
            bridge.noteImmersiveSpaceClosed()
        }
        var lastState = layerRenderer.state
        while true {
            let state = layerRenderer.state
            if state != lastState {
                Self.logger.info("LayerRenderer state \(String(describing: lastState)) -> \(String(describing: state))")
                lastState = state
            }
            switch state {
            case .invalidated:
                if let map {
                    XrParkedMapStore.shared.park(map: map, width: mapSize.width, height: mapSize.height, isSsi: false)
                    maplibre_visionos_note("FlightDeckXR layer invalidated: primary map parked")
                }
                if let ssiMap {
                    XrParkedMapStore.shared.park(map: ssiMap, width: ssiMapSize.width, height: ssiMapSize.height, isSsi: true)
                    maplibre_visionos_note("FlightDeckXR layer invalidated: SSI map parked")
                }
                self.map = nil
                self.mapQueue = nil
                self.ssiMap = nil
                self.ssiMapQueue = nil
                return
            case .paused:
                layerRenderer.waitUntilRunning()
            default:
                autoreleasepool {
                    renderFrame()
                }
            }
        }
    }

    private func activeStyleJson() -> String {
        bridge.readStyleJson() ?? initialStyleJson
    }

    private func ensureMap(width: Int, height: Int) -> OpaquePointer? {
        if let map { return map }
        if mapCreateFailed { return nil }

        if let taken = XrParkedMapStore.shared.take(width: width, height: height, isSsi: false) {
            self.map = taken
            self.mapSize = (width, height)
            if let raw = maplibre_visionos_command_queue(taken) {
                self.mapQueue = Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue() as? MTLCommandQueue
            }
            maplibre_visionos_note("FlightDeckXR reused parked primary map")
            return taken
        }

        let cacheDir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)
            .first?.appendingPathComponent("maplibre-xr-tiles").path
        if let cacheDir {
            try? FileManager.default.createDirectory(atPath: cacheDir, withIntermediateDirectories: true)
        }
        let created = maplibre_visionos_create(activeStyleJson(), UInt32(width), UInt32(height), cacheDir)
        guard let created else {
            mapCreateFailed = true
            Self.logger.error("maplibre_visionos_create returned nil; continuing with Pass 2/3 only")
            return nil
        }
        Self.registerAirspacePatterns(on: created)
        XrCdtiSpriteAdapter.register(on: created)
        maplibre_visionos_set_opaque_environment(created, false)
        lastMapOpaque = false
        self.map = created
        self.mapSize = (width, height)
        if let raw = maplibre_visionos_command_queue(created) {
            self.mapQueue = Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue() as? MTLCommandQueue
        }
        return created
    }

    private func ensureSsiMap(width: Int, height: Int) -> OpaquePointer? {
        if let ssiMap { return ssiMap }
        if ssiMapCreateFailed { return nil }

        if let taken = XrParkedMapStore.shared.take(width: width, height: height, isSsi: true) {
            self.ssiMap = taken
            self.ssiMapSize = (width, height)
            if let raw = maplibre_visionos_command_queue(taken) {
                self.ssiMapQueue = Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue() as? MTLCommandQueue
            }
            maplibre_visionos_note("FlightDeckXR reused parked SSI map")
            return taken
        }

        let cacheDir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)
            .first?.appendingPathComponent("maplibre-xr-ssi-tiles").path
        if let cacheDir {
            try? FileManager.default.createDirectory(atPath: cacheDir, withIntermediateDirectories: true)
        }
        let created = maplibre_visionos_create(activeStyleJson(), UInt32(width), UInt32(height), cacheDir)
        guard let created else {
            ssiMapCreateFailed = true
            Self.logger.error("SSI maplibre_visionos_create returned nil; using procedural globe fallback")
            return nil
        }
        maplibre_visionos_set_pixel_ratio(created, 2.0)
        Self.registerAirspacePatterns(on: created)
        XrCdtiSpriteAdapter.register(on: created)
        maplibre_visionos_set_opaque_environment(created, false)
        self.ssiMap = created
        self.ssiMapSize = (width, height)
        if let raw = maplibre_visionos_command_queue(created) {
            self.ssiMapQueue = Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue() as? MTLCommandQueue
        }
        return created
    }

    private static func registerAirspacePatterns(on map: OpaquePointer) {
        for pattern in FlightDeckAeroStyleLayers.airspacePatterns() {
            pattern.name.withCString { nameCStr in
                pattern.rgba.withUnsafeBytes { raw in
                    if let base = raw.bindMemory(to: UInt8.self).baseAddress {
                        _ = maplibre_visionos_add_image(
                            map,
                            nameCStr,
                            UInt32(pattern.width),
                            UInt32(pattern.height),
                            base,
                            pattern.pixelRatio,
                            pattern.sdf
                        )
                    }
                }
            }
        }
    }

    private func renderFrame() {
        guard let compositorFrame = layerRenderer.queryNextFrame() else {
            skippedFrames &+= 1
            return
        }
        framesInFlight.wait()
        var completionOwnsPermit = false
        defer {
            if !completionOwnsPermit {
                framesInFlight.signal()
            }
        }

        compositorFrame.startUpdate()
        compositorFrame.endUpdate()
        guard let timing = compositorFrame.predictTiming() else { return }
        LayerRenderer.Clock().wait(until: timing.optimalInputTime)

        let nowMedia = CACurrentMediaTime()
        let deltaTime = Float(min(max(nowMedia - lastFrameTime, 0.0), 0.1))
        lastFrameTime = nowMedia

        compositorFrame.startSubmission()
        guard let drawable = compositorFrame.queryDrawable() else {
            // Do NOT call endSubmission() when queryDrawable() returns nil.
            return
        }

        // Bug #2 fix: enforce infinite reversed-Z depth range BEFORE computeProjection(viewIndex:).
        drawable.depthRange = SIMD2<Float>(.infinity, Self.infiniteNearPlaneM)

        let presentationSec = Self.seconds(
            LayerRenderer.Clock.Instant.epoch.duration(to: drawable.frameTiming.presentationTime)
        )
        let deviceAnchor = (worldTracking.state == .running)
            ? worldTracking.queryDeviceAnchor(atTimestamp: presentationSec)
            : nil
        drawable.deviceAnchor = deviceAnchor

        let rawHeadMatrix = deviceAnchor?.originFromAnchorTransform ?? matrix_identity_float4x4
        // Optional simulator test pitch override: tilts the camera itself (Pass 1/2/3) so we can
        // inspect overhead / above-horizon airspace rendering directly.
        let headMatrix: simd_float4x4 = {
            guard let pitchRad = testHeadPitchRad else { return rawHeadMatrix }
            return rawHeadMatrix * simd_float4x4(simd_quatf(angle: pitchRad, axis: SIMD3<Float>(1, 0, 0)))
        }()
        let headOrigin = SIMD3<Float>(headMatrix.columns.3.x, headMatrix.columns.3.y, headMatrix.columns.3.z)
        let headRot3x3 = simd_float3x3(columns: (
            simd_normalize(SIMD3<Float>(headMatrix.columns.0.x, headMatrix.columns.0.y, headMatrix.columns.0.z)),
            simd_normalize(SIMD3<Float>(headMatrix.columns.1.x, headMatrix.columns.1.y, headMatrix.columns.1.z)),
            simd_normalize(SIMD3<Float>(headMatrix.columns.2.x, headMatrix.columns.2.y, headMatrix.columns.2.z))
        ))
        let headInv3x3 = simd_transpose(headRot3x3)
        let headForwardWorld = simd_normalize(-headRot3x3.columns.2)

        let resetSeq = bridge.trackingResetSequence
        if resetSeq != lastResetSequence {
            lastResetSequence = resetSeq
            trackingGuard.reset(seedTransform: deviceAnchor?.originFromAnchorTransform)
            ssiAnchorOriginWorld = headOrigin
        }
        let isTracked = deviceAnchor?.isTracked ?? false
        trackingGuard.update(isTracked: isTracked, originFromHead: deviceAnchor?.originFromAnchorTransform)
        let trackingDegraded = trackingGuard.isTrackingDegraded
        if trackingDegraded != lastDegradedReported {
            lastDegradedReported = trackingDegraded
            let reason = trackingGuard.statusReason
            Task { @MainActor [weak bridge] in
                bridge?.isTrackingDegraded = trackingDegraded
                bridge?.trackingAlertMessage = reason
            }
        }
        if isTracked && ssiAnchorOriginWorld == nil {
            ssiAnchorOriginWorld = headOrigin
        }

        if let anchor = deviceAnchor, (nowMedia - lastHeadPublishTime) >= 0.08 {
            lastHeadPublishTime = nowMedia
            let m = anchor.originFromAnchorTransform
            Task { @MainActor [weak controller] in
                controller?.rawHeadTransform = m
            }
        }

        let snapshot = controller.latestXrRenderSnapshot()
        let qBoresight = Self.normalizedQuat(snapshot?.cockpitBoresightQuat ?? simd_quatf(ix: 0, iy: 0, iz: 0, r: 1))
        let xrFrameMode = snapshot?.xrReferenceFrameMode ?? .cabinWindshield
        let crownTurn = snapshot?.crownTurn ?? 0.16

        let baseHeadPose = Self.cabinRelativeHeadPose(originFromHead: headMatrix, qBoresight: qBoresight)
        let headPose = testHeadYawRad.map {
            PilotHeadPose(yawRad: baseHeadPose.yawRad + $0, pitchRad: baseHeadPose.pitchRad, rollRad: baseHeadPose.rollRad)
        } ?? baseHeadPose
        let nowMs = UInt64(max(nowMedia * 1000.0, 0))
        let flightFrame = controller.stepXrFrame(nowMs: nowMs, headPose: headPose) ?? snapshot?.frame

        // Step pure-Rust SSI engine (M2/M3).
        let ssiFrame = controller.stepAndFetchSsiFrame(dtSec: deltaTime, nowMs: nowMs)
        let ssiMode = ssiFrame?.mode ?? .hidden
        let ssiOpaque = ssiFrame?.opaqueEnvironment ?? false
        if ssiMode != lastSsiModeReported {
            lastSsiModeReported = ssiMode
            Task { @MainActor [weak bridge] in
                bridge?.currentSsiMode = ssiMode
            }
        }
        if let ssiOrientationMode = ssiFrame?.orientationMode, ssiOrientationMode != lastSsiOrientationReported {
            lastSsiOrientationReported = ssiOrientationMode
            Task { @MainActor [weak bridge] in
                bridge?.ssiOrientationMode = ssiOrientationMode
            }
        }

        let hwdConfig = bridge.readHwdConfig()
        let ssiOffset: SIMD3<Float> = {
            guard let ssiFrame, ssiFrame.anchorOffsetCabinM.count >= 3 else {
                return hwdConfig.ssiAnchorOffsetCabinM()
            }
            return SIMD3<Float>(
                ssiFrame.anchorOffsetCabinM[0],
                ssiFrame.anchorOffsetCabinM[1],
                ssiFrame.anchorOffsetCabinM[2]
            )
        }()
        // Cabin-fixed SSI: BOTH position AND surface normal lock strictly to the cabin design-eye
        // (`ssiAnchorOriginWorld`, `qBoresight`) — head rotation or tilt NEVER moves or tilts SSI.
        let cabinOriginWorld = ssiAnchorOriginWorld ?? headOrigin
        let cabinUpWorld = simd_normalize(qBoresight.act(SIMD3<Float>(0, 1, 0)))
        let ssiCenterWorld = cabinOriginWorld + qBoresight.act(ssiOffset)
        let ssiRadius = ssiFrame?.physicalRadiusM ?? hwdConfig.ssiRadiusM
        let qSsiFaceUnrotated = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOriginWorld,
            ssiCenterWorld: ssiCenterWorld,
            cabinUpWorld: cabinUpWorld,
            bearingDeg: 0.0
        )
        let ssiOrientation: simd_quatf = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOriginWorld,
            ssiCenterWorld: ssiCenterWorld,
            cabinUpWorld: cabinUpWorld,
            bearingDeg: ssiFrame?.effectiveMapBearingDeg ?? 0.0,
            tiltDeg: ssiFrame?.manualTiltOffsetDeg ?? 0.0
        )
        let edgeFadeActive = (ssiMode == .floatingGlobe) && (ssiFrame?.edgeFadeActive ?? true)

        menuGate.updateContext(
            headMatrix: headMatrix,
            ssiCenterWorld: ssiCenterWorld,
            ssiRadiusM: ssiRadius,
            ssiMode: ssiMode
        )

        if nowMedia - lastBarrierSyncTime >= 0.25,
           let barrier = controller.airspaceBarrierGlobalState() {
            lastBarrierSyncTime = nowMedia
            let entries = barrier.mapLibreGlobalStateEntries
            for mapPtr in [map, ssiMap].compactMap({ $0 }) {
                for (k, v) in entries {
                    k.withCString { _ = maplibre_visionos_set_global_state_number(mapPtr, $0, v) }
                }
            }
        }

        // Fix #4: compute exact VrPlanning camera placement strictly from SSI center/zoom/orbit.
        let vrPlacement: XrVrPlanningPlacement? = {
            guard let ssiFrame, (ssiMode == .vrPlanning || ssiOpaque) else { return nil }
            return XrVrPlanningCamera.compute(headOrigin: headOrigin, qBoresight: qBoresight, ssiFrame: ssiFrame)
        }()

        if let ssiFrame, ssiFrame.mode != .hidden && !trackingDegraded {
            handleHandGestures(
                nowTime: nowMedia,
                ssiFrame: ssiFrame,
                ssiCenterWorld: ssiCenterWorld,
                ssiOrientation: ssiOrientation,
                qSsiFaceUnrotated: qSsiFaceUnrotated,
                headOrigin: headOrigin,
                headForwardWorld: headForwardWorld,
                vrPlacement: vrPlacement
            )
        }

        let plateRev = bridge.plateImageRevision
        if plateRev != lastPlateRevision, let ssiRenderer {
            lastPlateRevision = plateRev
            ssiRenderer.updatePinnedPlateImage(bridge.readPinnedPlateImage())
        }

        let qArkitFromScene = Self.computeWorldFromSceneQuat(
            ownship: flightFrame?.ownship,
            xrFrameMode: xrFrameMode,
            qBoresight: qBoresight
        )

        // Outside-world side of the cut: one directive decides how much synthetic imagery is drawn.
        let outsideWorld = bridge.readOutsideWorldDirective()
        let safeVirtualOpacity: Float = ssiOpaque
            ? 1.0
            : outsideWorld.syntheticVisionOpacity(crownTurn: crownTurn)

        let firstTex = drawable.colorTextures[0]
        let firstViewport = drawable.views.first?.textureMap.viewport
        let mapWidth = max(Int(firstViewport?.width ?? Double(firstTex.width)), 1)
        let mapHeight = max(Int(firstViewport?.height ?? Double(firstTex.height)), 1)
        let wantsTerrainPass1 = !trackingDegraded
            && (safeVirtualOpacity > 0.01 || ssiOpaque)
            && (vrPlacement != nil || (flightFrame?.ownship.gnssValid == true && flightFrame?.ownship.latitudeDeg?.isFinite == true))
        let wantsSsiGlobePass2 = ssiMode == .floatingGlobe
            && !ssiOpaque
            && ssiFrame != nil

        // Recreate map instances if style/terrain DEM packs updated after launch so TerrainPlugin registers.
        let styleRev = bridge.styleRevision
        if styleRev != lastStyleRevision {
            lastStyleRevision = styleRev
            if let old = map {
                maplibre_visionos_destroy(old)
                map = nil
                mapQueue = nil
                mapCreateFailed = false
            }
            if let oldSsi = ssiMap {
                maplibre_visionos_destroy(oldSsi)
                ssiMap = nil
                ssiMapQueue = nil
                ssiMapCreateFailed = false
            }
            eyeTargets.invalidatePresented()
            ssiEyeTargets.invalidatePresented()
        }

        let activeMap = wantsTerrainPass1 ? ensureMap(width: mapWidth, height: mapHeight) : nil
        let activeSsiMap = wantsSsiGlobePass2
            ? ensureSsiMap(width: Self.ssiRenderSize.width, height: Self.ssiRenderSize.height)
            : nil
        let needsMapLibre = (activeMap != nil) || (activeSsiMap != nil)
        guard let queue = (needsMapLibre ? (mapQueue ?? ssiMapQueue) : nil) ?? mapQueue ?? ssiMapQueue ?? recoveryQueue,
              let commandBuffer = queue.makeCommandBuffer()
        else {
            return
        }
        commandBuffer.addCompletedHandler { [framesInFlight] _ in
            framesInFlight.signal()
        }
        completionOwnsPermit = true

        // Pass 1: MapLibre VisionOS Stereo Terrain/Airspace (Fix #4: VrPlanning camera when opaque).
        var renderedPass1 = false
        if wantsTerrainPass1, let activeMap {
            if ssiOpaque != lastMapOpaque {
                maplibre_visionos_set_opaque_environment(activeMap, ssiOpaque)
                lastMapOpaque = ssiOpaque
            }
            maplibre_visionos_set_available_memory(activeMap, UInt64(os_proc_available_memory()))
            let anchorLat: Double
            let anchorLon: Double
            let anchorAltM: Double
            let worldFromScene: simd_float4x4
            let symbolUpWorld: SIMD3<Float>?
            if let vrPlacement {
                anchorLat = vrPlacement.anchorLatDeg
                anchorLon = vrPlacement.anchorLonDeg
                anchorAltM = vrPlacement.anchorAltM
                worldFromScene = vrPlacement.worldFromSceneEnu
                symbolUpWorld = cabinUpWorld
            } else {
                anchorLat = flightFrame?.ownship.latitudeDeg ?? 0.0
                anchorLon = flightFrame?.ownship.longitudeDeg ?? 0.0
                anchorAltM = flightFrame?.ownship.cameraHeightM ?? 0.0
                var translate = matrix_identity_float4x4
                translate.columns.3 = SIMD4<Float>(headOrigin.x, headOrigin.y, headOrigin.z, 1.0)
                worldFromScene = translate * simd_float4x4(qArkitFromScene) * XrVrPlanningCamera.sceneFromEnuMatrix
                symbolUpWorld = nil
            }
            renderedPass1 = encodeMapLibrePass(
                map: activeMap,
                targets: eyeTargets,
                drawable: drawable,
                headMatrix: headMatrix,
                worldFromScene: worldFromScene,
                symbolUpWorld: symbolUpWorld,
                anchorLat: anchorLat,
                anchorLon: anchorLon,
                anchorAltM: anchorAltM,
                presentationSec: presentationSec
            )
            if renderedPass1 {
                eyeTargets.publish()
            }
        }

        // Bug #3 fix: composite Pass 1 color with premultiplied alpha scaled by `safeVirtualOpacity`.
        if wantsTerrainPass1 && (renderedPass1 || eyeTargets.hasPresentedFrame) {
            eyeTargets.copy(
                to: drawable,
                commandBuffer: commandBuffer,
                device: device,
                colorFormat: layerRenderer.configuration.colorFormat,
                depthFormat: layerRenderer.configuration.depthFormat,
                safeVirtualOpacity: safeVirtualOpacity,
                opaqueClear: ssiOpaque
            )
        } else {
            eyeTargets.invalidatePresented()
            eyeTargets.clear(drawable, commandBuffer: commandBuffer, opaque: ssiOpaque)
        }

        // Compute continuous zero-jump Pass 2 globe placement once per frame so MapLibre and
        // Metal overlays/d-TPP plates share the exact same scale & surfaceOffsetM.
        var renderedSsiGlobe = false
        var ssiSubfrustums: [XrSsiSubfrustum] = []
        let ssiGlobePlacement: XrSsiGlobePlacement? = {
            guard ssiMode == .floatingGlobe, !ssiOpaque, let ssiFrame else { return nil }
            return XrSsiSubfrustumBuilder.ssiGlobePlacement(
                ssiCenterWorld: ssiCenterWorld,
                qSsiWorld: ssiOrientation,
                sphereRadiusM: ssiRadius,
                zoomScaleMPerM: ssiFrame.zoomScaleMPerM
            )
        }()
        if wantsSsiGlobePass2, let activeSsiMap, let ssiFrame, let placement = ssiGlobePlacement {
            maplibre_visionos_set_available_memory(activeSsiMap, UInt64(os_proc_available_memory()))

            ssiSubfrustums.reserveCapacity(drawable.views.count)
            for view in drawable.views {
                let worldFromEye = headMatrix * view.transform
                if let sub = XrSsiSubfrustumBuilder.compute(
                    worldFromEye: worldFromEye,
                    sphereCenterWorld: ssiCenterWorld,
                    sphereRadiusM: ssiRadius,
                    paddingFactor: 1.08
                ) {
                    ssiSubfrustums.append(sub)
                }
            }

            if ssiSubfrustums.count == drawable.views.count {
                renderedSsiGlobe = encodeMapLibrePass(
                    map: activeSsiMap,
                    targets: ssiEyeTargets,
                    drawable: drawable,
                    headMatrix: headMatrix,
                    worldFromScene: placement.worldFromSceneEnu,
                    // The top of the globe's face before a hand twists or tips it.
                    symbolUpWorld: qSsiFaceUnrotated.act(SIMD3<Float>(0, 0, -1)),
                    anchorLat: ssiFrame.centerLatDeg,
                    anchorLon: ssiFrame.centerLonDeg,
                    anchorAltM: ssiFrame.centerAltM,
                    presentationSec: presentationSec,
                    fixedTargetSize: Self.ssiRenderSize,
                    subfrustums: ssiSubfrustums
                )
            }
            if renderedSsiGlobe {
                ssiEyeTargets.publish()
                if let ssiSyncEvent, let ssiMapQueue, ssiMapQueue !== queue,
                   let fence = ssiMapQueue.makeCommandBuffer() {
                    ssiSyncEventValue &+= 1
                    fence.encodeSignalEvent(ssiSyncEvent, value: ssiSyncEventValue)
                    fence.commit()
                    commandBuffer.encodeWaitForEvent(ssiSyncEvent, value: ssiSyncEventValue)
                }
            }
        } else {
            ssiEyeTargets.invalidatePresented()
        }

        // Pass 2: Floating 3D SSI (cabin-relative; remains usable even while tracking recovers).
        if let ssiRenderer, let ssiFrame, ssiFrame.mode != .hidden && (!trackingDegraded || ssiMode == .floatingGlobe) {
            ssiRenderer.beginFrame()
            for index in drawable.views.indices {
                let globeColor = ssiEyeTargets.publishedColorTexture(index: index)
                let globeDepth = ssiEyeTargets.publishedDepthTexture(index: index)
                let sub = (index < ssiSubfrustums.count) ? ssiSubfrustums[index] : nil
                ssiRenderer.encodeEye(
                    index: index,
                    drawable: drawable,
                    headMatrix: headMatrix,
                    ssiCenterWorld: ssiCenterWorld,
                    qArkitFromCabin: qBoresight,
                    frame: ssiFrame,
                    globeColorTexture: globeColor,
                    globeDepthTexture: globeDepth,
                    globeSubfrustum: sub,
                    globePlacement: ssiGlobePlacement,
                    ssiOrientation: ssiOrientation,
                    edgeFadeActive: edgeFadeActive,
                    vrWorldFromSceneEnu: vrPlacement?.worldFromSceneEnu,
                    commandBuffer: commandBuffer
                )
            }
        }

        // Pass 3: Stereo Metal HWD + Conformal 3D Lines + PANEL_GLYPHS labels.
        if let hwdRenderer {
            let hasAttitude = (flightFrame?.ownship.pitchDeg?.isFinite == true)
                && (flightFrame?.ownship.rollDeg?.isFinite == true)
            let compact = hasAttitude && (flightFrame?.instruments.hwdCompactMode ?? false)
            hwdRenderer.advanceFrame(deltaTime: deltaTime, compactMode: compact)

            let statusTuple = Self.resolveStatusCaption(
                trackingDegraded: trackingDegraded,
                trackingReason: trackingGuard.statusReason,
                ssiMode: ssiMode,
                snapshot: snapshot,
                frame: flightFrame,
                outsideWorld: outsideWorld,
                crownTurn: crownTurn
            )
            hwdRenderer.prepareHud(
                sceneBytes: ssiMode == .vrPlanning ? [] : (flightFrame?.instruments.hwdOverlayScene ?? []),
                compactMode: compact,
                statusCaption: statusTuple.text,
                showStatusAlertStyle: statusTuple.isAlert,
                nowTime: nowMedia
            )

            let limits = XrHwdMetalRenderer.SymbologyLimits(
                airspaceMainMaxRangeNm: hwdConfig.airspaceMainMaxRangeNm,
                airspaceMainMaxVerticalFt: hwdConfig.airspaceMainMaxVerticalFt,
                trafficMainMaxRangeNm: hwdConfig.trafficMainMaxRangeNm,
                trafficMainMaxVerticalFt: hwdConfig.trafficMainMaxVerticalFt,
                trafficMainMaxCount: hwdConfig.trafficMainMaxCount,
                runwayMaxCount: hwdConfig.runwayMaxCount,
                offAxisCueMinThreat: Int(hwdConfig.offAxisCueMinThreat),
                offAxisCueRingNdcRadius: hwdConfig.offAxisCueRingNdcRadius,
                offAxisCueSizePx: hwdConfig.offAxisCueSizePx,
                offAxisCueMaxCount: hwdConfig.offAxisCueMaxCount
            )
            let options = bridge.readSymbologyOptions()
            for index in drawable.views.indices {
                let mapInfo = drawable.views[index].textureMap
                let pass = MTLRenderPassDescriptor()
                pass.colorAttachments[0].texture = drawable.colorTextures[mapInfo.textureIndex]
                pass.colorAttachments[0].slice = mapInfo.sliceIndex
                pass.colorAttachments[0].loadAction = .load
                pass.colorAttachments[0].storeAction = .store
                if mapInfo.textureIndex < drawable.depthTextures.count {
                    pass.depthAttachment.texture = drawable.depthTextures[mapInfo.textureIndex]
                    pass.depthAttachment.slice = mapInfo.sliceIndex
                    pass.depthAttachment.loadAction = .load
                    pass.depthAttachment.storeAction = .store
                }
                guard let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: pass) else { continue }
                encoder.label = "XR Pass3 HWD Eye \(index)"
                hwdRenderer.encodeEye(
                    index: index,
                    drawable: drawable,
                    headFromOriginMatrix: headMatrix,
                    headInv3x3: headInv3x3,
                    qArkitFromCabin: qBoresight,
                    qArkitFromScene: qArkitFromScene,
                    frame: ssiMode == .vrPlanning ? nil : flightFrame,
                    trackingDegraded: trackingDegraded,
                    designatedTrackId: snapshot?.designatedTrackId,
                    showCoAltitudeStems: options.stems,
                    showOffAxisCues: options.offAxis,
                    declutterMode: options.declutter,
                    pass1MapActive: wantsTerrainPass1 && (renderedPass1 || eyeTargets.hasPresentedFrame),
                    limits: limits,
                    encoder: encoder
                )
                encoder.endEncoding()
            }
        }

        drawable.encodePresent(commandBuffer: commandBuffer)
        commandBuffer.commit()
        compositorFrame.endSubmission()
    }

    private func handleHandGestures(
        nowTime: CFTimeInterval,
        ssiFrame: XrSsiRenderFrame,
        ssiCenterWorld: SIMD3<Float>,
        ssiOrientation: simd_quatf,
        qSsiFaceUnrotated: simd_quatf,
        headOrigin: SIMD3<Float>,
        headForwardWorld: SIMD3<Float>,
        vrPlacement: XrVrPlanningPlacement?
    ) {
        let isVr = (ssiFrame.mode == .vrPlanning)
        let (events, hasActiveHand) = handTracker.poll(
            nowTime: nowTime,
            ssiCenterWorld: ssiCenterWorld,
            ssiRadiusM: ssiFrame.physicalRadiusM,
            ssiOrientation: ssiOrientation,
            qSsiFaceUnrotated: qSsiFaceUnrotated,
            isVrPlanning: isVr,
            metersPerWorldMeter: ssiFrame.zoomScaleMPerM,
            headForwardWorld: headForwardWorld,
            headPositionWorld: headOrigin
        )
        if hasActiveHand || !events.isEmpty {
            menuGate.noteHandInteraction(nowTime: nowTime)
        }
        // Dispatch gesture events (especially `.endRotateGesture` / `.endTiltGesture`) BEFORE updating
        // `setInteractionFocus(..., gestureActive: false)` so Rust evaluates unlock state
        // before clearing the active-gesture state on release frames.
        for ev in events {
            switch ev {
            case let .twoHandRotate(dYaw):
                _ = controller.applySsiIntent(.twoHandRotate(deltaYawDeg: dYaw))
            case .endRotateGesture:
                _ = controller.applySsiIntent(.endRotateGesture)
            case let .twoHandTilt(dTilt):
                _ = controller.applySsiIntent(.twoHandTilt(deltaTiltDeg: dTilt))
            case .endTiltGesture:
                _ = controller.applySsiIntent(.endTiltGesture)
            case let .pinchZoom(factor):
                _ = controller.applySsiIntent(.pinchZoom(factor: Double(factor)))
            case let .panGeo(dEast, dNorth):
                _ = controller.applySsiIntent(.panGeo(deltaEastM: Double(dEast), deltaNorthM: Double(dNorth)))
            case .toggleVrPlanning:
                _ = controller.applySsiIntent(.toggleVrPlanning)
            case let .tapWorld(rayOrigin, rayDir):
                // Fix #4: 1:1 ground raycast bound directly to the active VrPlanning placement matrix.
                guard isVr, let vrPlacement else { continue }
                if let hit = XrVrPlanningCamera.raycastGroundLatLon(
                    rayOriginWorld: rayOrigin,
                    rayDirWorld: rayDir,
                    placement: vrPlacement
                ) {
                    Task { @MainActor [weak controller] in
                        _ = controller?.applyVrPlanningWaypointEdit(latDeg: hit.latDeg, lonDeg: hit.lonDeg)
                    }
                }
            }
        }
        let toSsi = ssiCenterWorld - headOrigin
        let toSsiLen = simd_length(toSsi)
        let gazeFocused = (toSsiLen > 1e-4) && (simd_dot(headForwardWorld, toSsi / toSsiLen) >= cosf(22.0 * .pi / 180.0))
        let focusState = (focused: gazeFocused, gestureActive: hasActiveHand)
        let focusChanged = (lastFocusSent?.focused != focusState.focused) || (lastFocusSent?.gestureActive != focusState.gestureActive)
        if focusChanged || (nowTime - lastFocusSendTime) >= 0.12 {
            lastFocusSent = focusState
            lastFocusSendTime = nowTime
            _ = controller.applySsiIntent(.setInteractionFocus(focused: focusState.focused, gestureActive: focusState.gestureActive))
        }
    }

    /// Draws `map` for every eye. Its words stand up to `symbolUpWorld`, a direction in the
    /// ARKit world for a map that is an object there, or to the ground where the eye looks
    /// (`nil`) for a viewer inside the full-size world.
    private func encodeMapLibrePass(
        map: OpaquePointer,
        targets: XrEyeTargets,
        drawable: LayerRenderer.Drawable,
        headMatrix: simd_float4x4,
        worldFromScene: simd_float4x4,
        symbolUpWorld: SIMD3<Float>?,
        anchorLat: Double,
        anchorLon: Double,
        anchorAltM: Double,
        presentationSec: TimeInterval,
        fixedTargetSize: (width: Int, height: Int)? = nil,
        subfrustums: [XrSsiSubfrustum]? = nil
    ) -> Bool {
        guard let colors = targets.colors(for: drawable, device: device, fixedSize: fixedTargetSize) else { return false }
        let depths = targets.depths()
        var sceneMatrix = worldFromScene
        let symbolUp = symbolUpWorld ?? .zero

        let depthRange = drawable.depthRange
        let defaultNear = depthRange.y
        let defaultFar = (depthRange.x.isFinite && depthRange.x > defaultNear) ? depthRange.x : Float.infinity

        var matrices: [Float] = []
        var tangents: [Float] = []
        matrices.reserveCapacity(drawable.views.count * 16)
        tangents.reserveCapacity(drawable.views.count * 4)

        for (index, view) in drawable.views.enumerated() {
            if let subfrustums, index < subfrustums.count {
                let sub = subfrustums[index]
                let m = sub.worldFromSubEye
                for col in [m.columns.0, m.columns.1, m.columns.2, m.columns.3] {
                    matrices.append(contentsOf: [col.x, col.y, col.z, col.w])
                }
                let t = sub.subTangents
                tangents.append(contentsOf: [t.x, t.y, t.z, t.w])
            } else {
                let worldFromEye = headMatrix * view.transform
                for col in [worldFromEye.columns.0, worldFromEye.columns.1, worldFromEye.columns.2, worldFromEye.columns.3] {
                    matrices.append(contentsOf: [col.x, col.y, col.z, col.w])
                }
                let proj = drawable.computeProjection(viewIndex: index)
                let tL = (1 - proj.columns.2.x) / proj.columns.0.x
                let tR = (1 + proj.columns.2.x) / proj.columns.0.x
                let tT = (1 + proj.columns.2.y) / proj.columns.1.y
                let tB = (1 - proj.columns.2.y) / proj.columns.1.y
                tangents.append(contentsOf: [tL, tR, tT, tB])
                if !didLogPass1Diag && fixedTargetSize == nil && index == 0 {
                    didLogPass1Diag = true
                    let vp = view.textureMap.viewport
                    Self.logger.info(
                        "Pass1Diag vp=(\(Int(vp.originX)),\(Int(vp.originY)),\(Int(vp.width))x\(Int(vp.height))) tex=\(colors[index].width)x\(colors[index].height) tan=[\(tL),\(tR),\(tT),\(tB)] projC2=(\(proj.columns.2.x),\(proj.columns.2.y)) near=\(defaultNear) far=\(defaultFar) altM=\(anchorAltM)"
                    )
                }
            }
        }

        let result: UnsafeRawPointer? = withUnsafePointer(to: &sceneMatrix) { scenePtr in
            scenePtr.withMemoryRebound(to: Float.self, capacity: 16) { sceneFloats in
                matrices.withUnsafeBufferPointer { matBuf in
                    tangents.withUnsafeBufferPointer { tanBuf in
                        guard let matBase = matBuf.baseAddress, let tanBase = tanBuf.baseAddress else { return nil }
                        var placement = MaplibreVisionOSPlacement(
                            anchor_latitude: anchorLat,
                            anchor_longitude: anchorLon,
                            anchor_altitude_meters: anchorAltM,
                            world_from_scene: sceneFloats,
                            symbol_up: symbolUpWorld == nil
                                ? MAPLIBRE_VISIONOS_SYMBOL_UP_GROUND
                                : MAPLIBRE_VISIONOS_SYMBOL_UP_TOWARD,
                            symbol_up_direction: (symbolUp.x, symbolUp.y, symbolUp.z)
                        )
                        var eyes = drawable.views.indices.map { index -> MaplibreVisionOSEye in
                            let colorTex = colors[index]
                            let depthTex = depths[index]
                            let sub = (subfrustums.flatMap { index < $0.count ? $0[index] : nil })
                            let eyeNear = sub?.near ?? defaultNear
                            let eyeFar = sub?.far ?? defaultFar
                            return MaplibreVisionOSEye(
                                world_from_eye: matBase + 16 * index,
                                tangents: tanBase + 4 * index,
                                near: eyeNear,
                                far: eyeFar,
                                color_texture: UnsafeRawPointer(Unmanaged.passUnretained(colorTex as AnyObject).toOpaque()),
                                depth_texture: depthTex.map { UnsafeRawPointer(Unmanaged.passUnretained($0 as AnyObject).toOpaque()) }
                            )
                        }
                        return eyes.withUnsafeMutableBufferPointer { eyeBuf in
                            maplibre_visionos_render_frame(
                                map,
                                &placement,
                                nil,
                                eyeBuf.baseAddress,
                                UInt32(eyeBuf.count),
                                Self.requestOverscan,
                                presentationSec
                            )
                        }
                    }
                }
            }
        }
        return result != nil
    }

    private static func resolveStatusCaption(
        trackingDegraded: Bool,
        trackingReason: String?,
        ssiMode: XrSsiMode,
        snapshot: XrRenderInputSnapshot?,
        frame: FlightDeckFrame?,
        outsideWorld: XrOutsideWorldDirective,
        crownTurn: Float
    ) -> (text: String?, isAlert: Bool) {
        if trackingDegraded {
            return (trackingReason ?? XrTrackingGuard.degradedAlertMessage, true)
        }
        if ssiMode == .vrPlanning {
            return ("VR PLANNING — PINCH TO EDIT ROUTE", false)
        }
        let connected = snapshot?.isConnected ?? false
        if !connected || frame == nil {
            let mode = snapshot?.xrOperatingMode ?? .liveCockpit
            let msg = (mode == .liveCockpit)
                ? "LISTENING FOR COCKPITFEED (_sokoly-feed._udp)"
                : "WAITING FOR SIMULATOR (:49002 / :4000)"
            return (msg, false)
        }
        if frame?.ownship.gnssValid != true {
            return ("NO GNSS FIX — HWD ONLY", false)
        }
        // Imagery state must stay obvious whether the pilot cleared it or the phase limited it.
        if outsideWorld.imageryCleared {
            return ("SVS IMAGE OFF", false)
        }
        if outsideWorld.isLimiting(crownTurn: crownTurn) {
            return ("SVS LIMITED — \(frame?.ownshipPhase.badgeText ?? "PHASE")", false)
        }
        return (nil, false)
    }

    private static func computeWorldFromSceneQuat(
        ownship: OwnshipSnapshot?,
        xrFrameMode: XrReferenceFrameMode,
        qBoresight: simd_quatf
    ) -> simd_quatf {
        let headingRad = Float(ownship?.trueHeadingDeg ?? ownship?.groundTrackTrueDeg ?? 0.0) * (.pi / 180.0)
        let pitchRad = Float(ownship?.pitchDeg ?? 0.0) * (.pi / 180.0)
        let rollRad = Float(ownship?.rollDeg ?? 0.0) * (.pi / 180.0)
        let qYaw = simd_quatf(angle: headingRad, axis: SIMD3<Float>(0, 1, 0))
        switch xrFrameMode {
        case .gravityHorizon:
            // Simulator mode: user sits level in a room, so the outside world (horizon, 3D pitch
            // ladder, terrain, airspace, runways, traffic) pitches, rolls, and yaws with the aircraft.
            let qPitch = simd_quatf(angle: -pitchRad, axis: SIMD3<Float>(1, 0, 0))
            let qRoll = simd_quatf(angle: rollRad, axis: SIMD3<Float>(0, 0, 1))
            return qBoresight * qRoll * qPitch * qYaw
        case .cabinWindshield:
            // Live Cockpit mode: the real airplane pitches/rolls physically with the pilot.
            return qBoresight * qYaw
        }
    }

    private static func parseTestAngleRad(named flag: String) -> Float? {
        let args = ProcessInfo.processInfo.arguments
        let prefix = "\(flag)="
        for (idx, arg) in args.enumerated() {
            if arg == flag, idx + 1 < args.count,
               let deg = Float(args[idx + 1]), deg.isFinite {
                return deg * (.pi / 180.0)
            }
            if arg.hasPrefix(prefix),
               let deg = Float(arg.dropFirst(prefix.count)), deg.isFinite {
                return deg * (.pi / 180.0)
            }
        }
        return nil
    }

    private static func cabinRelativeHeadPose(
        originFromHead m: simd_float4x4,
        qBoresight: simd_quatf
    ) -> PilotHeadPose {
        let c0 = simd_normalize(SIMD3<Float>(m.columns.0.x, m.columns.0.y, m.columns.0.z))
        let c1 = simd_normalize(SIMD3<Float>(m.columns.1.x, m.columns.1.y, m.columns.1.z))
        let c2 = simd_normalize(SIMD3<Float>(m.columns.2.x, m.columns.2.y, m.columns.2.z))
        let qHead = normalizedQuat(simd_quatf(simd_float3x3(columns: (c0, c1, c2))))
        let qRel = qBoresight.inverse * qHead
        let mat = simd_float3x3(qRel)
        let forward = simd_normalize(-mat.columns.2)
        let right = simd_normalize(mat.columns.0)
        let yaw = atan2f(forward.x, -forward.z)
        let pitch = asinf(min(max(forward.y, -1.0), 1.0))
        let roll = atan2f(-right.y, mat.columns.1.y)
        return PilotHeadPose(yawRad: yaw, pitchRad: pitch, rollRad: roll)
    }

    private static func normalizedQuat(_ q: simd_quatf) -> simd_quatf {
        let len = simd_length(q.vector)
        return (len.isFinite && len > 1e-6)
            ? simd_quatf(vector: q.vector / len)
            : simd_quatf(ix: 0, iy: 0, iz: 0, r: 1)
    }

    private static func seconds(_ duration: Duration) -> TimeInterval {
        let parts = duration.components
        return TimeInterval(parts.seconds) + TimeInterval(parts.attoseconds) / 1e18
    }
}

/// Thin Vision Pro C-ABI adapter registering the shared `FlightDeckKit.CdtiSpriteProvider`
/// namespaces (`cdti`, `cdti_tag`, `aero`, `aero_tag`, `airspace_tag`) onto both
/// Pass 1 Main View and Pass 2 SSI `maplibre_visionos` maps so altitude blocks match iPad 1:1.
private enum XrCdtiSpriteAdapter {
    static func register(on mapPtr: OpaquePointer) {
        let pairs: [(String, MaplibreVisionOSImageCallback)] = [
            ("cdti", xrCdtiIconCb),
            ("cdti_tag", xrCdtiTagCb),
            ("aero", xrAeroIconCb),
            ("aero_tag", xrAeroTagCb),
            ("airspace_tag", xrAirspaceTagCb),
        ]
        for (ns, cb) in pairs {
            _ = ns.withCString { nsPtr in
                "v1".withCString { genPtr in
                    maplibre_visionos_register_image_provider(mapPtr, nsPtr, genPtr, cb, nil)
                }
            }
        }
    }

    fileprivate static func dispatch(
        namespace: String,
        idPtr: UnsafePointer<CChar>?,
        rawRatio: Float,
        outPtr: UnsafeMutablePointer<MaplibreVisionOSImage>?
    ) -> Int32 {
        guard let idPtr, let outPtr else { return MAPLIBRE_VISIONOS_IMAGE_FAILED }
        guard let sprite = FlightDeckKit.CdtiSpriteProvider.renderSprite(
            namespace: namespace,
            spec: String(cString: idPtr),
            pixelRatio: rawRatio
        ) else {
            return MAPLIBRE_VISIONOS_IMAGE_ABSENT
        }
        guard !sprite.rgba.isEmpty, let rawOut = malloc(sprite.rgba.count) else {
            return MAPLIBRE_VISIONOS_IMAGE_FAILED
        }
        sprite.rgba.withUnsafeBytes { rawBuf in
            if let base = rawBuf.baseAddress {
                memcpy(rawOut, base, sprite.rgba.count)
            }
        }
        outPtr.pointee.width = UInt32(sprite.width)
        outPtr.pointee.height = UInt32(sprite.height)
        outPtr.pointee.rgba = UnsafePointer(rawOut.assumingMemoryBound(to: UInt8.self))
        outPtr.pointee.release_context = rawOut
        outPtr.pointee.release = xrSpriteFreeBuffer
        outPtr.pointee.pixel_ratio = sprite.pixelRatio
        outPtr.pointee.has_anchor = sprite.hasAnchor
        outPtr.pointee.anchor_x = sprite.anchorX
        outPtr.pointee.anchor_y = sprite.anchorY
        return MAPLIBRE_VISIONOS_IMAGE_READY
    }
}

private let xrSpriteFreeBuffer: @convention(c) (UnsafeMutableRawPointer?) -> Void = { ptr in
    if let ptr { free(ptr) }
}
private let xrCdtiIconCb: MaplibreVisionOSImageCallback = { _, id, ratio, out in
    XrCdtiSpriteAdapter.dispatch(namespace: "cdti", idPtr: id, rawRatio: ratio, outPtr: out)
}
private let xrCdtiTagCb: MaplibreVisionOSImageCallback = { _, id, ratio, out in
    XrCdtiSpriteAdapter.dispatch(namespace: "cdti_tag", idPtr: id, rawRatio: ratio, outPtr: out)
}
private let xrAeroIconCb: MaplibreVisionOSImageCallback = { _, id, ratio, out in
    XrCdtiSpriteAdapter.dispatch(namespace: "aero", idPtr: id, rawRatio: ratio, outPtr: out)
}
private let xrAeroTagCb: MaplibreVisionOSImageCallback = { _, id, ratio, out in
    XrCdtiSpriteAdapter.dispatch(namespace: "aero_tag", idPtr: id, rawRatio: ratio, outPtr: out)
}
private let xrAirspaceTagCb: MaplibreVisionOSImageCallback = { _, id, ratio, out in
    XrCdtiSpriteAdapter.dispatch(namespace: "airspace_tag", idPtr: id, rawRatio: ratio, outPtr: out)
}
