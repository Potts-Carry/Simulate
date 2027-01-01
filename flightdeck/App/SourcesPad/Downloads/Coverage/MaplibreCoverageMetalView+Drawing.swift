import FlightDeckKit
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit

extension MaplibreCoverageMetalView.Coordinator: MTKViewDelegate {
    func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}

    func draw(in view: MTKView) {
        guard PadMapGpuAccess.isAllowed else { return }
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
            || lastRenderedContent != contentRevision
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
        lastRenderedContent = contentRevision
        lastRenderedDrawableSize = view.drawableSize
        lastRenderedPixelRatio = mapPixelRatio
    }
}
