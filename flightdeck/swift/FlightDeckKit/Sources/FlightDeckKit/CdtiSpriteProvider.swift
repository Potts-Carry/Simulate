import CoreGraphics
import CoreText
import Foundation

#if canImport(UIKit)
import UIKit
#endif

/// Straight-alpha RGBA raster returned by ``CdtiSpriteProvider`` for registration with `maplibre_visionos`.
public struct RenderedSpriteImage: Equatable, Sendable {
    /// Pixel width of the rendered sprite.
    public let width: Int
    /// Pixel height of the rendered sprite.
    public let height: Int
    /// Display scale factor (`pixel_ratio`).
    public let pixelRatio: Float
    /// Whether an explicit hotspot anchor is provided.
    public let hasAnchor: Bool
    /// Anchor X coordinate in pixels (when ``hasAnchor`` is `true`).
    public let anchorX: Float
    /// Anchor Y coordinate in pixels (when ``hasAnchor`` is `true`).
    public let anchorY: Float
    /// Straight-alpha (unpremultiplied) RGBA8 pixel buffer (`width * height * 4` bytes).
    public let rgba: [UInt8]

    /// Creates a rendered straight-alpha sprite image payload.
    public init(
        width: Int,
        height: Int,
        pixelRatio: Float,
        hasAnchor: Bool = false,
        anchorX: Float = 0.0,
        anchorY: Float = 0.0,
        rgba: [UInt8]
    ) {
        self.width = width
        self.height = height
        self.pixelRatio = pixelRatio
        self.hasAnchor = hasAnchor
        self.anchorX = anchorX
        self.anchorY = anchorY
        self.rgba = rgba
    }
}

/// Shared on-demand Retina vector sprite generator used by both `FlightDeckPad` and `FlightDeckXR`
/// (`"cdti:..."` RTCA DO-317B traffic chevrons / TCAS enclosures / ownship silhouette,
/// `"cdti_tag:..."` haloed data tags, `"aero:..."` FAA vector symbols, `"aero_tag:..."` identifiers,
/// and `"airspace_tag:..."` FAA IAC 2 controlled airspace altitude callouts).
public enum CdtiSpriteProvider {
    /// Raw 18-vertex swept aviation ownship silhouette in local design units (`nose` at `(0, -15.5)`).
    private static let rawOwnshipSilhouettePts: [(Float, Float)] = [
        (0.0, -15.5),
        (2.2, -10.5),
        (2.5, -3.5),
        (14.5, 2.5),
        (14.5, 5.2),
        (2.4, 2.2),
        (2.0, 9.8),
        (6.8, 13.0),
        (6.8, 15.0),
        (0.0, 13.2),
        (-6.8, 15.0),
        (-6.8, 13.0),
        (-2.0, 9.8),
        (-2.4, 2.2),
        (-14.5, 5.2),
        (-14.5, 2.5),
        (-2.5, -3.5),
        (-2.2, -10.5),
    ]

    /// Canonical 18-vertex swept aviation ownship silhouette normalized to `[-1, 1]` (`nose` at `(0, -1)`),
    /// matching `cdti:ownship_ship` on iPad 1:1 for Vision Pro Metal SSI rendering.
    public static let ownshipSilhouetteNormalized: [(Float, Float)] = rawOwnshipSilhouettePts.map {
        ($0.0 / 15.5, $0.1 / 15.5)
    }

    /// Dispatches sprite rendering for `"cdti"`, `"cdti_tag"`, `"aero"`, `"aero_tag"`, and `"airspace_tag"`.
    public static func renderSprite(
        namespace: String,
        spec: String,
        pixelRatio: Float
    ) -> RenderedSpriteImage? {
        switch namespace {
        case "cdti": renderCdtiIcon(spec: spec, pixelRatio: pixelRatio)
        case "cdti_tag": renderCdtiTag(spec: spec, pixelRatio: pixelRatio)
        case "aero": renderAeroIcon(spec: spec, pixelRatio: pixelRatio)
        case "aero_tag": renderAeroTag(spec: spec, pixelRatio: pixelRatio)
        case "airspace_tag": renderAirspaceTag(spec: spec, pixelRatio: pixelRatio)
        default: nil
        }
    }

