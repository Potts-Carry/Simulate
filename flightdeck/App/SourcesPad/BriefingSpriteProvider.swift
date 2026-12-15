import CoreGraphics
import CoreText
import FlightDeckKit
import Foundation

#if canImport(UIKit)
import UIKit
#endif

/// Briefing map symbols drawn on demand for `maplibre_visionos` (namespace `"brief"`,
/// design-briefing-map §5.2). Ids come from `BriefingGeoJsonBuilder`:
/// - `<severity>|<attention>|<other>|<ddntm 0/1>`: airport badge, a rounded tag with the warning +
///   caution count on a severity fill, dark casing and drop shadow, plus a small grey `+N` pill for
///   the advisories; an advisory-only airport gets a small grey tag with its count. A `ddntm`
///   entry adds a thick red border.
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

/// Crisp IAC-style crimson X with white/dark halo casing for closed runway ends & midpoint.
private func drawRunwayClosedX(
    s: CGFloat, scale: Float,
    into outPtr: UnsafeMutablePointer<MaplibreVisionOSImage>
) -> Int32 {
    let half = 10 * s
    let size = Int(ceil(2 * half + 8 * s))
    guard let ctx = briefingContext(width: size, height: size) else { return MAPLIBRE_VISIONOS_IMAGE_FAILED }
    let c = CGFloat(size) / 2
    let path = CGMutablePath()
    path.move(to: CGPoint(x: c - half, y: c - half))
    path.addLine(to: CGPoint(x: c + half, y: c + half))
    path.move(to: CGPoint(x: c - half, y: c + half))
    path.addLine(to: CGPoint(x: c + half, y: c - half))
    ctx.setLineCap(.round)
    ctx.addPath(path)
    ctx.setLineWidth(8.5 * s)
    ctx.setStrokeColor(CGColor(srgbRed: 0.04, green: 0.05, blue: 0.07, alpha: 0.96))
    ctx.strokePath()
    ctx.addPath(path)
    ctx.setLineWidth(6 * s)
    ctx.setStrokeColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 0.92))
    ctx.strokePath()
    ctx.addPath(path)
    ctx.setLineWidth(4.2 * s)
    ctx.setStrokeColor(BriefingSpriteProvider.fill("warning"))
    ctx.strokePath()
    return CdtiSpriteProvider.exportStraightRgba(from: ctx, width: size, height: size, scale: scale, anchor: nil, into: outPtr)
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
    if parts == ["rwyx"] {
        return drawRunwayClosedX(s: s, scale: scale, into: outPtr)
    }
    if parts.count == 2, parts[0] == "diamond" {
        return drawBriefingDiamond(severity: parts[1], s: s, scale: scale, into: outPtr)
    }
    guard parts.count == 4, let attention = Int(parts[1]), let other = Int(parts[2]) else {
        return MAPLIBRE_VISIONOS_IMAGE_ABSENT
    }
    return drawBriefingBadge(
        severity: parts[0], attention: attention, other: other, ddntm: parts[3] == "1",
        s: s, scale: scale, into: outPtr
    )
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
    severity: String, attention: Int, other: Int, ddntm: Bool, s: CGFloat, scale: Float,
    into outPtr: UnsafeMutablePointer<MaplibreVisionOSImage>
) -> Int32 {
    // Measure in points, draw in pixels.
    let layout = BriefingBadgeLayout(attention: attention, other: other, ddntm: ddntm)
    let w = Int(ceil(layout.size.width * s))
    let h = Int(ceil(layout.size.height * s))
    guard let ctx = briefingContext(width: w, height: h) else { return MAPLIBRE_VISIONOS_IMAGE_FAILED }
    // CoreGraphics is y-up; the layout is y-down like UIKit.
    ctx.translateBy(x: 0, y: CGFloat(h))
    ctx.scaleBy(x: s, y: -s)
    UIGraphicsPushContext(ctx)
    layout.draw(in: ctx, origin: .zero, severity: severity)
    UIGraphicsPopContext()
    return CdtiSpriteProvider.exportStraightRgba(
        from: ctx, width: w, height: h, scale: scale,
        anchor: CGPoint(x: layout.tip.x * s, y: layout.tip.y * s), into: outPtr
    )
}

/// Geometry and drawing of one airport badge, shared by the 2D sprite and the SVS overlay.
/// Coordinates are points, y down; `tip` is the pointer tip that stands on the airport.
struct BriefingBadgeLayout {
    let attention: Int
    let other: Int
    let ddntm: Bool
    var scale: CGFloat = 1

