import CoreGraphics
import Foundation
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit
import FlightDeckKit

/// How a published item stands on this iPad, for colouring its coverage.
typealias PadCoverageState = CoverageMapState

extension CoverageMapState {
    var fill: Color {
        switch self {
        case .available: .white.opacity(0.10)
        case .downloading: .blue.opacity(0.35)
        case .installed: .green.opacity(0.35)
        case .failed: .red.opacity(0.35)
        }
    }

    var stroke: Color {
        switch self {
        case .available: .white.opacity(0.55)
        case .downloading: .blue
        case .installed: .green
        case .failed: .red
        }
    }
}

/// One item drawn on a coverage map.
typealias PadCoverageItem = CoverageMapItem

/// Explicit camera framing request triggered by toolbar buttons or row actions.
struct CoverageFocusRequest: Equatable {
    let token: UUID
    let areas: [CoverageArea]

    init(areas: [CoverageArea]) {
        self.token = UUID()
        self.areas = areas
    }
}

/// Interactive `maplibre-rs` Metal globe showing where each item of a set is, coloured by what
/// this iPad holds. Tapping toggles membership in `selectedIds` for batch downloads.
struct PadCoverageMap: View {
    let items: [PadCoverageItem]
    @Binding var selectedIds: Set<String>
    var focusRequest: CoverageFocusRequest? = nil

    @State private var camera: OrbitCameraState
    @State private var hasInitializedCamera = false

    init(
        items: [PadCoverageItem],
        selectedIds: Binding<Set<String>>,
        focusRequest: CoverageFocusRequest? = nil
    ) {
        self.items = items
        self._selectedIds = selectedIds
        self.focusRequest = focusRequest
        let fitted = CoverageMapModel.orbitCamera(fitting: items.map(\.area))
        self._camera = State(
            initialValue: OrbitCameraState(
                latitude: fitted.latitude,
                longitude: fitted.longitude,
                zoom: fitted.zoom,
                pitchDeg: 0.0,
                bearingDeg: 0.0
            )
        )
    }

    var body: some View {
        ZStack {
            MaplibreCoverageMetalView(
                items: items,
                selectedIds: $selectedIds,
                camera: $camera
            )
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))

            if !selectedIds.isEmpty {
                VStack {
                    HStack(alignment: .top) {
                        HStack(spacing: 6) {
                            Image(systemName: "checkmark.circle.fill")
                                .foregroundStyle(.yellow)
                            Text("\(selectedIds.count) selected")
                                .font(.caption.weight(.semibold))
                                .monospacedDigit()
                            Button {
                                selectedIds.removeAll()
                            } label: {
                                Image(systemName: "xmark.circle.fill")
                                    .foregroundStyle(.secondary)
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Clear selection")
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(.ultraThinMaterial, in: Capsule())
                        .overlay(Capsule().strokeBorder(.white.opacity(0.16)))
                        Spacer()
                    }
                    Spacer()
                }
                .padding(10)
            }
        }
        .onAppear {
            if !hasInitializedCamera {
                hasInitializedCamera = true
                fitAreas(items.map(\.area))
            }
        }
        .onChange(of: focusRequest?.token) { _, _ in
            guard let focusRequest, !focusRequest.areas.isEmpty else { return }
            fitAreas(focusRequest.areas)
        }
    }

    private func fitAreas(_ areas: [CoverageArea]) {
        let fitted = CoverageMapModel.orbitCamera(fitting: areas)
        camera.latitude = fitted.latitude
        camera.longitude = fitted.longitude
        camera.zoom = fitted.zoom
        camera.bearingDeg = 0.0
        camera.pitchDeg = 0.0
    }
}

