import FlightDeckKit
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit

// MARK: - Tap, drag and pinch

extension MaplibreCoverageMetalView.Coordinator: UIGestureRecognizerDelegate {
    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        // Do not share gestures with parent SwiftUI List vertical scroll recognizer so
        // dragging the globe feels responsive and never jumps the page.
        otherGestureRecognizer.view === gestureRecognizer.view
            && (gestureRecognizer is UIPinchGestureRecognizer || otherGestureRecognizer is UIPinchGestureRecognizer)
    }

    @objc func handleTap(_ gr: UITapGestureRecognizer) {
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

    @objc func handlePan(_ gr: UIPanGestureRecognizer) {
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

    @objc func handlePinch(_ gr: UIPinchGestureRecognizer) {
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
}
