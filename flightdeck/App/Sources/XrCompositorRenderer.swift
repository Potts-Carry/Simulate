import ARKit
import CompositorServices
import CoreGraphics
import FlightDeckKit
import Foundation
import Metal
import QuartzCore
import SwiftUI
import os
import simd

/// Thread-safe holder preserving the `maplibre_visionos` instance across compositor layer invalidations.
private final class XrParkedMapStore: @unchecked Sendable {
    static let shared = XrParkedMapStore()
    private let lock = NSLock()
    private var entry: (map: OpaquePointer, width: Int, height: Int)?

    func park(map: OpaquePointer, width: Int, height: Int) {
        lock.withLock {
            entry = (map, width, height)
        }
    }

    func take(width: Int, height: Int) -> OpaquePointer? {
        lock.withLock {
            guard let existing = entry, existing.width == width, existing.height == height else {
                return nil
            }
            entry = nil
            return existing.map
        }
    }
}

/// Compositor configuration matching `maplibre_visionos` and Pass 2/3 stereo Metal rendering.
struct XrCompositorConfiguration: CompositorLayerConfiguration {
    func makeConfiguration(
        capabilities: LayerRenderer.Capabilities,
        configuration: inout LayerRenderer.Configuration
    ) {
        configuration.colorFormat = .bgra8Unorm_srgb
        configuration.depthFormat = .depth32Float
        configuration.layout = .dedicated
        configuration.isFoveationEnabled = false
    }
}