/// Ensures bundled offline basemap/glyphs are wired onto `AeroChartTileProxy.shared` and falls back
/// directly to `pmtiles://file://` when the loopback proxy is unavailable so the coverage basemap
/// is always available offline.
enum CoverageProxyBootstrap {
    static func basemapAndGlyphConfig() -> (tileUrl: String?, maxZoom: Int, glyphsUrl: String?) {
        let proxy = AeroChartTileProxy.shared
        let proxyReady = (proxy.startIfNeeded() != nil)
        let basemapPath = Bundle.main.path(forResource: "world_basemap", ofType: "pmtiles")
        if let basemapPath {
            proxy.configureBasemapArchive(filePath: basemapPath)
        }
        if let fontsUrl = Bundle.main.resourceURL?.appendingPathComponent("fonts", isDirectory: true),
           FileManager.default.fileExists(atPath: fontsUrl.path) {
            proxy.configureBundledFontsDirectory(fontsUrl)
        }
        if proxyReady, let templateUrl = proxy.basemapTileTemplateUrl() {
            let maxZoom = proxy.isNetworkReachable ? 6 : min(6, proxy.maxAvailableOfflineBasemapZoom())
            return (templateUrl, maxZoom, proxy.glyphsTemplateUrl())
        }
        if let basemapPath {
            let directUrl = "pmtiles://\(URL(fileURLWithPath: basemapPath).absoluteString)"
            return (directUrl, 5, proxy.glyphsTemplateUrl())
        }
        return (nil, 5, proxy.glyphsTemplateUrl())
    }
}

private struct MaplibreCoverageMetalView: UIViewRepresentable {
    let items: [PadCoverageItem]
    @Binding var selectedIds: Set<String>
    @Binding var camera: OrbitCameraState

    func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    func makeUIView(context: Context) -> PadMapHostView {
        let hostView = PadMapHostView(
            frame: .zero,
            overscanBucketPt: 128.0,
            expandToScreenOnDrag: false,
            settleDelaySeconds: 0.50
        )
        hostView.backgroundColor = UIColor(red: 0.03, green: 0.06, blue: 0.10, alpha: 1.0)
        let view = hostView.metalView
        view.colorPixelFormat = .bgra8Unorm
        view.framebufferOnly = false
        view.autoResizeDrawable = false
        view.contentMode = .center
        view.preferredFramesPerSecond = 60
        view.isPaused = false
        view.enableSetNeedsDisplay = false
        view.isOpaque = true
        view.clearColor = MTLClearColor(red: 0.03, green: 0.06, blue: 0.10, alpha: 1.0)
        if let metalLayer = view.layer as? CAMetalLayer {
            metalLayer.contentsGravity = .center
            metalLayer.presentsWithTransaction = true
        }
        let coordinator = context.coordinator
        coordinator.hostView = hostView
        coordinator.metalView = view
        hostView.onCanvasResize = { [weak coordinator] host, mtkView, isSettleOrInitial in
            coordinator?.handleCanvasResize(in: host, metalView: mtkView, isSettleOrInitial: isSettleOrInitial)
        }
        coordinator.attach(to: view)
        return hostView
    }

    func updateUIView(_ uiView: PadMapHostView, context: Context) {
        context.coordinator.parent = self
        context.coordinator.hostView = uiView
        context.coordinator.metalView = uiView.metalView
        context.coordinator.syncHostState()
    }

    static func dismantleUIView(_ uiView: PadMapHostView, coordinator: Coordinator) {
        uiView.cancelPendingSettle()
        uiView.onCanvasResize = nil
        uiView.onVisibleBoundsChange = nil
        uiView.metalView.delegate = nil
        uiView.metalView.isPaused = true
        coordinator.destroyMap()
    }

    @MainActor
    final class Coordinator: NSObject, MTKViewDelegate, UIGestureRecognizerDelegate {
        var parent: MaplibreCoverageMetalView
        weak var hostView: PadMapHostView?
        weak var metalView: MTKView?

        private var mapPtr: OpaquePointer?
        private var commandQueue: MTLCommandQueue?
        private var mapPixelWidth: UInt32 = 0
        private var mapPixelHeight: UInt32 = 0
        private var mapPixelRatio: Double = 0.0
        private var lastGeoJson: String = ""
        private var lastRenderedCamera: OrbitCameraState?
        private var lastRenderedGeoJson: String = ""
        private var lastRenderedMapPtr: OpaquePointer?
        private var lastRenderedDrawableSize: CGSize = .zero
        private var lastRenderedPixelRatio: Double = 0.0
        private var lastInteractionMediaTime: CFTimeInterval = CACurrentMediaTime()
        private let startMediaTime: CFTimeInterval = CACurrentMediaTime()
        private var lastSyncDrawMediaTime: CFTimeInterval = -100.0
        private var isPerformingSyncDraw = false