    /// Canonical sRGB color tuple matching `AvionicsColorSystem` for traffic threat strings.
    public static func colorRgb(for threat: String) -> (CGFloat, CGFloat, CGFloat) {
        let c = switch threat {
        case "ra": AvionicsColorSystem.warning
        case "ta": AvionicsColorSystem.caution
        case "proximate": AvionicsColorSystem.commanded
        case "surface": AvionicsColorSystem.label
        case "ownship_shadow": AvionicsColorSystem.disabled
        default: AvionicsColorSystem.value
        }
        return (CGFloat(c.r) / 255.0, CGFloat(c.g) / 255.0, CGFloat(c.b) / 255.0)
    }

    /// Dark contrast halo color used behind unboxed vector symbols and text labels.
    public static func haloColor() -> CGColor {
        CGColor(srgbRed: 0.0, green: 0.0, blue: 0.0, alpha: 0.96)
    }

    /// Exports a premultiplied-alpha `CGContext` bitmap into unpremultiplied RGBA8 bytes.
    public static func exportStraightRgbaBytes(
        from ctx: CGContext,
        width: Int,
        height: Int,
        scale: Float,
        anchor: CGPoint?
    ) -> RenderedSpriteImage? {
        guard width > 0, height > 0, let srcBase = ctx.data else { return nil }
        let src = srcBase.assumingMemoryBound(to: UInt8.self)
        let srcBytesPerRow = ctx.bytesPerRow
        var out = [UInt8](repeating: 0, count: width * height * 4)
        out.withUnsafeMutableBufferPointer { dstBuf in
            guard let dst = dstBuf.baseAddress else { return }
            for y in 0..<height {
                let rowSrc = src.advanced(by: y * srcBytesPerRow)
                let rowDst = dst.advanced(by: y * width * 4)
                for x in 0..<width {
                    let p = x * 4
                    let a = rowSrc[p + 3]
                    if a == 0 {
                        rowDst[p] = 0
                        rowDst[p + 1] = 0
                        rowDst[p + 2] = 0
                        rowDst[p + 3] = 0
                    } else if a == 255 {
                        rowDst[p] = rowSrc[p]
                        rowDst[p + 1] = rowSrc[p + 1]
                        rowDst[p + 2] = rowSrc[p + 2]
                        rowDst[p + 3] = 255
                    } else {
                        let ai = Int(a)
                        rowDst[p] = UInt8(min((Int(rowSrc[p]) * 255 + ai / 2) / ai, 255))
                        rowDst[p + 1] = UInt8(min((Int(rowSrc[p + 1]) * 255 + ai / 2) / ai, 255))
                        rowDst[p + 2] = UInt8(min((Int(rowSrc[p + 2]) * 255 + ai / 2) / ai, 255))
                        rowDst[p + 3] = a
                    }
                }
            }
        }
        return RenderedSpriteImage(
            width: width,
            height: height,
            pixelRatio: scale,
            hasAnchor: anchor != nil,
            anchorX: Float(anchor?.x ?? 0.0),
            anchorY: Float(anchor?.y ?? 0.0),
            rgba: out
        )
    }

