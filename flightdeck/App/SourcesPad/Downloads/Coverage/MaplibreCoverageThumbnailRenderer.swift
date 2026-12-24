import CoreGraphics
import FlightDeckKit
import Foundation
import Metal
import UIKit

/// Shared offscreen `maplibre-rs` thumbnail renderer using one tiny `108×76` globe map and a
/// serial Metal queue.
final class MaplibreCoverageThumbnailRenderer: @unchecked Sendable {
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
        guard !items.isEmpty, await PadMapGpuAccess.isAllowed else { return nil }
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