        private var hasPanAnchor = false
        private var panStartedOnGlobe = false
        private var panAnchorLat = 0.0
        private var panAnchorLon = 0.0
        private var panAnchorElev = 0.0
        private var lastPanPoint: CGPoint = .zero
        private var lastPinchScale: CGFloat = 1.0
        private var isGesturing = false

        private func applyGlobePose(_ cPose: MaplibreVisionOSGlobePose) {
            parent.camera.latitude = cPose.center_lat
            parent.camera.longitude = cPose.center_lon
            parent.camera.zoom = cPose.style_zoom
            parent.camera.pitchDeg = 0.0
            parent.camera.bearingDeg = 0.0
            parent.camera.centerElevationMeters = cPose.target_elevation_meters
            parent.camera.globePose = GlobeCameraPose(cPose: cPose)
        }

        init(parent: MaplibreCoverageMetalView) {
            self.parent = parent
            super.init()
        }

        func attach(to view: MTKView) {
            view.delegate = self

            let pan = UIPanGestureRecognizer(target: self, action: #selector(handlePan(_:)))
            pan.minimumNumberOfTouches = 1
            pan.maximumNumberOfTouches = 1
            pan.allowedScrollTypesMask = []
            pan.cancelsTouchesInView = true
            pan.delegate = self
            view.addGestureRecognizer(pan)

            let pinch = UIPinchGestureRecognizer(target: self, action: #selector(handlePinch(_:)))
            pinch.delegate = self
            view.addGestureRecognizer(pinch)

            let tap = UITapGestureRecognizer(target: self, action: #selector(handleTap(_:)))
            tap.numberOfTapsRequired = 1
            tap.delegate = self
            view.addGestureRecognizer(tap)

            if view.bounds.width > 1.0, view.bounds.height > 1.0 {
                ensureMapConfigured(for: view)
            }
        }

        func handleCanvasResize(
            in hostView: PadMapHostView,
            metalView view: PadSyncResizeMTKView,
            isSettleOrInitial: Bool
        ) {
            guard !isPerformingSyncDraw else { return }
            guard view.bounds.width > 1.0, view.bounds.height > 1.0 else { return }
            isPerformingSyncDraw = true
            defer { isPerformingSyncDraw = false }

            lastInteractionMediaTime = CACurrentMediaTime()
            if view.preferredFramesPerSecond < 60 {
                view.preferredFramesPerSecond = 60
            }
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            if let metalLayer = view.layer as? CAMetalLayer {
                metalLayer.contentsGravity = .center
                PadSyncResizeMTKView.removeBoundsAnimations(from: metalLayer)
                if !metalLayer.presentsWithTransaction {
                    metalLayer.presentsWithTransaction = true
                }
            }
            CATransaction.commit()

            ensureMapConfigured(for: view)
            guard mapPtr != nil, view.device != nil else { return }
            lastSyncDrawMediaTime = CACurrentMediaTime()
            view.draw()
        }

        func syncHostState() {
            lastInteractionMediaTime = CACurrentMediaTime()
            if let metalView, metalView.preferredFramesPerSecond < 60 {
                metalView.preferredFramesPerSecond = 60
            }
            guard let mapPtr else { return }
            let nextGeo = CoverageMapModel.geoJson(items: parent.items, selectedIds: parent.selectedIds)
            if nextGeo != lastGeoJson {
                lastGeoJson = nextGeo
                "coverage_areas".withCString { srcCStr in
                    nextGeo.withCString { jsonCStr in
                        _ = maplibre_visionos_set_geojson_source(mapPtr, srcCStr, jsonCStr)
                    }
                }
            }
        }

        func destroyMap() {
            if let existing = mapPtr {
                if let commandQueue, let fence = commandQueue.makeCommandBuffer() {
                    fence.commit()
                    fence.waitUntilCompleted()
                }
                maplibre_visionos_destroy(existing)
                mapPtr = nil
            }
            commandQueue = nil
        }

        func gestureRecognizer(
            _ gestureRecognizer: UIGestureRecognizer,
            shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
        ) -> Bool {
            // Do not share gestures with parent SwiftUI List vertical scroll recognizer so
            // dragging the globe feels responsive and never jumps the page.
            otherGestureRecognizer.view === gestureRecognizer.view
                && (gestureRecognizer is UIPinchGestureRecognizer || otherGestureRecognizer is UIPinchGestureRecognizer)
        }

        @objc private func handleTap(_ gr: UITapGestureRecognizer) {
            guard gr.state == .ended, let mapPtr, let view = gr.view else { return }
            lastInteractionMediaTime = CACurrentMediaTime()
            let pt = gr.location(in: view)
            var lat = 0.0
            var lon = 0.0
            var elev = 0.0
            guard maplibre_visionos_screen_to_ground(mapPtr, Double(pt.x), Double(pt.y), &lat, &lon, &elev),
                  lat.isFinite, lon.isFinite else {
                return
            }
            guard let hit = CoverageArea.hit(parent.items.map(\.area), latitude: lat, longitude: lon) else {
                return
            }
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            if parent.selectedIds.contains(hit) {
                parent.selectedIds.remove(hit)
            } else {
                parent.selectedIds.insert(hit)
            }
            syncHostState()
        }

        @objc private func handlePan(_ gr: UIPanGestureRecognizer) {
            guard let mapPtr, let view = gr.view else { return }
            lastInteractionMediaTime = CACurrentMediaTime()
            let loc = gr.location(in: view)
            switch gr.state {
            case .began:
                isGesturing = true
                lastPanPoint = loc
                var lat = 0.0
                var lon = 0.0
                var elev = 0.0
                hasPanAnchor = maplibre_visionos_screen_to_ground(
                    mapPtr, Double(loc.x), Double(loc.y), &lat, &lon, &elev
                )
                panStartedOnGlobe = hasPanAnchor
                panAnchorLat = lat
                panAnchorLon = lon
                panAnchorElev = elev
            case .changed:
                var outPose = MaplibreVisionOSGlobePose()
                var anchorHeld = false
                if maplibre_visionos_pan_globe(
                    mapPtr,
                    hasPanAnchor,
                    panAnchorLat,
                    panAnchorLon,
                    panAnchorElev,
                    Double(lastPanPoint.x),
                    Double(lastPanPoint.y),
                    Double(loc.x),
                    Double(loc.y),
                    true,
                    panStartedOnGlobe,
                    &outPose,
                    &anchorHeld
                ) {
                    hasPanAnchor = anchorHeld
                    applyGlobePose(outPose)
                }
                lastPanPoint = loc
            default:
                hasPanAnchor = false
                panStartedOnGlobe = false
                isGesturing = false
            }
        }

        @objc private func handlePinch(_ gr: UIPinchGestureRecognizer) {
            lastInteractionMediaTime = CACurrentMediaTime()
            switch gr.state {
            case .began:
                isGesturing = true
                lastPinchScale = max(gr.scale, 0.01)
            case .changed:
                let curScale = max(gr.scale, 0.01)
                let stepScale = Double(curScale / max(lastPinchScale, 0.01))
                lastPinchScale = curScale
                if let mapPtr, let view = gr.view {
                    let mid = gr.location(in: view)
                    var outPose = MaplibreVisionOSGlobePose()
                    if maplibre_visionos_zoom_globe(
                        mapPtr,
                        Double(mid.x),
                        Double(mid.y),
                        stepScale,
                        0.5,
                        8.5,
                        0.0,
                        true,
                        &outPose
                    ) {
                        applyGlobePose(outPose)
                        return
                    }
                }
                parent.camera.globePose = nil
                let nextZoom = parent.camera.zoom + log2(max(stepScale, 0.05))
                parent.camera.zoom = min(max(nextZoom, 0.5), 8.5)
            default:
                isGesturing = false
            }
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        func draw(in view: MTKView) {
            let nowMedia = CACurrentMediaTime()
            if !isPerformingSyncDraw {
                let minFrameInterval = 0.75 / Double(max(view.preferredFramesPerSecond, 60))
                if (nowMedia - lastSyncDrawMediaTime) < minFrameInterval {
                    return
                }
            }
            guard view.bounds.width > 1.0, view.bounds.height > 1.0 else { return }
            ensureMapConfigured(for: view)
            guard let mapPtr else { return }
            let hasReadyWork = maplibre_visionos_has_ready_work(mapPtr)
            let stillLoading = hasReadyWork || maplibre_visionos_needs_redraw(mapPtr)
            let stateChanged = lastRenderedMapPtr != mapPtr
                || lastRenderedCamera != parent.camera
                || lastRenderedGeoJson != lastGeoJson
                || abs(lastRenderedDrawableSize.width - view.drawableSize.width) > 0.5
                || abs(lastRenderedDrawableSize.height - view.drawableSize.height) > 0.5
                || abs(lastRenderedPixelRatio - mapPixelRatio) > 0.005
            let settleWindow = (nowMedia - lastInteractionMediaTime) < 0.35

            let hostActivelyResizing = (hostView?.isLiveResizingOrAnimating == true)
            let shouldRender: Bool = if hostActivelyResizing && !isPerformingSyncDraw && !isGesturing && !stateChanged {
                false
            } else {
                isPerformingSyncDraw || isGesturing || stateChanged || hasReadyWork
            }
            let desiredFps = (shouldRender || settleWindow) ? 60 : (stillLoading ? 12 : 2)
            if view.preferredFramesPerSecond != desiredFps {
                view.preferredFramesPerSecond = desiredFps
            }
            guard shouldRender else { return }

            let elapsed = max(nowMedia - startMediaTime, 0.0)
            let rawTexOpt: UnsafeRawPointer?
            if let gPose = parent.camera.globePose {
                var cPose = gPose.cStruct(orbit: parent.camera)
                rawTexOpt = maplibre_visionos_render_globe_pose(mapPtr, &cPose, elapsed)
            } else {
                rawTexOpt = maplibre_visionos_render_orbit(
                    mapPtr,
                    parent.camera.latitude,
                    parent.camera.longitude,
                    parent.camera.zoom,
                    0.0,
                    0.0,
                    0.0,
                    elapsed
                )
            }
            guard let rawTex = rawTexOpt,
                  let srcTex = Unmanaged<AnyObject>.fromOpaque(rawTex).takeUnretainedValue() as? MTLTexture,
                  let commandQueue,
                  let drawable = view.currentDrawable,
                  let cmdBuf = commandQueue.makeCommandBuffer(),
                  let blit = cmdBuf.makeBlitCommandEncoder() else {
                return
            }

            let dstTex = drawable.texture
            let copyW = min(srcTex.width, dstTex.width)
            let copyH = min(srcTex.height, dstTex.height)
            if copyW > 0, copyH > 0 {
                blit.copy(
                    from: srcTex,
                    sourceSlice: 0,
                    sourceLevel: 0,
                    sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
                    sourceSize: MTLSize(width: copyW, height: copyH, depth: 1),
                    to: dstTex,
                    destinationSlice: 0,
                    destinationLevel: 0,
                    destinationOrigin: MTLOrigin(x: 0, y: 0, z: 0)
                )
            }
            blit.endEncoding()
            let useSyncTransaction = (view.layer as? CAMetalLayer)?.presentsWithTransaction ?? false
            if useSyncTransaction {
                cmdBuf.commit()
                cmdBuf.waitUntilScheduled()
                drawable.present()
            } else {
                cmdBuf.present(drawable)
                cmdBuf.commit()
            }

            lastRenderedMapPtr = mapPtr
            lastRenderedCamera = parent.camera
            lastRenderedGeoJson = lastGeoJson
            lastRenderedDrawableSize = view.drawableSize
            lastRenderedPixelRatio = mapPixelRatio
        }

        private func ensureMapConfigured(for view: MTKView) {
            let bounds = view.bounds.size
            guard bounds.width > 1.0, bounds.height > 1.0 else { return }
            let rawScale = view.window?.windowScene?.screen.scale
                ?? view.window?.screen.scale
                ?? view.traitCollection.displayScale
            let scale = min(max(rawScale > 0 ? rawScale : 2.0, 1.0), 2.0)
            let rawW = bounds.width * scale
            let rawH = bounds.height * scale
            let maxEdge: CGFloat = ProcessInfo.processInfo.physicalMemory < 4_500_000_000
                ? 2240.0
                : 2752.0
            let factor = min(maxEdge / max(rawW, rawH), 1.0)
            let w = UInt32(max((rawW * factor).rounded(), 1))
            let h = UInt32(max((rawH * factor).rounded(), 1))
            let effectiveRatio = min(max(Double(w) / Double(max(bounds.width, 1.0)), 0.5), 3.0)

            let desiredContentScale = CGFloat(effectiveRatio)
            let desiredDrawable = CGSize(width: Int(w), height: Int(h))
            let scaleDiff = abs(view.contentScaleFactor - desiredContentScale) > 0.005
            let metalLayer = view.layer as? CAMetalLayer
            let layerScaleDiff = metalLayer.map { abs($0.contentsScale - desiredContentScale) > 0.005 } ?? false
            let drawableDiff = abs(view.drawableSize.width - desiredDrawable.width) > 0.5
                || abs(view.drawableSize.height - desiredDrawable.height) > 0.5
            if scaleDiff || layerScaleDiff || drawableDiff {
                CATransaction.begin()
                CATransaction.setDisableActions(true)
                if scaleDiff {
                    view.contentScaleFactor = desiredContentScale
                }
                if let metalLayer, layerScaleDiff {
                    metalLayer.contentsScale = desiredContentScale
                }
                if drawableDiff {
                    view.drawableSize = desiredDrawable
                }
                CATransaction.commit()
            }

            if let existing = mapPtr {
                if w != mapPixelWidth || h != mapPixelHeight || abs(effectiveRatio - mapPixelRatio) > 0.005 {
                    if maplibre_visionos_resize(existing, w, h, Float(effectiveRatio)) {
                        self.mapPixelWidth = w
                        self.mapPixelHeight = h
                        self.mapPixelRatio = effectiveRatio
                        self.lastInteractionMediaTime = CACurrentMediaTime()
                    }
                }
                syncHostState()
                return
            }

            destroyMap()

            let geoJson = CoverageMapModel.geoJson(items: parent.items, selectedIds: parent.selectedIds)
            let proxyCfg = CoverageProxyBootstrap.basemapAndGlyphConfig()
            let styleJson = CoverageMapModel.buildStyleJson(
                basemapTileUrl: proxyCfg.tileUrl,
                basemapMaxZoom: proxyCfg.maxZoom,
                glyphsUrl: proxyCfg.glyphsUrl,
                initialGeoJson: geoJson,
                includeLabels: true
            )
            let cacheUrl = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            let cachePath = cacheUrl?.appendingPathComponent("maplibre-coverage-cache").path
                ?? NSTemporaryDirectory()
            try? FileManager.default.createDirectory(atPath: cachePath, withIntermediateDirectories: true)

            guard let created = styleJson.withCString({ styleCStr in
                cachePath.withCString { cacheCStr in
                    maplibre_visionos_create(styleCStr, w, h, cacheCStr)
                }
            }) else {
                return
            }
            maplibre_visionos_set_opaque_environment(created, true)
            maplibre_visionos_set_pixel_ratio(created, effectiveRatio)

            if let rawQueue = maplibre_visionos_command_queue(created),
               let mtlQueue = Unmanaged<AnyObject>.fromOpaque(rawQueue).takeUnretainedValue() as? MTLCommandQueue {
                self.commandQueue = mtlQueue
                view.device = mtlQueue.device
                if let metalLayer = view.layer as? CAMetalLayer {
                    metalLayer.contentsGravity = .center
                    metalLayer.contentsScale = desiredContentScale
                    metalLayer.presentsWithTransaction = true
                }
                view.drawableSize = desiredDrawable
            }
            self.mapPtr = created
            self.mapPixelWidth = w
            self.mapPixelHeight = h
            self.mapPixelRatio = effectiveRatio
            self.lastGeoJson = geoJson
            self.lastRenderedGeoJson = ""
            self.lastRenderedMapPtr = nil
            self.lastRenderedDrawableSize = .zero
            self.lastRenderedPixelRatio = 0.0
            self.lastInteractionMediaTime = CACurrentMediaTime()
        }
    }
}

/// A small `maplibre-rs` globe still of where items are, for a list row. Shows `fallback` until
/// rendered offline on the shared Metal snapshotter, and when items say nothing about where they are.
struct PadCoverageThumbnail<Fallback: View>: View {
    let items: [PadCoverageItem]
    @ViewBuilder let fallback: () -> Fallback
    @State private var image: UIImage?

    private static var size: CGSize { CGSize(width: 54, height: 38) }

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .frame(width: Self.size.width, height: Self.size.height)
                    .clipShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(.white.opacity(0.15)))
            } else {
                fallback().frame(width: Self.size.width, height: Self.size.height)
            }
        }
        .task(id: items) {
            let telling = items.count == 1 || CoverageArea.distinguish(items.map(\.area))
            guard telling && items.contains(where: { $0.area.isLocalized }) else {
                image = nil
                return
            }
            image = await MaplibreCoverageThumbnailRenderer.shared.snapshot(items: items.filter(\.area.isLocalized))
        }
    }
}