    /// Renders `"cdti:<threat>_<dir|nondir>[_vec]"`, `"cdti:ownship_ship"`, or `"cdti:ra_box"`.
    public static func renderCdtiIcon(spec: String, pixelRatio rawRatio: Float) -> RenderedSpriteImage? {
        let scale = min(max(rawRatio, 2.0), 3.0)
        let s = CGFloat(scale)
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        let bitmapInfo = CGImageAlphaInfo.premultipliedLast.rawValue

        if spec == "ownship_ship" {
            return renderOwnshipShip(scale: scale, colorSpace: colorSpace, bitmapInfo: bitmapInfo)
        }
        if spec == "ra_box" {
            return renderRaBox(scale: scale, colorSpace: colorSpace, bitmapInfo: bitmapInfo)
        }

        let parts = spec.split(separator: "_").map(String.init)
        let hasVec = parts.last == "vec"
        let isDir = parts.contains("dir")
        let threat: String = spec.hasPrefix("ownship_shadow") ? "ownship_shadow" : (parts.first ?? "other")
        let w = Int((44.0 * s).rounded())
        let h = Int((64.0 * s).rounded())
        let cx = CGFloat(w) * 0.5
        let cy = CGFloat(h) * 0.64
        guard let ctx = makeFlippedContext(width: w, height: h, colorSpace: colorSpace, bitmapInfo: bitmapInfo) else {
            return nil
        }

        let (cr, cg, cb) = colorRgb(for: threat)
        let fg = CGColor(srgbRed: cr, green: cg, blue: cb, alpha: threat == "ownship_shadow" ? 0.60 : 1.0)
        let halo = haloColor()
        let r: CGFloat = (threat == "surface" ? 6.8 : 8.8) * s
        let outerR: CGFloat = 13.6 * s

        if hasVec, isDir {
            let vecStart = cy - ((threat == "ta" || threat == "ra") ? (outerR + 1.5 * s) : (r * 1.18))
            let vecEnd = 3.5 * s
            if vecStart > vecEnd + 2.0 * s {
                ctx.saveGState()
                ctx.setLineCap(.round)
                ctx.setStrokeColor(halo)
                ctx.setLineWidth(3.6 * s)
                ctx.move(to: CGPoint(x: cx, y: vecStart))
                ctx.addLine(to: CGPoint(x: cx, y: vecEnd))
                ctx.strokePath()
                ctx.setStrokeColor(fg)
                ctx.setLineWidth(1.8 * s)
                ctx.move(to: CGPoint(x: cx, y: vecStart))
                ctx.addLine(to: CGPoint(x: cx, y: vecEnd))
                ctx.strokePath()
                ctx.restoreGState()
            }
        }
        if threat == "ta" {
            let ringRect = CGRect(x: cx - outerR, y: cy - outerR, width: outerR * 2, height: outerR * 2)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(4.2 * s)
            ctx.strokeEllipse(in: ringRect)
            ctx.setStrokeColor(fg)
            ctx.setLineWidth(2.1 * s)
            ctx.strokeEllipse(in: ringRect)
        }

        let symPath = CGMutablePath()
        if isDir {
            symPath.move(to: CGPoint(x: cx, y: cy - r * 1.15))
            symPath.addLine(to: CGPoint(x: cx + r * 0.82, y: cy + r * 0.88))
            symPath.addLine(to: CGPoint(x: cx, y: cy + r * 0.36))
            symPath.addLine(to: CGPoint(x: cx - r * 0.82, y: cy + r * 0.88))
            symPath.closeSubpath()
        } else {
            symPath.move(to: CGPoint(x: cx, y: cy - r))
            symPath.addLine(to: CGPoint(x: cx + r, y: cy))
            symPath.addLine(to: CGPoint(x: cx, y: cy + r))
            symPath.addLine(to: CGPoint(x: cx - r, y: cy))
            symPath.closeSubpath()
        }

        ctx.setLineJoin(.miter)
        if threat == "ra" || threat == "ta" || threat == "proximate" || threat == "surface" {
            ctx.addPath(symPath)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(3.0 * s)
            ctx.strokePath()
            ctx.addPath(symPath)
            ctx.setFillColor(fg)
            ctx.fillPath()
        } else {
            ctx.addPath(symPath)
            ctx.setStrokeColor(halo)
            ctx.setLineWidth(4.2 * s)
            ctx.strokePath()
            ctx.addPath(symPath)
            ctx.setStrokeColor(fg)
            ctx.setLineWidth(2.0 * s)
            ctx.strokePath()
        }
        return exportStraightRgbaBytes(from: ctx, width: w, height: h, scale: scale, anchor: CGPoint(x: cx, y: cy))
    }

