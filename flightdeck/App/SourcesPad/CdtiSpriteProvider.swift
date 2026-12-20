import CoreGraphics
import Darwin
import FlightDeckKit
import Foundation

/// Thin iPad C-ABI adapter delegating all vector sprite drawing to `FlightDeckKit.CdtiSpriteProvider`
/// so `FlightDeckPad` and `FlightDeckXR` share a single source of truth with zero duplicated drawing code.
enum CdtiSpriteProvider {
    static func register(on mapPtr: OpaquePointer) {
        let pairs: [(String, MaplibreVisionOSImageCallback)] = [
            ("cdti", cdtiIconBridgeCallback),
            ("cdti_tag", cdtiTagBridgeCallback),
            ("aero", aeroIconBridgeCallback),
            ("aero_tag", aeroTagBridgeCallback),
            ("surf_badge", airportSurfaceBadgeCallback),
            ("airspace_tag", airspaceTagBridgeCallback),
        ]
        for (ns, cb) in pairs {
            _ = ns.withCString { nsPtr in
                "v1".withCString { genPtr in
                    maplibre_visionos_register_image_provider(mapPtr, nsPtr, genPtr, cb, nil)
                }
            }
        }
    }

    static func colorRgb(for threat: String) -> (CGFloat, CGFloat, CGFloat) {
        FlightDeckKit.CdtiSpriteProvider.colorRgb(for: threat)
    }

    static func haloColor() -> CGColor {
        FlightDeckKit.CdtiSpriteProvider.haloColor()
    }

    static func exportStraightRgba(
        from ctx: CGContext,
        width: Int,
        height: Int,
        scale: Float,
        anchor: CGPoint?,
        into outImage: UnsafeMutablePointer<MaplibreVisionOSImage>
    ) -> Int32 {
        guard let sprite = FlightDeckKit.CdtiSpriteProvider.exportStraightRgbaBytes(
            from: ctx,
            width: width,
            height: height,
            scale: scale,
            anchor: anchor
        ) else {
            return MAPLIBRE_VISIONOS_IMAGE_FAILED
        }
        return writeRenderedSprite(sprite, into: outImage)
    }

    fileprivate static func dispatchSprite(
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
        return writeRenderedSprite(sprite, into: outPtr)
    }

    private static func writeRenderedSprite(
        _ sprite: RenderedSpriteImage,
        into outImage: UnsafeMutablePointer<MaplibreVisionOSImage>
    ) -> Int32 {
        guard !sprite.rgba.isEmpty, let rawOut = malloc(sprite.rgba.count) else {
            return MAPLIBRE_VISIONOS_IMAGE_FAILED
        }
        sprite.rgba.withUnsafeBytes { rawBuf in
            if let base = rawBuf.baseAddress {
                memcpy(rawOut, base, sprite.rgba.count)
            }
        }
        outImage.pointee.width = UInt32(sprite.width)
        outImage.pointee.height = UInt32(sprite.height)
        outImage.pointee.rgba = UnsafePointer(rawOut.assumingMemoryBound(to: UInt8.self))
        outImage.pointee.release_context = rawOut
        outImage.pointee.release = cdtiFreeBuffer
        outImage.pointee.pixel_ratio = sprite.pixelRatio
        outImage.pointee.has_anchor = sprite.hasAnchor
        outImage.pointee.anchor_x = sprite.anchorX
        outImage.pointee.anchor_y = sprite.anchorY
        return MAPLIBRE_VISIONOS_IMAGE_READY
    }
}

private let cdtiFreeBuffer: @convention(c) (UnsafeMutableRawPointer?) -> Void = { ptr in
    if let ptr { free(ptr) }
}

private let cdtiIconBridgeCallback: MaplibreVisionOSImageCallback = { _, idPtr, rawRatio, outPtr in
    CdtiSpriteProvider.dispatchSprite(namespace: "cdti", idPtr: idPtr, rawRatio: rawRatio, outPtr: outPtr)
}

private let cdtiTagBridgeCallback: MaplibreVisionOSImageCallback = { _, idPtr, rawRatio, outPtr in
    CdtiSpriteProvider.dispatchSprite(namespace: "cdti_tag", idPtr: idPtr, rawRatio: rawRatio, outPtr: outPtr)
}

private let aeroIconBridgeCallback: MaplibreVisionOSImageCallback = { _, idPtr, rawRatio, outPtr in
    CdtiSpriteProvider.dispatchSprite(namespace: "aero", idPtr: idPtr, rawRatio: rawRatio, outPtr: outPtr)
}

private let aeroTagBridgeCallback: MaplibreVisionOSImageCallback = { _, idPtr, rawRatio, outPtr in
    CdtiSpriteProvider.dispatchSprite(namespace: "aero_tag", idPtr: idPtr, rawRatio: rawRatio, outPtr: outPtr)
}

private let airspaceTagBridgeCallback: MaplibreVisionOSImageCallback = { _, idPtr, rawRatio, outPtr in
    CdtiSpriteProvider.dispatchSprite(namespace: "airspace_tag", idPtr: idPtr, rawRatio: rawRatio, outPtr: outPtr)
}
