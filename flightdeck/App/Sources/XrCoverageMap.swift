import CoreGraphics
import FlightDeckKit
import Foundation
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit

/// Visual styling for coverage states on the visionOS `maplibre-rs` region selector.
extension CoverageMapState {
    var xrFill: Color {
        switch self {
        case .available: .white.opacity(0.10)
        case .downloading: .blue.opacity(0.35)
        case .installed: .green.opacity(0.35)
        case .failed: .red.opacity(0.35)
        }
    }

    var xrStroke: Color {
        switch self {
        case .available: .white.opacity(0.55)
        case .downloading: .blue
        case .installed: .green
        case .failed: .red
        }
    }
}

/// Explicit camera framing request for ``XrCoverageMap``.
struct XrCoverageFocusRequest: Equatable {
    let token: UUID
    let areas: [CoverageArea]

    init(areas: [CoverageArea]) {
        self.token = UUID()
        self.areas = areas
    }
}

/// Lightweight globe pose mirror of `MaplibreVisionOSGlobePose` for `XrCoverageMap`.
private struct XrCoverageGlobePose: Equatable {
    var targetX: Double
    var targetY: Double
    var targetZ: Double
    var targetElevationMeters: Double
    var orientW: Double
    var orientX: Double
    var orientY: Double
    var orientZ: Double
    var distanceMeters: Double
    var equatorialZoom: Double

    init(cPose: MaplibreVisionOSGlobePose) {
        self.targetX = cPose.target_x
        self.targetY = cPose.target_y
        self.targetZ = cPose.target_z
        self.targetElevationMeters = cPose.target_elevation_meters
        self.orientW = cPose.orient_w
        self.orientX = cPose.orient_x
        self.orientY = cPose.orient_y
        self.orientZ = cPose.orient_z
        self.distanceMeters = cPose.distance_meters
        self.equatorialZoom = cPose.equatorial_zoom
    }

    func cStruct(camera: XrCoverageCameraState) -> MaplibreVisionOSGlobePose {
        MaplibreVisionOSGlobePose(
            target_x: targetX,
            target_y: targetY,
            target_z: targetZ,
            target_elevation_meters: targetElevationMeters,
            orient_w: orientW,
            orient_x: orientX,
            orient_y: orientY,
            orient_z: orientZ,
            distance_meters: distanceMeters,
            center_lat: camera.latitude,
            center_lon: camera.longitude,
            style_zoom: camera.zoom,
            pitch_deg: camera.pitchDeg,
            bearing_deg: camera.bearingDeg,
            equatorial_zoom: equatorialZoom
        )
    }
}

private struct XrCoverageCameraState: Equatable {
    var latitude: Double
    var longitude: Double
    var zoom: Double
    var pitchDeg: Double = 0.0
    var bearingDeg: Double = 0.0
    var centerElevationMeters: Double = 0.0
    var globePose: XrCoverageGlobePose? = nil
}

/// Ensures bundled offline basemap/glyphs are wired onto `AeroChartTileProxy.shared` and falls back
/// directly to `pmtiles://file://` when the loopback proxy is unavailable.
private enum XrCoverageProxyBootstrap {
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

/// Interactive `maplibre-rs` Metal globe on visionOS matching iPad's terrain region selector.
/// Pinch to zoom, drag to pan, and tap regions to toggle membership in `selectedIds`.
struct XrCoverageMap: View {
    let items: [CoverageMapItem]
    @Binding var selectedIds: Set<String>
    var focusRequest: XrCoverageFocusRequest? = nil

    @State private var camera: XrCoverageCameraState
    @State private var hasInitializedCamera = false

    init(
        items: [CoverageMapItem],
        selectedIds: Binding<Set<String>>,
        focusRequest: XrCoverageFocusRequest? = nil
    ) {
        self.items = items
        self._selectedIds = selectedIds
        self.focusRequest = focusRequest
        let fitted = CoverageMapModel.orbitCamera(fitting: items.map(\.area))
        self._camera = State(
            initialValue: XrCoverageCameraState(
                latitude: fitted.latitude,
                longitude: fitted.longitude,
                zoom: fitted.zoom
            )
        )
    }