/// Shared offscreen `maplibre-rs` thumbnail renderer using one tiny `108×76` globe map and a
/// serial Metal queue.
private final class MaplibreCoverageThumbnailRenderer: @unchecked Sendable {
    static let shared = MaplibreCoverageThumbnailRenderer()

    private static let pixelWidth = 108
    private static let pixelHeight = 76
    private static let maxCacheEntries = 64

    private let serialQueue = DispatchQueue(label: "com.sokolysystems.coverage.thumbnail", qos: .utility)
    private var mapPtr: OpaquePointer?
    private var commandQueue: MTLCommandQueue?
    private var cache: [[PadCoverageItem]: UIImage] = [:]
    private var cacheOrder: [[PadCoverageItem]] = []

    func snapshot(items: [PadCoverageItem]) async -> UIImage? {
        guard !items.isEmpty else { return nil }
        return await withCheckedContinuation { continuation in
            serialQueue.async {
                let image = self.renderSync(items: items)
                continuation.resume(returning: image)
            }
        }
    }

    private func renderSync(items: [PadCoverageItem]) -> UIImage? {
        if let cached = cache[items] {
            return cached
        }
        guard ensureMap(), let mapPtr, let commandQueue else {
            return nil
        }

        let geoJson = CoverageMapModel.geoJson(items: items, selectedIds: [])
        _ = "coverage_areas".withCString { srcCStr in
            geoJson.withCString { jsonCStr in
                maplibre_visionos_set_geojson_source(mapPtr, srcCStr, jsonCStr)
            }
        }

        let cam = CoverageMapModel.orbitCamera(
            fitting: items.map(\.area),
            minZoom: 0.4,
            maxZoom: 5.5,
            zoomBias: -1.1
        )

        var lastTexPtr: UnsafeRawPointer?
        for frame in 0..<18 {
            lastTexPtr = maplibre_visionos_render_orbit(
                mapPtr,
                cam.latitude,
                cam.longitude,
                cam.zoom,
                0.0,
                0.0,
                0.0,
                Double(frame) * 0.016
            )
            if frame >= 3 && !maplibre_visionos_needs_redraw(mapPtr) {
                break
            }
            Thread.sleep(forTimeInterval: 0.008)
        }
        guard let lastTexPtr,
              let srcTex = Unmanaged<AnyObject>.fromOpaque(lastTexPtr).takeUnretainedValue() as? MTLTexture else {
            return nil
        }
        guard let image = readbackTexture(srcTex, commandQueue: commandQueue) else {
            return nil
        }

        if cache.count >= Self.maxCacheEntries, let oldest = cacheOrder.first {
            cacheOrder.removeFirst()
            cache.removeValue(forKey: oldest)
        }
        cache[items] = image
        cacheOrder.append(items)
        return image
    }

