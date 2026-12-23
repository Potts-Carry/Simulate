import FlightDeckKit
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit

extension MaplibreCoverageMetalView.Coordinator {
    /// Creates the map, or fits it to the size and scale of the view.
    func ensureMapConfigured(for view: MTKView) {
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