    private static func renderOwnshipShip(
        scale: Float,
        colorSpace: CGColorSpace,
        bitmapInfo: UInt32
    ) -> RenderedSpriteImage? {
        let s = CGFloat(scale)
        let side = Int((46.0 * s).rounded())
        let oc = CGFloat(side) * 0.5
        guard let ownCtx = makeFlippedContext(width: side, height: side, colorSpace: colorSpace, bitmapInfo: bitmapInfo) else {
            return nil
        }
        let ship = CGMutablePath()
        for (idx, p) in rawOwnshipSilhouettePts.enumerated() {
            let pt = CGPoint(x: oc + CGFloat(p.0) * s, y: oc + CGFloat(p.1) * s)
            if idx == 0 { ship.move(to: pt) } else { ship.addLine(to: pt) }
        }
        ship.closeSubpath()
        let (wr, wg, wb) = colorRgb(for: "other")
        let (ar, ag, ab) = colorRgb(for: "proximate")
        ownCtx.setLineJoin(.round)
        ownCtx.addPath(ship)
        ownCtx.setStrokeColor(haloColor())
        ownCtx.setLineWidth(4.8 * s)
        ownCtx.strokePath()
        ownCtx.addPath(ship)
        ownCtx.setStrokeColor(CGColor(srgbRed: ar, green: ag, blue: ab, alpha: 1.0))
        ownCtx.setLineWidth(2.2 * s)
        ownCtx.strokePath()
        ownCtx.addPath(ship)
        ownCtx.setFillColor(CGColor(srgbRed: wr, green: wg, blue: wb, alpha: 1.0))
        ownCtx.fillPath()
        return exportStraightRgbaBytes(from: ownCtx, width: side, height: side, scale: scale, anchor: CGPoint(x: oc, y: oc))
    }

    private static func renderRaBox(
        scale: Float,
        colorSpace: CGColorSpace,
        bitmapInfo: UInt32
    ) -> RenderedSpriteImage? {
        let s = CGFloat(scale)
        let outerR: CGFloat = 13.6 * s
        let boxSide = Int((34.0 * s).rounded())
        let bc = CGFloat(boxSide) * 0.5
        guard let boxCtx = CGContext(
            data: nil,
            width: boxSide,
            height: boxSide,
            bitsPerComponent: 8,
            bytesPerRow: boxSide * 4,
            space: colorSpace,
            bitmapInfo: bitmapInfo
        ) else {
            return nil
        }
        boxCtx.clear(CGRect(x: 0, y: 0, width: boxSide, height: boxSide))
        boxCtx.setAllowsAntialiasing(true)
        boxCtx.setShouldAntialias(true)
        let (rr, rg, rb) = colorRgb(for: "ra")
        let sqRect = CGRect(x: bc - outerR, y: bc - outerR, width: outerR * 2, height: outerR * 2)
        boxCtx.setStrokeColor(haloColor())
        boxCtx.setLineWidth(4.4 * s)
        boxCtx.stroke(sqRect)
        boxCtx.setStrokeColor(CGColor(srgbRed: rr, green: rg, blue: rb, alpha: 1.0))
        boxCtx.setLineWidth(2.3 * s)
        boxCtx.stroke(sqRect)
        return exportStraightRgbaBytes(from: boxCtx, width: boxSide, height: boxSide, scale: scale, anchor: CGPoint(x: bc, y: bc))
    }