    var body: some View {
        ZStack {
            XrMaplibreCoverageMetalView(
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
        camera.globePose = nil
    }
}

private struct XrMaplibreCoverageMetalView: UIViewRepresentable {
    let items: [CoverageMapItem]
    @Binding var selectedIds: Set<String>
    @Binding var camera: XrCoverageCameraState

    func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    func makeUIView(context: Context) -> MTKView {
        let view = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
        view.colorPixelFormat = .bgra8Unorm
        view.framebufferOnly = false
        view.autoResizeDrawable = true
        view.preferredFramesPerSecond = 60
        view.isPaused = false
        view.enableSetNeedsDisplay = false
        view.isOpaque = true
        view.clearColor = MTLClearColor(red: 0.03, green: 0.06, blue: 0.10, alpha: 1.0)
        view.backgroundColor = UIColor(red: 0.03, green: 0.06, blue: 0.10, alpha: 1.0)
        context.coordinator.attach(to: view)
        return view
    }

    func updateUIView(_ uiView: MTKView, context: Context) {
        context.coordinator.parent = self
        context.coordinator.metalView = uiView
        context.coordinator.syncHostState()
    }

    static func dismantleUIView(_ uiView: MTKView, coordinator: Coordinator) {
        uiView.delegate = nil
        uiView.isPaused = true
        coordinator.destroyMap()
    }

    @MainActor
    final class Coordinator: NSObject, MTKViewDelegate, UIGestureRecognizerDelegate {
        var parent: XrMaplibreCoverageMetalView
        weak var metalView: MTKView?

        private var mapPtr: OpaquePointer?
        private var commandQueue: MTLCommandQueue?
        private var mapPixelWidth: UInt32 = 0
        private var mapPixelHeight: UInt32 = 0
        private var mapPixelRatio: Double = 0.0
        private var lastGeoJson = ""
        private var lastRenderedCamera: XrCoverageCameraState?
        private var lastRenderedGeoJson = ""
        private var lastRenderedMapPtr: OpaquePointer?
        private var lastRenderedDrawableSize: CGSize = .zero
        private var lastInteractionMediaTime: CFTimeInterval = CACurrentMediaTime()
        private let startMediaTime: CFTimeInterval = CACurrentMediaTime()

        private var hasPanAnchor = false
        private var panStartedOnGlobe = false
        private var panAnchorLat = 0.0
        private var panAnchorLon = 0.0
        private var panAnchorElev = 0.0
        private var lastPanPoint: CGPoint = .zero
        private var lastPinchScale: CGFloat = 1.0
        private var isGesturing = false

        init(parent: XrMaplibreCoverageMetalView) {
            self.parent = parent
            super.init()
        }

        func attach(to view: MTKView) {
            metalView = view
            view.delegate = self

            let pan = UIPanGestureRecognizer(target: self, action: #selector(handlePan(_:)))
            pan.minimumNumberOfTouches = 1
            pan.maximumNumberOfTouches = 1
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
        }

        func syncHostState() {
            lastInteractionMediaTime = CACurrentMediaTime()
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
            otherGestureRecognizer.view === gestureRecognizer.view
                && (gestureRecognizer is UIPinchGestureRecognizer || otherGestureRecognizer is UIPinchGestureRecognizer)
        }

        private func applyGlobePose(_ cPose: MaplibreVisionOSGlobePose) {
            parent.camera.latitude = cPose.center_lat
            parent.camera.longitude = cPose.center_lon
            parent.camera.zoom = cPose.style_zoom
            parent.camera.pitchDeg = 0.0
            parent.camera.bearingDeg = 0.0
            parent.camera.centerElevationMeters = cPose.target_elevation_meters
            parent.camera.globePose = XrCoverageGlobePose(cPose: cPose)
        }

        @objc private func handleTap(_ gr: UITapGestureRecognizer) {
            guard gr.state == .ended, let mapPtr, let view = gr.view else { return }
            lastInteractionMediaTime = CACurrentMediaTime()
            let pt = gr.location(in: view)
            var lat = 0.0
            var lon = 0.0
            var elev = 0.0
            guard maplibre_visionos_screen_to_ground(mapPtr, Double(pt.x), Double(pt.y), &lat, &lon, &elev),
                  lat.isFinite, lon.isFinite,
                  let hit = CoverageArea.hit(parent.items.map(\.area), latitude: lat, longitude: lon) else {
                return
            }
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
                parent.camera.zoom = min(max(parent.camera.zoom + log2(max(stepScale, 0.05)), 0.5), 8.5)
            default:
                isGesturing = false
            }
        }

        func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

        func draw(in view: MTKView) {
            guard view.bounds.width > 1.0, view.bounds.height > 1.0 else { return }
            ensureMapConfigured(for: view)
            guard let mapPtr else { return }
            let nowMedia = CACurrentMediaTime()
            let hasReadyWork = maplibre_visionos_has_ready_work(mapPtr)
            let stillLoading = hasReadyWork || maplibre_visionos_needs_redraw(mapPtr)
            let stateChanged = lastRenderedMapPtr != mapPtr
                || lastRenderedCamera != parent.camera
                || lastRenderedGeoJson != lastGeoJson
                || abs(lastRenderedDrawableSize.width - view.drawableSize.width) > 0.5
                || abs(lastRenderedDrawableSize.height - view.drawableSize.height) > 0.5
            let settleWindow = (nowMedia - lastInteractionMediaTime) < 0.35

            let shouldRender = isGesturing || stateChanged || hasReadyWork || settleWindow
            let desiredFps = shouldRender ? 60 : (stillLoading ? 12 : 4)
            if view.preferredFramesPerSecond != desiredFps {
                view.preferredFramesPerSecond = desiredFps
            }
            guard shouldRender else { return }

            let elapsed = max(nowMedia - startMediaTime, 0.0)
            let rawTexOpt: UnsafeRawPointer?
            if let gPose = parent.camera.globePose {
                var cPose = gPose.cStruct(camera: parent.camera)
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
            cmdBuf.present(drawable)
            cmdBuf.commit()

            lastRenderedMapPtr = mapPtr
            lastRenderedCamera = parent.camera
            lastRenderedGeoJson = lastGeoJson
            lastRenderedDrawableSize = view.drawableSize
        }

        private func ensureMapConfigured(for view: MTKView) {
            let bounds = view.bounds.size
            guard bounds.width > 1.0, bounds.height > 1.0 else { return }
            let scale = min(max(view.traitCollection.displayScale > 0 ? view.traitCollection.displayScale : 2.0, 1.0), 2.0)
            let w = UInt32(max(min((bounds.width * scale).rounded(), 1920.0), 1.0))
            let h = UInt32(max(min((bounds.height * scale).rounded(), 1920.0), 1.0))
            let effectiveRatio = min(max(Double(w) / Double(max(bounds.width, 1.0)), 0.5), 3.0)

            if let existing = mapPtr {
                if w != mapPixelWidth || h != mapPixelHeight || abs(effectiveRatio - mapPixelRatio) > 0.005 {
                    if maplibre_visionos_resize(existing, w, h, Float(effectiveRatio)) {
                        mapPixelWidth = w
                        mapPixelHeight = h
                        mapPixelRatio = effectiveRatio
                        lastInteractionMediaTime = CACurrentMediaTime()
                    }
                }
                syncHostState()
                return
            }

            destroyMap()
            let geoJson = CoverageMapModel.geoJson(items: parent.items, selectedIds: parent.selectedIds)
            let proxyCfg = XrCoverageProxyBootstrap.basemapAndGlyphConfig()
            let styleJson = CoverageMapModel.buildStyleJson(
                basemapTileUrl: proxyCfg.tileUrl,
                basemapMaxZoom: proxyCfg.maxZoom,
                glyphsUrl: proxyCfg.glyphsUrl,
                initialGeoJson: geoJson,
                includeLabels: true
            )
            let cacheUrl = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first
            let cachePath = cacheUrl?.appendingPathComponent("maplibre-xr-coverage-cache").path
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
                commandQueue = mtlQueue
                view.device = mtlQueue.device
            }
            mapPtr = created
            mapPixelWidth = w
            mapPixelHeight = h
            mapPixelRatio = effectiveRatio
            lastGeoJson = geoJson
            lastRenderedGeoJson = ""
            lastRenderedMapPtr = nil
            lastRenderedDrawableSize = .zero
            lastInteractionMediaTime = CACurrentMediaTime()
        }
    }
}
