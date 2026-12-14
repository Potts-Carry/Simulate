import CoreGraphics
import CoreText
import FlightDeckKit
import Foundation

#if canImport(UIKit)
import UIKit
#endif

/// Briefing map symbols drawn on demand for `maplibre_visionos` (namespace `"brief"`,
/// design-briefing-map §5.2). Ids come from `BriefingGeoJsonBuilder`:
/// - `<severity>|<count>|<ddntm 0/1>`: airport badge, a rounded tag with the NOTAM count on a
///   severity fill, dark casing and drop shadow; a `ddntm` entry adds a thick red border.
/// - `diamond|<severity>`: obstacle / NAVAID / PIREP diamond.
enum BriefingSpriteProvider {
    static let namespace = "brief"

    static func register(on mapPtr: OpaquePointer) {
        _ = namespace.withCString { ns in
            "v1".withCString { gen in
                maplibre_visionos_register_image_provider(mapPtr, ns, gen, briefingSpriteCallback, nil)
            }
        }
    }

    /// Fill per severity. Advisory is slate, not the blue of class B airspace labels.
    static func fill(_ severity: String) -> CGColor {
        switch severity {
        case "warning": AvionicsColorSystem.warning.cgColor
        case "caution": AvionicsColorSystem.caution.cgColor
        default: CGColor(srgbRed: 0.55, green: 0.60, blue: 0.68, alpha: 1)
        }
    }

    /// Text on the fill: dark on amber and slate, white on red.
    static func ink(_ severity: String) -> CGColor {
        severity == "warning"
            ? CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1)
            : CGColor(srgbRed: 0.04, green: 0.05, blue: 0.07, alpha: 1)
    }
}

private extension AvionicsRgb {
    var cgColor: CGColor {
        CGColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1)
    }
}

let briefingSpriteCallback: MaplibreVisionOSImageCallback = { _, idPtr, rawRatio, outPtr in
    guard let idPtr, let outPtr else { return MAPLIBRE_VISIONOS_IMAGE_FAILED }
    let parts = String(cString: idPtr).split(separator: "|").map(String.init)
    let scale = min(max(rawRatio, 2.0), 3.0)
    let s = CGFloat(scale)
    if parts.count == 2, parts[0] == "diamond" {
        return drawBriefingDiamond(severity: parts[1], s: s, scale: scale, into: outPtr)
    }
    guard parts.count == 3, let count = Int(parts[1]) else { return MAPLIBRE_VISIONOS_IMAGE_ABSENT }
    return drawBriefingBadge(severity: parts[0], count: count, ddntm: parts[2] == "1", s: s, scale: scale, into: outPtr)
}

private func briefingContext(width: Int, height: Int) -> CGContext? {
    let ctx = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    )
    ctx?.clear(CGRect(x: 0, y: 0, width: width, height: height))
    ctx?.setAllowsAntialiasing(true)
    ctx?.setShouldAntialias(true)
    return ctx
}