    /// Renders `"cdti_tag:<threat>|<line1>[|<line2>]"` unboxed stroke-haloed data tags.
    public static func renderCdtiTag(spec raw: String, pixelRatio rawRatio: Float) -> RenderedSpriteImage? {
        let cols = raw.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        guard cols.count >= 2 else { return nil }
        let threat = cols[0]
        let lines = cols.dropFirst().filter { !$0.isEmpty }
        guard !lines.isEmpty else { return nil }

        let scale = min(max(rawRatio, 2.0), 3.0)
        let s = CGFloat(scale)
        let ctFont = monoFont(size: 11.0 * s, bold: true)
        let (cr, cg, cb) = colorRgb(for: threat)
        let fg = CGColor(srgbRed: cr, green: cg, blue: cb, alpha: 1.0)
        let halo = haloColor()

        let lineGap = 2.0 * s
        let padX = 5.0 * s
        let padY = 4.0 * s
        var ctLines: [(CTLine, CGFloat, CGFloat, CGFloat)] = []
        var maxW: CGFloat = 16.0 * s
        var totalH: CGFloat = padY * 2
        for text in lines {
            let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
                NSAttributedString.Key(kCTForegroundColorAttributeName as String): fg,
            ]))
            var asc: CGFloat = 0
            var desc: CGFloat = 0
            var lead: CGFloat = 0
            let lw = CGFloat(CTLineGetTypographicBounds(line, &asc, &desc, &lead))
            maxW = max(maxW, lw + padX * 2)
            totalH += (asc + desc)
            ctLines.append((line, lw, asc, desc))
        }
        if ctLines.count > 1 { totalH += CGFloat(ctLines.count - 1) * lineGap }

        let w = max(Int(ceil(maxW)), 16)
        let h = max(Int(ceil(totalH)), 16)
        guard let ctx = makeContext(width: w, height: h) else { return nil }
        var cursorTop = CGFloat(h) - padY
        for (idx, text) in lines.enumerated() {
            let (fillLine, lw, asc, desc) = ctLines[idx]
            let baselineY = cursorTop - asc
            let x = (CGFloat(w) - lw) * 0.5
            let strokeLine = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
                NSAttributedString.Key(kCTStrokeColorAttributeName as String): halo,
                NSAttributedString.Key(kCTStrokeWidthAttributeName as String): 5.5,
            ]))
            ctx.saveGState()
            ctx.setLineJoin(.round)
            ctx.textPosition = CGPoint(x: x, y: baselineY)
            CTLineDraw(strokeLine, ctx)
            ctx.textPosition = CGPoint(x: x, y: baselineY)
            CTLineDraw(fillLine, ctx)
            ctx.restoreGState()
            cursorTop -= (asc + desc + lineGap)
        }
        return exportStraightRgbaBytes(from: ctx, width: w, height: h, scale: scale, anchor: nil)
    }

    /// Renders `"aero:<symbol_id>"` FAA vector symbols using Rust (`FlightDeckAeroSpriteRenderer`).
    public static func renderAeroIcon(spec: String, pixelRatio rawRatio: Float) -> RenderedSpriteImage? {
        let scale = min(max(rawRatio, 1.5), 3.0)
        guard let sprite = FlightDeckAeroSpriteRenderer.renderRgba(spec: spec, pixelRatio: scale),
              !sprite.rgba.isEmpty else {
            return nil
        }
        return RenderedSpriteImage(
            width: sprite.width,
            height: sprite.height,
            pixelRatio: sprite.pixelRatio,
            hasAnchor: true,
            anchorX: sprite.anchorX,
            anchorY: sprite.anchorY,
            rgba: Array(sprite.rgba)
        )
    }

    /// Renders `"aero_tag:<palette>|<ident>[|<lighting>]"` crisp haloed identifiers offline.
    public static func renderAeroTag(spec raw: String, pixelRatio rawRatio: Float) -> RenderedSpriteImage? {
        let parts = raw.split(separator: "|", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
        guard parts.count >= 2, !parts[1].isEmpty else { return nil }
        let palette = parts[0]
        let ident = parts[1]
        let lighting = parts.count >= 3 ? parts[2] : ""

        let scale = min(max(rawRatio, 1.5), 3.0)
        let s = CGFloat(scale)
        let ctFont = monoFont(size: 11.5 * s, bold: true)
        let lightCtFont = monoFont(size: 9.6 * s, bold: false)
        let fgColor: CGColor = switch palette {
        case "apt_twr": CGColor(srgbRed: 0.42, green: 0.72, blue: 1.00, alpha: 1.0)
        case "apt_ntwr": CGColor(srgbRed: 0.96, green: 0.45, blue: 0.72, alpha: 1.0)
        case "apt_water": CGColor(srgbRed: 0.30, green: 0.84, blue: 0.92, alpha: 1.0)
        case "nav_vhf": CGColor(srgbRed: 0.40, green: 0.85, blue: 1.00, alpha: 1.0)
        case "nav_ndb": CGColor(srgbRed: 0.96, green: 0.74, blue: 0.32, alpha: 1.0)
        case "fix_rnav": CGColor(srgbRed: 0.58, green: 0.78, blue: 1.00, alpha: 1.0)
        case "fix_vfr": CGColor(srgbRed: 0.96, green: 0.45, blue: 0.72, alpha: 1.0)
        case "fix_cnf": CGColor(srgbRed: 0.80, green: 0.84, blue: 0.89, alpha: 1.0)
        case "site_planet": CGColor(srgbRed: 0.96, green: 0.80, blue: 0.24, alpha: 1.0)
        default: CGColor(srgbRed: 0.94, green: 0.96, blue: 0.98, alpha: 1.0)
        }
        let lightColor = CGColor(srgbRed: 0.99, green: 0.90, blue: 0.54, alpha: 1.0)
        let halo = haloColor()

        let fgAttr = NSMutableAttributedString(string: ident, attributes: [
            NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): fgColor,
        ])
        let strokeAttr = NSMutableAttributedString(string: ident, attributes: [
            NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
            NSAttributedString.Key(kCTStrokeColorAttributeName as String): halo,
            NSAttributedString.Key(kCTStrokeWidthAttributeName as String): 5.0,
        ])
        if !lighting.isEmpty {
            let suffix = " \(lighting == "*L" ? "★L" : lighting)"
            fgAttr.append(NSAttributedString(string: suffix, attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): lightCtFont,
                NSAttributedString.Key(kCTForegroundColorAttributeName as String): lightColor,
            ]))
            strokeAttr.append(NSAttributedString(string: suffix, attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): lightCtFont,
                NSAttributedString.Key(kCTStrokeColorAttributeName as String): halo,
                NSAttributedString.Key(kCTStrokeWidthAttributeName as String): 5.0,
            ]))
        }

        let line = CTLineCreateWithAttributedString(fgAttr)
        var asc: CGFloat = 0
        var desc: CGFloat = 0
        var lead: CGFloat = 0
        let lw = CGFloat(CTLineGetTypographicBounds(line, &asc, &desc, &lead))
        let w = max(Int(ceil(lw + 8.0 * s)), 12)
        let h = max(Int(ceil(asc + desc + 5.0 * s)), 12)
        guard let ctx = makeContext(width: w, height: h) else { return nil }
        let strokeLine = CTLineCreateWithAttributedString(strokeAttr)
        let x = (CGFloat(w) - lw) * 0.5
        let baselineY = CGFloat(h) - 2.5 * s - asc
        ctx.setLineJoin(.round)
        ctx.textPosition = CGPoint(x: x, y: baselineY)
        CTLineDraw(strokeLine, ctx)
        ctx.textPosition = CGPoint(x: x, y: baselineY)
        CTLineDraw(line, ctx)
        return exportStraightRgbaBytes(from: ctx, width: w, height: h, scale: scale, anchor: nil)
    }

    /// Renders `"airspace_tag:<class>|<theme>|<top>|<bottom>"` FAA IAC 2 controlled airspace
    /// altitude callout sprites offline (`B`/`C` horizontal fraction bar; `D` 4-corner L-brackets).
    public static func renderAirspaceTag(spec raw: String, pixelRatio rawRatio: Float) -> RenderedSpriteImage? {
        let parts = raw.split(separator: "|", maxSplits: 3, omittingEmptySubsequences: false).map(String.init)
        guard parts.count >= 3 else { return nil }
        let airClass = parts[0]
        let isPaper = parts[1] == "paper"
        let topText = parts[2].trimmingCharacters(in: .whitespacesAndNewlines)
        let bottomText = parts.count >= 4 ? parts[3].trimmingCharacters(in: .whitespacesAndNewlines) : ""
        guard !topText.isEmpty else { return nil }

        let isClassD = airClass == "D"
        let scale = min(max(rawRatio, 2.0), 3.0)
        let s = CGFloat(scale)
        let ctFont = systemFont(size: (isClassD ? 15.2 : 14.4) * s, heavy: isClassD)
        let fgColor: CGColor = switch (airClass, isPaper) {
        case ("C", true): CGColor(srgbRed: 0.620, green: 0.165, blue: 0.486, alpha: 1.0)
        case ("C", false): CGColor(srgbRed: 0.745, green: 0.245, blue: 0.575, alpha: 1.0)
        case (_, true): CGColor(srgbRed: 0.086, green: 0.420, blue: 0.710, alpha: 1.0)
        case (_, false): CGColor(srgbRed: 0.165, green: 0.510, blue: 0.840, alpha: 1.0)
        }
        let tagHalo = CGColor(srgbRed: 0.027, green: 0.051, blue: 0.086, alpha: 0.94)

        let makePair: (String) -> (fill: CTLine, stroke: CTLine, width: CGFloat) = { text in
            let fill = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
                NSAttributedString.Key(kCTForegroundColorAttributeName as String): fgColor,
            ]))
            let stroke = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [
                NSAttributedString.Key(kCTFontAttributeName as String): ctFont,
                NSAttributedString.Key(kCTStrokeColorAttributeName as String): tagHalo,
                NSAttributedString.Key(kCTStrokeWidthAttributeName as String): 4.2,
            ]))
            return (fill, stroke, CGFloat(CTLineGetTypographicBounds(fill, nil, nil, nil)))
        }
        let topPair = makePair(topText)
        let bottomPair = bottomText.isEmpty ? nil : makePair(bottomText)
        let capH = max(CTFontGetCapHeight(ctFont), 10.0 * s)
        let hasStack = bottomPair != nil
        let maxTextW = max(topPair.width, bottomPair?.width ?? 0.0)
        let barGap = 3.0 * s
        let padX = (isClassD ? 8.0 : 5.5) * s
        let padY = (isClassD ? 7.2 : 3.8) * s
        let contentH = hasStack ? (capH * 2.0 + barGap * 2.0) : capH
        let barW = maxTextW + (isClassD ? 5.0 : 7.0) * s
        let rawW = max(maxTextW, hasStack ? barW : 0.0) + padX * 2.0
        let rawH = contentH + padY * 2.0
        let canvasW: CGFloat = isClassD && !hasStack ? max(maxTextW + 17.0 * s, capH + 18.0 * s) : rawW
        let canvasH: CGFloat = isClassD && !hasStack ? max(rawH, canvasW * 0.90) : rawH
        let w = max(Int(ceil(canvasW)), 22)
        let h = max(Int(ceil(canvasH)), 22)
        guard let ctx = makeContext(width: w, height: h) else { return nil }

        let cx = CGFloat(w) * 0.5
        let cy = CGFloat(h) * 0.5
        let barLineWidth = (isClassD ? 2.45 : 2.35) * s
        let haloLineWidth = (isClassD ? 3.9 : 3.8) * s
        let cornerPath = CGMutablePath()
        if isClassD {
            let inset = 2.6 * s
            let box = CGRect(x: inset, y: inset, width: CGFloat(w) - inset * 2.0, height: CGFloat(h) - inset * 2.0)
            let leg = min(7.2 * s, min(box.width, box.height) * 0.34)
            cornerPath.move(to: CGPoint(x: box.minX, y: box.maxY - leg))
            cornerPath.addLine(to: CGPoint(x: box.minX, y: box.maxY))
            cornerPath.addLine(to: CGPoint(x: box.minX + leg, y: box.maxY))
            cornerPath.move(to: CGPoint(x: box.maxX - leg, y: box.maxY))
            cornerPath.addLine(to: CGPoint(x: box.maxX, y: box.maxY))
            cornerPath.addLine(to: CGPoint(x: box.maxX, y: box.maxY - leg))
            cornerPath.move(to: CGPoint(x: box.minX, y: box.minY + leg))
            cornerPath.addLine(to: CGPoint(x: box.minX, y: box.minY))
            cornerPath.addLine(to: CGPoint(x: box.minX + leg, y: box.minY))
            cornerPath.move(to: CGPoint(x: box.maxX - leg, y: box.minY))
            cornerPath.addLine(to: CGPoint(x: box.maxX, y: box.minY))
            cornerPath.addLine(to: CGPoint(x: box.maxX, y: box.minY + leg))
            ctx.saveGState()
            ctx.setLineJoin(.miter)
            ctx.setLineCap(.butt)
            ctx.addPath(cornerPath)
            ctx.setStrokeColor(tagHalo)
            ctx.setLineWidth(haloLineWidth)
            ctx.strokePath()
            ctx.restoreGState()
        }

        let bottomBaseline = hasStack ? (cy - contentH * 0.5) : (cy - capH * 0.5)
        let barY = bottomBaseline + capH + barGap
        let topBaseline = hasStack ? (barY + barGap) : (cy - capH * 0.5)
        if hasStack {
            ctx.saveGState()
            ctx.setLineCap(.round)
            ctx.setStrokeColor(tagHalo)
            ctx.setLineWidth(haloLineWidth)
            ctx.move(to: CGPoint(x: cx - barW * 0.5, y: barY))
            ctx.addLine(to: CGPoint(x: cx + barW * 0.5, y: barY))
            ctx.strokePath()
            ctx.restoreGState()
        }
        ctx.setLineJoin(.round)
        ctx.textPosition = CGPoint(x: cx - topPair.width * 0.5, y: topBaseline)
        CTLineDraw(topPair.stroke, ctx)
        if let bottomPair {
            ctx.textPosition = CGPoint(x: cx - bottomPair.width * 0.5, y: bottomBaseline)
            CTLineDraw(bottomPair.stroke, ctx)
        }
        if isClassD {
            ctx.saveGState()
            ctx.setLineJoin(.miter)
            ctx.setLineCap(.butt)
            ctx.addPath(cornerPath)
            ctx.setStrokeColor(fgColor)
            ctx.setLineWidth(barLineWidth)
            ctx.strokePath()
            ctx.restoreGState()
        }
        if hasStack {
            ctx.saveGState()
            ctx.setLineCap(.butt)
            ctx.setStrokeColor(fgColor)
            ctx.setLineWidth(barLineWidth)
            ctx.move(to: CGPoint(x: cx - barW * 0.5, y: barY))
            ctx.addLine(to: CGPoint(x: cx + barW * 0.5, y: barY))
            ctx.strokePath()
            ctx.restoreGState()
        }
        ctx.textPosition = CGPoint(x: cx - topPair.width * 0.5, y: topBaseline)
        CTLineDraw(topPair.fill, ctx)
        if let bottomPair {
            ctx.textPosition = CGPoint(x: cx - bottomPair.width * 0.5, y: bottomBaseline)
            CTLineDraw(bottomPair.fill, ctx)
        }
        return exportStraightRgbaBytes(from: ctx, width: w, height: h, scale: scale, anchor: nil)
    }

    private static func makeContext(width: Int, height: Int) -> CGContext? {
        guard let ctx = CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            return nil
        }
        ctx.clear(CGRect(x: 0, y: 0, width: width, height: height))
        ctx.setAllowsAntialiasing(true)
        ctx.setShouldAntialias(true)
        return ctx
    }

    private static func makeFlippedContext(
        width: Int,
        height: Int,
        colorSpace: CGColorSpace,
        bitmapInfo: UInt32
    ) -> CGContext? {
        guard let ctx = CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: width * 4,
            space: colorSpace,
            bitmapInfo: bitmapInfo
        ) else {
            return nil
        }
        ctx.translateBy(x: 0, y: CGFloat(height))
        ctx.scaleBy(x: 1, y: -1)
        ctx.clear(CGRect(x: 0, y: 0, width: width, height: height))
        ctx.setAllowsAntialiasing(true)
        ctx.setShouldAntialias(true)
        return ctx
    }

    private static func monoFont(size: CGFloat, bold: Bool) -> CTFont {
        #if canImport(UIKit)
        let uiFont = UIFont.monospacedSystemFont(ofSize: size, weight: bold ? .bold : .semibold)
        return CTFontCreateWithFontDescriptor(uiFont.fontDescriptor as CTFontDescriptor, size, nil)
        #else
        return CTFontCreateWithName("Menlo-Bold" as CFString, size, nil)
        #endif
    }

    private static func systemFont(size: CGFloat, heavy: Bool) -> CTFont {
        #if canImport(UIKit)
        let uiFont = UIFont.systemFont(ofSize: size, weight: heavy ? .heavy : .bold)
        return CTFontCreateWithFontDescriptor(uiFont.fontDescriptor as CTFontDescriptor, size, nil)
        #else
        return CTFontCreateWithName("HelveticaNeue-Bold" as CFString, size, nil)
        #endif
    }
}