/// Dedicated 90 Hz stereo Metal render loop for `FlightDeckXR`:
/// - Pass 1: `maplibre_visionos_render_frame` composited with `safeVirtualOpacity` (`<= 0.85` XR, `1.0` VR Planning).
/// - Pass 2: `XrSsiMetalRenderer` (floating 3D `SSI` globe/slice + clipped d-TPP + pure-Rust overlays).
/// - Pass 3: `XrHwdMetalRenderer` (optical-infinity `Indicate` 2D HUD, `hwd3dStrokesEnu`, `-W-`,
///   runways/HITS, Panel-priority traffic, `PANEL_GLYPHS` labels, status & VR Planning cues).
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
    private let eyeTargets = XrEyeTargets()
    private let framesInFlight = DispatchSemaphore(value: XrCompositorRenderer.maxFramesInFlight)
    private let hwdRenderer: XrHwdMetalRenderer?
    private let ssiRenderer: XrSsiMetalRenderer?

    private var map: OpaquePointer?
    private var mapSize: (width: Int, height: Int) = (0, 0)
    private var mapQueue: MTLCommandQueue?
    private var lastMapOpaque: Bool = false
    private var trackingGuard = XrTrackingGuard()
    private var lastResetSequence: UInt64 = 0
    private var lastDegradedReported: Bool = false
    private var lastSsiModeReported: XrSsiMode = .hidden
    private var lastHeadPublishTime: CFTimeInterval = -100.0
    private var lastPlateRevision: UInt64 = UInt64.max
    private var lastFrameTime: CFTimeInterval = CACurrentMediaTime()
    private var ssiAnchorOriginWorld: SIMD3<Float>?
    private var skippedFrames: Int = 0
    private var mapCreateFailed: Bool = false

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
        self.lastResetSequence = bridge.trackingResetSequence
        do {
            self.hwdRenderer = try XrHwdMetalRenderer(device: layerRenderer.device, glyphAtlas: glyphAtlas)
        } catch {
            Self.logger.error("Failed to initialize XrHwdMetalRenderer: \(error.localizedDescription)")
            self.hwdRenderer = nil
        }
        do {
            self.ssiRenderer = try XrSsiMetalRenderer(device: layerRenderer.device)
        } catch {
            Self.logger.error("Failed to initialize XrSsiMetalRenderer: \(error.localizedDescription)")
            self.ssiRenderer = nil
        }
    }

    func start() {
        layerRenderer.onSpatialEvent = { [weak bridge] events in
            let hasEndedTap = events.contains { $0.phase == .ended }
            guard hasEndedTap, let bridge else { return }
            Task { @MainActor in
                bridge.showPreflightRequest &+= 1
            }
        }
        Task {
            var providers: [any DataProvider] = []
            if WorldTrackingProvider.isSupported {
                providers.append(worldTracking)
            }
            if let hand = handTracker.provider {
                providers.append(hand)
            }
            guard !providers.isEmpty else { return }
            do {
                try await arSession.run(providers)
            } catch {
                // Retry world tracking alone if hand tracking authorization was denied.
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
                    XrParkedMapStore.shared.park(map: map, width: mapSize.width, height: mapSize.height)
                    maplibre_visionos_note("FlightDeckXR layer invalidated: map parked")
                }
                self.map = nil
                self.mapQueue = nil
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

    private func ensureMap(width: Int, height: Int) -> OpaquePointer? {
        if let map { return map }
        if mapCreateFailed { return nil }

        if let taken = XrParkedMapStore.shared.take(width: width, height: height) {
            self.map = taken
            self.mapSize = (width, height)
            if let raw = maplibre_visionos_command_queue(taken) {
                self.mapQueue = Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue() as? MTLCommandQueue
            }
            maplibre_visionos_note("FlightDeckXR reused parked map")
            return taken
        }

        let cacheDir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)
            .first?.appendingPathComponent("maplibre-xr-tiles").path
        let created = maplibre_visionos_create(initialStyleJson, UInt32(width), UInt32(height), cacheDir)
        guard let created else {
            mapCreateFailed = true
            Self.logger.error("maplibre_visionos_create returned nil; continuing with Pass 2/3 only")
            return nil
        }
        maplibre_visionos_set_opaque_environment(created, false)
        lastMapOpaque = false
        self.map = created
        self.mapSize = (width, height)
        if let raw = maplibre_visionos_command_queue(created) {
            self.mapQueue = Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue() as? MTLCommandQueue
        }
        return created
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

        let headMatrix = deviceAnchor?.originFromAnchorTransform ?? matrix_identity_float4x4
        let headOrigin = SIMD3<Float>(headMatrix.columns.3.x, headMatrix.columns.3.y, headMatrix.columns.3.z)
        let headRot3x3 = simd_float3x3(columns: (
            simd_normalize(SIMD3<Float>(headMatrix.columns.0.x, headMatrix.columns.0.y, headMatrix.columns.0.z)),
            simd_normalize(SIMD3<Float>(headMatrix.columns.1.x, headMatrix.columns.1.y, headMatrix.columns.1.z)),
            simd_normalize(SIMD3<Float>(headMatrix.columns.2.x, headMatrix.columns.2.y, headMatrix.columns.2.z))
        ))
        let headInv3x3 = simd_transpose(headRot3x3)
        let headForwardWorld = simd_normalize(-headRot3x3.columns.2)

        // Handle explicit Align Cabin tracking guard reset & SSI anchor recentering.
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

        // Publish raw head transform to @MainActor infrequently for Align Cabin requests.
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

        // Compute cabin-relative head pose and step Rust session directly on render thread (nonisolated).
        let headPose = Self.cabinRelativeHeadPose(originFromHead: headMatrix, qBoresight: qBoresight)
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

        // Compute world-space SSI anchor & poll HandTracking gestures.
        let ssiOffset: SIMD3<Float> = {
            guard let ssiFrame, ssiFrame.anchorOffsetCabinM.count >= 3 else {
                return SIMD3<Float>(0.44, -0.20, -0.68)
            }
            return SIMD3<Float>(
                ssiFrame.anchorOffsetCabinM[0],
                ssiFrame.anchorOffsetCabinM[1],
                ssiFrame.anchorOffsetCabinM[2]
            )
        }()
        let ssiCenterWorld = (ssiAnchorOriginWorld ?? headOrigin) + qBoresight.act(ssiOffset)
        if let ssiFrame, ssiFrame.mode != .hidden && !trackingDegraded {
            handleHandGestures(
                nowTime: nowMedia,
                ssiFrame: ssiFrame,
                ssiCenterWorld: ssiCenterWorld,
                headOrigin: headOrigin,
                headForwardWorld: headForwardWorld,
                qBoresight: qBoresight,
                flightFrame: flightFrame
            )
        }

        // Sync pinned d-TPP plate image into Pass 2 renderer whenever updated.
        let plateRev = bridge.plateImageRevision
        if plateRev != lastPlateRevision, let ssiRenderer {
            lastPlateRevision = plateRev
            let plateImage = bridge.readPinnedPlateImage()
            ssiRenderer.updatePinnedPlateImage(plateImage)
        }

        let qArkitFromScene = Self.computeWorldFromSceneQuat(
            ownship: flightFrame?.ownship,
            xrFrameMode: xrFrameMode,
            qBoresight: qBoresight
        )

        let safeVirtualOpacity: Float = ssiOpaque
            ? 1.0
            : min(max(crownTurn, 0.0), SvsBlendWeights.maxVirtualOpacity)

        let firstTex = drawable.colorTextures[0]
        let wantsTerrainPass1 = !trackingDegraded
            && (safeVirtualOpacity > 0.01 || ssiOpaque)
            && (flightFrame?.ownship.gnssValid == true || ssiOpaque)
            && (flightFrame?.ownship.latitudeDeg?.isFinite == true || ssiFrame != nil)

        let activeMap = wantsTerrainPass1 ? ensureMap(width: firstTex.width, height: firstTex.height) : nil
        guard let queue = (wantsTerrainPass1 ? mapQueue : nil) ?? mapQueue ?? recoveryQueue,
              let commandBuffer = queue.makeCommandBuffer()
        else {
            return
        }
        commandBuffer.addCompletedHandler { [framesInFlight] _ in
            framesInFlight.signal()
        }
        completionOwnsPermit = true

        // Pass 1: MapLibre VisionOS Stereo Terrain/Airspace (opaque in VrPlanning, <= 85% in XR).
        var renderedPass1 = false
        if let activeMap {
            if ssiOpaque != lastMapOpaque {
                maplibre_visionos_set_opaque_environment(activeMap, ssiOpaque)
                lastMapOpaque = ssiOpaque
            }
            let anchorLat = flightFrame?.ownship.latitudeDeg ?? ssiFrame?.centerLatDeg ?? 0.0
            let anchorLon = flightFrame?.ownship.longitudeDeg ?? ssiFrame?.centerLonDeg ?? 0.0
            let anchorAltM = flightFrame?.ownship.cameraHeightM ?? ssiFrame?.centerAltM ?? 0.0
            maplibre_visionos_set_available_memory(activeMap, UInt64(os_proc_available_memory()))
            renderedPass1 = encodePass1MapLibre(
                map: activeMap,
                drawable: drawable,
                headMatrix: headMatrix,
                qArkitFromScene: qArkitFromScene,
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
                safeVirtualOpacity: safeVirtualOpacity,
                opaqueClear: ssiOpaque
            )
        } else {
            eyeTargets.invalidatePresented()
            eyeTargets.clear(drawable, commandBuffer: commandBuffer, opaque: ssiOpaque)
        }

        // Pass 2: Floating 3D SSI (spherical/cylindrical fragment clip, d-TPP plate, pure-Rust overlays).
        if let ssiRenderer, let ssiFrame, ssiFrame.mode != .hidden && !trackingDegraded {
            for index in drawable.views.indices {
                ssiRenderer.encodeEye(
                    index: index,
                    drawable: drawable,
                    headMatrix: headMatrix,
                    ssiCenterWorld: ssiCenterWorld,
                    qArkitFromCabin: qBoresight,
                    frame: ssiFrame,
                    commandBuffer: commandBuffer
                )
            }
        }

        // Pass 3: Stereo Metal HWD + Conformal 3D Lines + PANEL_GLYPHS Traffic Labels.
        if let hwdRenderer {
            let compact = flightFrame?.instruments.hwdCompactMode ?? false
            hwdRenderer.advanceFrame(deltaTime: deltaTime, compactMode: compact)

            let statusTuple = Self.resolveStatusCaption(
                trackingDegraded: trackingDegraded,
                trackingReason: trackingGuard.statusReason,
                ssiMode: ssiMode,
                snapshot: snapshot,
                frame: flightFrame
            )
            hwdRenderer.prepareHud(
                sceneBytes: ssiMode == .vrPlanning ? [] : (flightFrame?.instruments.hwdOverlayScene ?? []),
                compactMode: compact,
                statusCaption: statusTuple.text,
                showStatusAlertStyle: statusTuple.isAlert,
                nowTime: nowMedia
            )

            let options = bridge.readSymbologyOptions()
            for index in drawable.views.indices {
                let mapInfo = drawable.views[index].textureMap
                let pass = MTLRenderPassDescriptor()
                pass.colorAttachments[0].texture = drawable.colorTextures[mapInfo.textureIndex]
                pass.colorAttachments[0].slice = mapInfo.sliceIndex
                pass.colorAttachments[0].loadAction = .load
                pass.colorAttachments[0].storeAction = .store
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
        headOrigin: SIMD3<Float>,
        headForwardWorld: SIMD3<Float>,
        qBoresight: simd_quatf,
        flightFrame: FlightDeckFrame?
    ) {
        let isVr = (ssiFrame.mode == .vrPlanning)
        let events = handTracker.poll(
            nowTime: nowTime,
            ssiCenterWorld: ssiCenterWorld,
            ssiRadiusM: ssiFrame.physicalRadiusM,
            isVrPlanning: isVr,
            metersPerWorldMeter: ssiFrame.zoomScaleMPerM,
            headForwardWorld: headForwardWorld,
            headPositionWorld: headOrigin
        )
        for ev in events {
            switch ev {
            case let .orbitDrag(dYaw, dTilt):
                _ = controller.applySsiIntent(.orbitDrag(deltaYawDeg: dYaw, deltaTiltDeg: dTilt))
            case let .pinchZoom(factor):
                _ = controller.applySsiIntent(.pinchZoom(factor: Double(factor)))
            case let .panGeo(dEast, dNorth):
                _ = controller.applySsiIntent(.panGeo(deltaEastM: Double(dEast), deltaNorthM: Double(dNorth)))
            case .toggleVrPlanning:
                _ = controller.applySsiIntent(.toggleVrPlanning)
            case let .tapWorld(rayOrigin, rayDir):
                guard isVr else { continue }
                let altM = flightFrame?.ownship.cameraHeightM ?? max(ssiFrame.centerAltM, 3_000.0)
                let originEcef = XrSsiMath.geodeticToEcef(
                    latDeg: ssiFrame.centerLatDeg,
                    lonDeg: ssiFrame.centerLonDeg,
                    heightM: altM
                )
                let dirLocal = qBoresight.inverse.act(rayDir)
                let dirEnu = SIMD3<Double>(Double(dirLocal.x), Double(-dirLocal.z), Double(dirLocal.y))
                if let hit = XrSsiMath.rayIntersectWgs84Ellipsoid(
                    rayOriginEcef: originEcef,
                    rayDirEcef: Self.enuDirToEcef(dirEnu, latDeg: ssiFrame.centerLatDeg, lonDeg: ssiFrame.centerLonDeg)
                ) {
                    Task { @MainActor [weak controller] in
                        _ = controller?.applyVrPlanningWaypointEdit(latDeg: hit.latDeg, lonDeg: hit.lonDeg)
                    }
                }
                _ = rayOrigin
            }
        }
    }

    private func encodePass1MapLibre(
        map: OpaquePointer,
        drawable: LayerRenderer.Drawable,
        headMatrix: simd_float4x4,
        qArkitFromScene: simd_quatf,
        anchorLat: Double,
        anchorLon: Double,
        anchorAltM: Double,
        presentationSec: TimeInterval
    ) -> Bool {
        guard let colors = eyeTargets.colors(for: drawable, device: device) else { return false }
        let depths = eyeTargets.depths()
        let eyePos = SIMD3<Float>(headMatrix.columns.3.x, headMatrix.columns.3.y, headMatrix.columns.3.z)
        var translate = matrix_identity_float4x4
        translate.columns.3 = SIMD4<Float>(eyePos.x, eyePos.y, eyePos.z, 1.0)
        var worldFromScene = translate * simd_float4x4(qArkitFromScene) * Self.sceneFromEnuMatrix

        let depthRange = drawable.depthRange
        let near = depthRange.y
        let far = (depthRange.x.isFinite && depthRange.x > near) ? depthRange.x : Float.infinity

        var matrices: [Float] = []
        var tangents: [Float] = []
        matrices.reserveCapacity(drawable.views.count * 16)
        tangents.reserveCapacity(drawable.views.count * 4)

        for (index, view) in drawable.views.enumerated() {
            let worldFromEye = headMatrix * view.transform
            for col in [worldFromEye.columns.0, worldFromEye.columns.1, worldFromEye.columns.2, worldFromEye.columns.3] {
                matrices.append(contentsOf: [col.x, col.y, col.z, col.w])
            }
            let proj = drawable.computeProjection(viewIndex: index)
            tangents.append(contentsOf: [
                (1 - proj.columns.2.x) / proj.columns.0.x,
                (1 + proj.columns.2.x) / proj.columns.0.x,
                (1 + proj.columns.2.y) / proj.columns.1.y,
                (1 - proj.columns.2.y) / proj.columns.1.y,
            ])
        }

        let result: UnsafeRawPointer? = withUnsafePointer(to: &worldFromScene) { scenePtr in
            scenePtr.withMemoryRebound(to: Float.self, capacity: 16) { sceneFloats in
                matrices.withUnsafeBufferPointer { matBuf in
                    tangents.withUnsafeBufferPointer { tanBuf in
                        guard let matBase = matBuf.baseAddress, let tanBase = tanBuf.baseAddress else { return nil }
                        var placement = MaplibreVisionOSPlacement(
                            anchor_latitude: anchorLat,
                            anchor_longitude: anchorLon,
                            anchor_altitude_meters: anchorAltM,
                            world_from_scene: sceneFloats
                        )
                        var eyes = drawable.views.indices.map { index -> MaplibreVisionOSEye in
                            let colorTex = colors[index]
                            let depthTex = depths[index]
                            return MaplibreVisionOSEye(
                                world_from_eye: matBase + 16 * index,
                                tangents: tanBase + 4 * index,
                                near: near,
                                far: far,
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
        frame: FlightDeckFrame?
    ) -> (text: String?, isAlert: Bool) {
        if trackingDegraded {
            return (trackingReason ?? XrTrackingGuard.degradedAlertMessage, true)
        }
        if ssiMode == .vrPlanning {
            return ("VR PLANNING — PINCH TO EDIT ROUTE · RETURN IN PILL", false)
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
        return (nil, false)
    }

    private static func enuDirToEcef(_ enu: SIMD3<Double>, latDeg: Double, lonDeg: Double) -> SIMD3<Double> {
        let lat = latDeg * (.pi / 180.0)
        let lon = lonDeg * (.pi / 180.0)
        let sinLat = sin(lat), cosLat = cos(lat)
        let sinLon = sin(lon), cosLon = cos(lon)
        let east = SIMD3<Double>(-sinLon, cosLon, 0.0)
        let north = SIMD3<Double>(-sinLat * cosLon, -sinLat * sinLon, cosLat)
        let up = SIMD3<Double>(cosLat * cosLon, cosLat * sinLon, sinLat)
        let v = east * enu.x + north * enu.y + up * enu.z
        let len = simd_length(v)
        return len > 1e-9 ? (v / len) : -up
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
        case .cabinWindshield:
            let qPitch = simd_quatf(angle: -pitchRad, axis: SIMD3<Float>(1, 0, 0))
            let qRoll = simd_quatf(angle: rollRad, axis: SIMD3<Float>(0, 0, 1))
            return qBoresight * qRoll * qPitch * qYaw
        case .gravityHorizon:
            return qBoresight * qYaw
        }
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

    private static let sceneFromEnuMatrix = simd_float4x4(columns: (
        SIMD4<Float>(1, 0, 0, 0),
        SIMD4<Float>(0, 0, -1, 0),
        SIMD4<Float>(0, 1, 0, 0),
        SIMD4<Float>(0, 0, 0, 1)
    ))

    private static func seconds(_ duration: Duration) -> TimeInterval {
        let parts = duration.components
        return TimeInterval(parts.seconds) + TimeInterval(parts.attoseconds) / 1e18
    }
}