    /// Advisory-only airports are drawn smaller and grey: there is nothing to act on.
    private var minor: Bool { attention == 0 }
    private var k: CGFloat { scale * (minor ? 0.72 : 1) }
    private var mainText: String { Self.countText(minor ? other : attention) }
    private var plusText: String? { !minor && other > 0 ? "+" + Self.countText(other) : nil }
    private var mainFont: UIFont { .monospacedDigitSystemFont(ofSize: 15 * k, weight: .heavy) }
    private var plusFont: UIFont { .monospacedDigitSystemFont(ofSize: 10.5 * scale, weight: .bold) }
    private var border: CGFloat { (ddntm ? 3.2 : 2.0) * k }
    private var shadow: CGFloat { 3 * scale }
    private var pad: CGFloat { border + shadow }
    private var bodyH: CGFloat { 26 * k }
    private var bodyW: CGFloat {
        max(bodyH, (mainText as NSString).size(withAttributes: [.font: mainFont]).width + 14 * k)
    }
    private var pointer: CGFloat { 6 * k }
    private var plusSize: CGSize {
        guard let plusText else { return .zero }
        let t = (plusText as NSString).size(withAttributes: [.font: plusFont])
        return CGSize(width: t.width + 9 * scale, height: 16 * scale)
    }

    var size: CGSize {
        let plusW = plusText == nil ? 0 : plusSize.width - 4 * scale
        return CGSize(width: bodyW + plusW + 2 * pad, height: bodyH + pointer + 2 * pad)
    }

    var tip: CGPoint { CGPoint(x: pad + bodyW / 2, y: pad + bodyH + pointer) }

    static func countText(_ n: Int) -> String { n > 99 ? "99+" : "\(n)" }

    func fill(_ severity: String) -> UIColor {
        minor ? UIColor(red: 0.55, green: 0.60, blue: 0.68, alpha: 1) : UIColor(cgColor: BriefingSpriteProvider.fill(severity))
    }

    /// Draws with the top-left of `size` at `origin`.
    func draw(in ctx: CGContext, origin: CGPoint, severity: String) {
        let body = CGRect(x: origin.x + pad, y: origin.y + pad, width: bodyW, height: bodyH)
        let tipPt = CGPoint(x: origin.x + tip.x, y: origin.y + tip.y)
        let dark = UIColor(red: 0.04, green: 0.05, blue: 0.07, alpha: 0.95)

        // `+N` pill first, tucked behind the badge's right edge.
        if let plusText {
            let pill = CGRect(
                x: body.maxX - 4 * scale, y: body.minY - 3 * scale,
                width: plusSize.width, height: plusSize.height
            )
            let pillPath = UIBezierPath(roundedRect: pill, cornerRadius: pill.height / 2)
            UIColor(red: 0.20, green: 0.23, blue: 0.28, alpha: 0.96).setFill()
            pillPath.fill()
            pillPath.lineWidth = 1.2 * scale
            UIColor(red: 0.55, green: 0.60, blue: 0.68, alpha: 1).setStroke()
            pillPath.stroke()
            let t = (plusText as NSString).size(withAttributes: [.font: plusFont])
            (plusText as NSString).draw(
                at: CGPoint(x: pill.midX - t.width / 2 + 2 * scale, y: pill.midY - t.height / 2),
                withAttributes: [.font: plusFont, .foregroundColor: UIColor(red: 0.86, green: 0.89, blue: 0.93, alpha: 1)]
            )
        }

        let path = UIBezierPath(roundedRect: body, cornerRadius: bodyH / 2)
        path.move(to: CGPoint(x: tipPt.x - pointer, y: body.maxY - 0.5))
        path.addLine(to: tipPt)
        path.addLine(to: CGPoint(x: tipPt.x + pointer, y: body.maxY - 0.5))
        path.close()
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: 1.2 * scale), blur: shadow, color: UIColor.black.withAlphaComponent(0.7).cgColor)
        fill(severity).setFill()
        path.fill()
        ctx.restoreGState()
        path.lineWidth = border
        path.lineJoinStyle = .round
        (ddntm ? UIColor(red: 0.62, green: 0.08, blue: 0.07, alpha: 1) : dark).setStroke()
        path.stroke()

        let ink: UIColor = !minor && severity == "warning" ? .white : UIColor(red: 0.04, green: 0.05, blue: 0.07, alpha: 1)
        let t = (mainText as NSString).size(withAttributes: [.font: mainFont])
        (mainText as NSString).draw(
            at: CGPoint(x: body.midX - t.width / 2, y: body.midY - t.height / 2),
            withAttributes: [.font: mainFont, .foregroundColor: ink]
        )
    }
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