    private func ensureMap() -> Bool {
        if mapPtr != nil && commandQueue != nil {
            return true
        }
        let proxyCfg = CoverageProxyBootstrap.basemapAndGlyphConfig()
        let styleJson = CoverageMapModel.buildStyleJson(
            basemapTileUrl: proxyCfg.tileUrl,
            basemapMaxZoom: proxyCfg.maxZoom,
            glyphsUrl: proxyCfg.glyphsUrl,
            initialGeoJson: "{\"type\":\"FeatureCollection\",\"features\":[]}",
            includeLabels: false
        )
        let cacheUrl = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
        let cachePath = cacheUrl?.appendingPathComponent("maplibre-coverage-thumb-cache").path
            ?? NSTemporaryDirectory()
        try? FileManager.default.createDirectory(atPath: cachePath, withIntermediateDirectories: true)

        guard let created = styleJson.withCString({ styleCStr in
            cachePath.withCString { cacheCStr in
                maplibre_visionos_create(
                    styleCStr,
                    UInt32(Self.pixelWidth),
                    UInt32(Self.pixelHeight),
                    cacheCStr
                )
            }
        }) else {
            return false
        }
        maplibre_visionos_set_opaque_environment(created, true)
        maplibre_visionos_set_pixel_ratio(created, 2.0)

        guard let rawQueue = maplibre_visionos_command_queue(created),
              let mtlQueue = Unmanaged<AnyObject>.fromOpaque(rawQueue).takeUnretainedValue() as? MTLCommandQueue else {
            maplibre_visionos_destroy(created)
            return false
        }
        self.mapPtr = created
        self.commandQueue = mtlQueue
        return true
    }

