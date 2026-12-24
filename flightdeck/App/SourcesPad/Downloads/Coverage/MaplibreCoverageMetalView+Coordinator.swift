import FlightDeckKit
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit

extension MaplibreCoverageMetalView {
    /// Owns the map, and hands taps and drags to it. Its state is shared by the files that draw,
    /// size and move the map.
    @MainActor
    final class Coordinator: NSObject {
        var parent: MaplibreCoverageMetalView
        weak var hostView: PadMapHostView?
        weak var metalView: MTKView?

        var mapPtr: OpaquePointer?
        var commandQueue: MTLCommandQueue?
        var mapPixelWidth: UInt32 = 0
        var mapPixelHeight: UInt32 = 0
        var mapPixelRatio: Double = 0.0
        var lastGeoJson: String = ""
        var lastRenderedCamera: OrbitCameraState?
        var lastRenderedGeoJson: String = ""
        var lastRenderedMapPtr: OpaquePointer?
        var lastRenderedDrawableSize: CGSize = .zero
        var lastRenderedPixelRatio: Double = 0.0
        var lastInteractionMediaTime: CFTimeInterval = CACurrentMediaTime()
        let startMediaTime: CFTimeInterval = CACurrentMediaTime()
        var lastSyncDrawMediaTime: CFTimeInterval = -100.0
        var isPerformingSyncDraw = false

        var hasPanAnchor = false
        var panStartedOnGlobe = false
        var panAnchorLat = 0.0
        var panAnchorLon = 0.0
        var panAnchorElev = 0.0
        var lastPanPoint: CGPoint = .zero
        var lastPinchScale: CGFloat = 1.0
        var isGesturing = false

        func applyGlobePose(_ cPose: MaplibreVisionOSGlobePose) {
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
            // The first frame back in the foreground takes the size the canvas has by then.
            guard PadMapGpuAccess.isAllowed else { return }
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
    }
}