private func drawBriefingBadge(
    severity: String, count: Int, ddntm: Bool, s: CGFloat, scale: Float,
    into outPtr: UnsafeMutablePointer<MaplibreVisionOSImage>
) -> Int32 {
    let text = count > 99 ? "99+" : "\(count)"
    let fontSize = 15 * s
    #if canImport(UIKit)
    let uiFont = UIFont.monospacedDigitSystemFont(ofSize: fontSize, weight: .heavy)
    let ctFont = CTFontCreateWithFontDescriptor(uiFont.fontDescriptor as CTFontDescriptor, fontSize, nil)
    #else
    let ctFont = CTFontCreateWithName("Helvetica-Bold" as CFString, fontSize, nil)
    #endif
    let attrs: [NSAttributedString.Key: Any] = [
        NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
        NSAttributedString.Key(kCTForegroundColorAttributeName as String): BriefingSpriteProvider.ink(severity),
    ]
    let line = CTLineCreateWithAttributedString(CFAttributedStringCreate(nil, text as CFString, attrs as CFDictionary)!)
    var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
    let textW = ceil(CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, &leading)))

    // Body: at least a circle, wider for two or three digits; a pointer below marks the airport.
    let bodyH = 26 * s
    let bodyW = max(bodyH, textW + 14 * s)
    let pointer = 6 * s
    let border = (ddntm ? 3.2 : 2.0) * s
    let shadow = 3 * s
    let pad = border + shadow
    let w = Int(ceil(bodyW + 2 * pad))
    let h = Int(ceil(bodyH + pointer + 2 * pad))
    guard let ctx = briefingContext(width: w, height: h) else { return MAPLIBRE_VISIONOS_IMAGE_FAILED }

    // CoreGraphics origin is bottom-left: the pointer tip sits at the bottom of the image.
    let body = CGRect(x: pad, y: pad + pointer, width: bodyW, height: bodyH)
    let path = CGMutablePath()
    path.addRoundedRect(in: body, cornerWidth: bodyH / 2, cornerHeight: bodyH / 2)
    path.move(to: CGPoint(x: body.midX - pointer, y: body.minY + 0.5))
    path.addLine(to: CGPoint(x: body.midX, y: pad))
    path.addLine(to: CGPoint(x: body.midX + pointer, y: body.minY + 0.5))
    path.closeSubpath()

    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -1.2 * s), blur: shadow, color: CGColor(gray: 0, alpha: 0.7))
    ctx.addPath(path)
    ctx.setFillColor(BriefingSpriteProvider.fill(severity))
    ctx.fillPath()
    ctx.restoreGState()

    ctx.addPath(path)
    ctx.setLineJoin(.round)
    ctx.setLineWidth(border)
    ctx.setStrokeColor(ddntm
        ? AvionicsColorSystem.warning.cgColorDarkened
        : CGColor(srgbRed: 0.04, green: 0.05, blue: 0.07, alpha: 0.95))
    ctx.strokePath()

    ctx.textMatrix = .identity
    ctx.textPosition = CGPoint(x: body.midX - textW / 2, y: body.midY - (ascent - descent) / 2)
    CTLineDraw(line, ctx)

    // Anchor at the pointer tip so the badge stands on the airport.
    return CdtiSpriteProvider.exportStraightRgba(
        from: ctx, width: w, height: h, scale: scale,
        anchor: CGPoint(x: CGFloat(w) / 2, y: CGFloat(h) - pad), into: outPtr
    )
}

private func drawBriefingDiamond(
    severity: String, s: CGFloat, scale: Float,
    into outPtr: UnsafeMutablePointer<MaplibreVisionOSImage>
) -> Int32 {
    let half = 7 * s
    let pad = 2.5 * s
    let size = Int(ceil(2 * (half + pad)))
    guard let ctx = briefingContext(width: size, height: size) else { return MAPLIBRE_VISIONOS_IMAGE_FAILED }
    let c = CGFloat(size) / 2
    let path = CGMutablePath()
    path.move(to: CGPoint(x: c, y: c + half))
    path.addLine(to: CGPoint(x: c + half, y: c))
    path.addLine(to: CGPoint(x: c, y: c - half))
    path.addLine(to: CGPoint(x: c - half, y: c))
    path.closeSubpath()
    ctx.addPath(path)
    ctx.setFillColor(BriefingSpriteProvider.fill(severity))
    ctx.fillPath()
    ctx.addPath(path)
    ctx.setLineWidth(1.6 * s)
    ctx.setStrokeColor(CGColor(srgbRed: 0.04, green: 0.05, blue: 0.07, alpha: 0.95))
    ctx.strokePath()
    return CdtiSpriteProvider.exportStraightRgba(from: ctx, width: size, height: size, scale: scale, anchor: nil, into: outPtr)
}

private extension AvionicsRgb {
    /// A deeper red for the `ddntm` border so it reads against the red fill too.
    var cgColorDarkened: CGColor {
        CGColor(srgbRed: CGFloat(r) / 255 * 0.62, green: CGFloat(g) / 255 * 0.3, blue: CGFloat(b) / 255 * 0.3, alpha: 1)
    }
}