    private func readbackTexture(_ srcTex: MTLTexture, commandQueue: MTLCommandQueue) -> UIImage? {
        let width = min(srcTex.width, Self.pixelWidth)
        let height = min(srcTex.height, Self.pixelHeight)
        guard width > 0, height > 0 else { return nil }
        let alignedBytesPerRow = ((width * 4 + 255) / 256) * 256
        let byteCount = alignedBytesPerRow * height
        guard let staging = commandQueue.device.makeBuffer(length: byteCount, options: .storageModeShared),
              let cmdBuf = commandQueue.makeCommandBuffer(),
              let blit = cmdBuf.makeBlitCommandEncoder() else {
            return nil
        }
        blit.copy(
            from: srcTex,
            sourceSlice: 0,
            sourceLevel: 0,
            sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
            sourceSize: MTLSize(width: width, height: height, depth: 1),
            to: staging,
            destinationOffset: 0,
            destinationBytesPerRow: alignedBytesPerRow,
            destinationBytesPerImage: byteCount
        )
        blit.endEncoding()
        cmdBuf.commit()
        cmdBuf.waitUntilCompleted()

        let data = Data(bytes: staging.contents(), count: byteCount)
        guard let provider = CGDataProvider(data: data as CFData) else { return nil }
        let bitmapInfo = CGBitmapInfo(
            rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
        )
        guard let cgImage = CGImage(
            width: width,
            height: height,
            bitsPerComponent: 8,
            bitsPerPixel: 32,
            bytesPerRow: alignedBytesPerRow,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: bitmapInfo,
            provider: provider,
            decode: nil,
            shouldInterpolate: true,
            intent: .defaultIntent
        ) else {
            return nil
        }
        return UIImage(cgImage: cgImage, scale: 2.0, orientation: .up)
    }
}
