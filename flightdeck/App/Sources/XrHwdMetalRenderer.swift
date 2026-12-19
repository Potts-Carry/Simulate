import CompositorServices
import CoreGraphics
import CoreText
import FlightDeckKit
import IOSurface
import IndicateAppleDisplay
import Metal
import QuartzCore
import UIKit
import simd

/// IOSurface-backed `1200x600` RGBA8 sRGB canvas shared zero-copy between CoreGraphics and Metal.
private final class XrHudSurface {
    enum Failure: Error { case allocation }
    static let width = 1200
    static let height = 600
    static let rowBytes = 1200 * 4

    let surface: IOSurfaceRef
    let texture: MTLTexture
    private(set) var context: CGContext

    init(device: MTLDevice) throws {
        let properties: [CFString: Any] = [
            kIOSurfaceWidth: Self.width,
            kIOSurfaceHeight: Self.height,
            kIOSurfaceBytesPerElement: 4,
            kIOSurfaceBytesPerRow: Self.rowBytes,
            kIOSurfaceAllocSize: Self.rowBytes * Self.height,
            kIOSurfacePixelFormat: UInt32(0x5247_4241), // 'RGBA'
        ]
        guard let surface = IOSurfaceCreate(properties as CFDictionary),
              let context = Self.makeContext(surface)
        else {
            throw Failure.allocation
        }
        let descriptor = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm_srgb,
            width: Self.width,
            height: Self.height,
            mipmapped: false
        )
        descriptor.storageMode = .shared
        descriptor.usage = .shaderRead
        guard let texture = device.makeTexture(descriptor: descriptor, iosurface: surface, plane: 0) else {
            throw Failure.allocation
        }
        texture.label = "XR HWD Indicate Surface"
        self.surface = surface
        self.context = context
        self.texture = texture
    }

    func begin() { IOSurfaceLock(surface, [], nil) }
    func end() { IOSurfaceUnlock(surface, [], nil) }

    func resetContext() -> Bool {
        guard let fresh = Self.makeContext(surface) else { return false }
        context = fresh
        return true
    }

    func clearPixels() {
        memset(IOSurfaceGetBaseAddress(surface), 0, Self.rowBytes * Self.height)
    }

    private static func makeContext(_ surface: IOSurfaceRef) -> CGContext? {
        CGContext(
            data: IOSurfaceGetBaseAddress(surface),
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: rowBytes,
            space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue
        )
    }
}

/// GPU bitmap atlas packed from Rust `PANEL_GLYPHS` (`InstrumentGlyphAtlas`) for crisp 90 Hz traffic labels.
private final class XrGlyphAtlasTexture {
    struct Entry {
        let u0: Float
        let v0: Float
        let u1: Float
        let v1: Float
    }

    let texture: MTLTexture
    let cellWidth: Int
    let cellHeight: Int
    let advance: Int
    private let entries: [UInt32: Entry]

    init?(device: MTLDevice, atlas: InstrumentGlyphAtlas) {
        self.cellWidth = max(atlas.cellWidth, 5)
        self.cellHeight = max(atlas.cellHeight, 7)
        self.advance = max(atlas.advance, 6)

        var scalars: [UInt32] = Array(32...126)
        scalars.append(contentsOf: [0x00B0, 0x00B1, 0x00B7, 0x2212, 0x2190, 0x2191, 0x2192, 0x2193, 0x25B2, 0x25BC])
        let present = scalars.filter { atlas.rows(for: $0) != nil }
        let cols = 16
        let rows = max((present.count + cols - 1) / cols, 1)
        let pad = 1
        let strideW = cellWidth + pad * 2
        let strideH = cellHeight + pad * 2
        let texW = cols * strideW
        let texH = rows * strideH
        var pixels = [UInt8](repeating: 0, count: texW * texH)
        var map: [UInt32: Entry] = [:]
        map.reserveCapacity(present.count)

        for (idx, scalar) in present.enumerated() {
            guard let glyphRows = atlas.rows(for: scalar) else { continue }
            let col = idx % cols
            let row = idx / cols
            let ox = col * strideW + pad
            let oy = row * strideH + pad
            for ry in 0..<min(glyphRows.count, cellHeight) {
                let bits = glyphRows[ry]
                for rx in 0..<cellWidth {
                    let on = (bits & (1 << (cellWidth - 1 - rx))) != 0
                    if on {
                        pixels[(oy + ry) * texW + (ox + rx)] = 255
                    }
                }
            }
            map[scalar] = Entry(
                u0: Float(ox) / Float(texW),
                v0: Float(oy) / Float(texH),
                u1: Float(ox + cellWidth) / Float(texW),
                v1: Float(oy + cellHeight) / Float(texH)
            )
        }

        let desc = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .r8Unorm,
            width: texW,
            height: texH,
            mipmapped: false
        )
        desc.storageMode = .shared
        desc.usage = .shaderRead
        guard let tex = device.makeTexture(descriptor: desc) else { return nil }
        tex.label = "XR PANEL_GLYPHS Atlas"
        pixels.withUnsafeBytes { raw in
            if let base = raw.baseAddress {
                tex.replace(
                    region: MTLRegionMake2D(0, 0, texW, texH),
                    mipmapLevel: 0,
                    withBytes: base,
                    bytesPerRow: texW
                )
            }
        }
        self.texture = tex
        self.entries = map
    }

    func entry(for scalar: UInt32) -> Entry? {
        entries[scalar] ?? entries[UInt32(Character("?").asciiValue ?? 63)]
    }
}

/// Stereo Metal Pass 3 renderer combining:
/// 1. Triple-buffered Rust `Indicate` 2D `hwdOverlayScene` projected at optical infinity (`w = 0`),
///    smoothly switching between forward HUD and unobtrusive side-window compact corner readout.
/// 2. Direct capsule-stroked 3D conformal lines (halo + core): `hwd3dStrokesEnu`, cabin-fixed `-W-`
///    waterline, 3D runway outlines/centerlines/`3°` HITS gates, ADS-B traffic chevrons/velocity
///    vectors/co-altitude stems/off-boresight arrows, and `PANEL_GLYPHS` traffic data blocks.
final class XrHwdMetalRenderer {
    private struct HudVertex {
        var position: SIMD4<Float>
        var uv: SIMD2<Float>
    }

    private struct LineVertex {
        var position: SIMD4<Float>
        var color: SIMD4<Float>
        var capsule: SIMD4<Float>
    }

    private struct GlyphVertex {
        var position: SIMD4<Float>
        var uv: SIMD2<Float>
        var color: SIMD4<Float>
    }

    /// Optical-infinity HUD quad extents `(left, right, bottom, top, z)`.
    private struct HudQuadBounds {
        var left: Float
        var right: Float
        var bottom: Float
        var top: Float
        var depth: Float
    }

    private static let forwardBounds = HudQuadBounds(left: -1.18, right: 1.18, bottom: -0.59, top: 0.59, depth: -2.0)
    // Full-screen canvas matching the original `indicate-instrument-hmd` compact HWD (with miniature
    // attitude indicator) so it renders crisp and legible instead of tiny in the upper-right corner.
    private static let compactBounds = XrHwdMetalRenderer.forwardBounds
    private static let maxLineVertices = 8_192 * 6
    private static let maxGlyphVertices = 4_096 * 6
    private static let hudMinRefreshInterval: CFTimeInterval = 1.0 / 30.0

    private let device: MTLDevice
    private let glyphAtlas: InstrumentGlyphAtlas
    private let sceneRenderer: SceneRenderer
    private let atlasTexture: XrGlyphAtlasTexture?
    private let hudPipeline: MTLRenderPipelineState
    private let linePipeline: MTLRenderPipelineState
    private let glyphPipeline: MTLRenderPipelineState
    private let depthWriteAlwaysState: MTLDepthStencilState
    private var hudSlots: [XrHudSurface]
    private var hudSlot = 0
    private var lineBuffers: [[MTLBuffer]] = []
    private var glyphBuffers: [[MTLBuffer]] = []
    private var frameSlot = 0
    private var lineVertices: [LineVertex] = []
    private var glyphVertices: [GlyphVertex] = []

    private var lastSceneBytes: [UInt8] = []
    private var lastCaption: String = ""
    private var lastHudCompact: Bool = false
    private var lastHudRasterTime: CFTimeInterval = -100.0
    private var currentBounds: HudQuadBounds = XrHwdMetalRenderer.forwardBounds

    private static let shaderSource = """
    #include <metal_stdlib>
    using namespace metal;

    struct XrHudVertex {
        float4 position;
        float2 uv;
    };

    struct XrHudFragment {
        float4 position [[position]];
        float2 uv;
    };

    vertex XrHudFragment xrHudVertex(
        uint id [[vertex_id]],
        constant XrHudVertex *vertices [[buffer(0)]]
    ) {
        return { vertices[id].position, vertices[id].uv };
    }

    fragment float4 xrHudFragment(
        XrHudFragment in [[stage_in]],
        texture2d<float> hudTexture [[texture(0)]]
    ) {
        constexpr sampler linearSampler(filter::linear, address::clamp_to_edge);
        const float4 color = hudTexture.sample(linearSampler, in.uv);
        if (color.a < 0.002f) {
            discard_fragment();
        }
        return color;
    }

    struct XrLineVertex {
        float4 position;
        float4 color;
        float4 capsule;
    };

    struct XrLineFragment {
        float4 position [[position]];
        float4 color;
        float4 capsule [[center_no_perspective]];
    };

    vertex XrLineFragment xrLineVertex(
        uint id [[vertex_id]],
        constant XrLineVertex *vertices [[buffer(0)]]
    ) {
        return { vertices[id].position, vertices[id].color, vertices[id].capsule };
    }

    fragment float4 xrLineFragment(
        XrLineFragment in [[stage_in]],
        constant uint &pass [[buffer(0)]]
    ) {
        const float2 delta = float2(
            in.capsule.x - clamp(in.capsule.x, 0.0f, in.capsule.z),
            in.capsule.y
        );
        const float isHalo = (pass == 0u) ? 1.0f : 0.0f;
        const float radius = isHalo > 0.5f ? (in.capsule.w + 0.9f) : max(in.capsule.w * 0.55f, 0.85f);
        const float dist = length(delta) - radius;
        const float coverage = 1.0f - smoothstep(-0.75f, 0.75f, dist);
        const float alpha = coverage * (isHalo > 0.5f ? (in.color.a * 0.78f) : in.color.a);
        if (alpha < 0.002f) {
            discard_fragment();
        }
        const float3 rgb = isHalo > 0.5f ? float3(0.0f, 0.025f, 0.01f) : in.color.rgb;
        return float4(rgb * alpha, alpha);
    }

    struct XrGlyphVertex {
        float4 position;
        float2 uv;
        float4 color;
    };

    struct XrGlyphFragment {
        float4 position [[position]];
        float2 uv;
        float4 color;
    };

    vertex XrGlyphFragment xrGlyphVertex(
        uint id [[vertex_id]],
        constant XrGlyphVertex *vertices [[buffer(0)]]
    ) {
        return { vertices[id].position, vertices[id].uv, vertices[id].color };
    }

    fragment float4 xrGlyphFragment(
        XrGlyphFragment in [[stage_in]],
        texture2d<float> atlasTexture [[texture(0)]]
    ) {
        constexpr sampler nearestSampler(filter::nearest, address::clamp_to_edge);
        const float mask = atlasTexture.sample(nearestSampler, in.uv).r;
        if (mask < 0.01f) {
            discard_fragment();
        }
        const float alpha = mask * in.color.a;
        return float4(in.color.rgb * alpha, alpha);
    }
    """

    init(
        device: MTLDevice,
        glyphAtlas: InstrumentGlyphAtlas,
        colorFormat: MTLPixelFormat = .bgra8Unorm_srgb,
        depthFormat: MTLPixelFormat = .depth32Float
    ) throws {
        enum SetupError: Error { case bufferAllocation, depthState }
        let library = try device.makeLibrary(source: Self.shaderSource, options: nil)
        self.device = device
        self.glyphAtlas = glyphAtlas
        self.sceneRenderer = SceneRenderer(atlas: glyphAtlas)
        self.atlasTexture = XrGlyphAtlasTexture(device: device, atlas: glyphAtlas)

        func makePremultipliedPipeline(vertex: String, fragment: String) throws -> MTLRenderPipelineState {
            let desc = MTLRenderPipelineDescriptor()
            desc.vertexFunction = library.makeFunction(name: vertex)
            desc.fragmentFunction = library.makeFunction(name: fragment)
            desc.depthAttachmentPixelFormat = depthFormat
            let color = desc.colorAttachments[0]
            color?.pixelFormat = colorFormat
            color?.isBlendingEnabled = true
            color?.sourceRGBBlendFactor = .one
            color?.destinationRGBBlendFactor = .oneMinusSourceAlpha
            color?.sourceAlphaBlendFactor = .one
            color?.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            return try device.makeRenderPipelineState(descriptor: desc)
        }

        let depthDesc = MTLDepthStencilDescriptor()
        depthDesc.depthCompareFunction = .always
        depthDesc.isDepthWriteEnabled = true
        guard let depthState = device.makeDepthStencilState(descriptor: depthDesc) else {
            throw SetupError.depthState
        }
        self.depthWriteAlwaysState = depthState

        self.hudPipeline = try makePremultipliedPipeline(vertex: "xrHudVertex", fragment: "xrHudFragment")
        self.linePipeline = try makePremultipliedPipeline(vertex: "xrLineVertex", fragment: "xrLineFragment")
        self.glyphPipeline = try makePremultipliedPipeline(vertex: "xrGlyphVertex", fragment: "xrGlyphFragment")
        self.hudSlots = try (0..<3).map { _ in try XrHudSurface(device: device) }

        self.lineBuffers = try (0..<3).map { _ in
            try (0..<2).map { _ in
                guard let b = device.makeBuffer(
                    length: Self.maxLineVertices * MemoryLayout<LineVertex>.stride,
                    options: .storageModeShared
                ) else { throw SetupError.bufferAllocation }
                return b
            }
        }
        self.glyphBuffers = try (0..<3).map { _ in
            try (0..<2).map { _ in
                guard let b = device.makeBuffer(
                    length: Self.maxGlyphVertices * MemoryLayout<GlyphVertex>.stride,
                    options: .storageModeShared
                ) else { throw SetupError.bufferAllocation }
                return b
            }
        }
        self.lineVertices.reserveCapacity(1_024 * 6)
        self.glyphVertices.reserveCapacity(512 * 6)
    }

    func advanceFrame(deltaTime: Float, compactMode: Bool) {
        frameSlot = (frameSlot + 1) % 3
        let target = compactMode ? Self.compactBounds : Self.forwardBounds
        let clampedDt = min(max(deltaTime, 0.0), 0.1)
        let alpha = 1.0 - exp(-10.0 * clampedDt)
        currentBounds.left += (target.left - currentBounds.left) * alpha
        currentBounds.right += (target.right - currentBounds.right) * alpha
        currentBounds.bottom += (target.bottom - currentBounds.bottom) * alpha
        currentBounds.top += (target.top - currentBounds.top) * alpha
        currentBounds.depth += (target.depth - currentBounds.depth) * alpha
    }

    func prepareHud(
        sceneBytes: [UInt8],
        compactMode: Bool,
        statusCaption: String?,
        showStatusAlertStyle: Bool,
        nowTime: CFTimeInterval
    ) {
        let urgent = (compactMode != lastHudCompact) || (statusCaption ?? "") != lastCaption
        guard urgent || (nowTime - lastHudRasterTime) >= Self.hudMinRefreshInterval else { return }
        let caption = statusCaption ?? ""
        guard urgent || sceneBytes != lastSceneBytes else { return }

        hudSlot = (hudSlot + 1) % hudSlots.count
        let surface = hudSlots[hudSlot]
        surface.begin()
        defer { surface.end() }

        var ctx = surface.context
        ctx.clear(CGRect(x: 0, y: 0, width: XrHudSurface.width, height: XrHudSurface.height))
        ctx.saveGState()
        ctx.translateBy(x: 0, y: CGFloat(XrHudSurface.height))
        ctx.scaleBy(x: 1, y: -1)
        ctx.setAllowsAntialiasing(true)
        ctx.setShouldAntialias(true)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        ctx.setShadow(offset: .zero, blur: 2.5, color: CGColor(gray: 0, alpha: 0.95))

        if !sceneBytes.isEmpty && !showStatusAlertStyle {
            do {
                _ = try sceneRenderer.render(sceneBytes, into: ctx)
            } catch {
                if surface.resetContext() {
                    ctx = surface.context
                    ctx.saveGState()
                    ctx.translateBy(x: 0, y: CGFloat(XrHudSurface.height))
                    ctx.scaleBy(x: 1, y: -1)
                } else {
                    surface.clearPixels()
                    return
                }
            }
        }
        if !caption.isEmpty {
            drawStatusCaption(caption, isAlert: showStatusAlertStyle, context: ctx)
        }
        ctx.restoreGState()

        lastSceneBytes = sceneBytes
        lastCaption = caption
        lastHudCompact = compactMode
        lastHudRasterTime = nowTime
    }

    func encodeEye(
        index: Int,
        drawable: LayerRenderer.Drawable,
        headFromOriginMatrix head: simd_float4x4,
        headInv3x3: simd_float3x3,
        qArkitFromCabin: simd_quatf,
        qArkitFromScene: simd_quatf,
        frame: FlightDeckFrame?,
        trackingDegraded: Bool,
        designatedTrackId: UInt64?,
        showCoAltitudeStems: Bool,
        showOffAxisCues: Bool,
        declutterMode: TrafficXrDeclutterMode,
        pass1MapActive: Bool = false,
        encoder: MTLRenderCommandEncoder
    ) {
        guard index < 2 else { return }
        let view = drawable.views[index]
        let map = view.textureMap
        let tex = drawable.colorTextures[map.textureIndex]
        let vpW = map.viewport.width > 0 ? Float(map.viewport.width) : Float(tex.width)
        let vpH = map.viewport.height > 0 ? Float(map.viewport.height) : Float(tex.height)
        let viewport = SIMD2<Float>(vpW, vpH)
        if map.viewport.width > 0 && map.viewport.height > 0 {
            encoder.setViewport(map.viewport)
        }
        let projection = drawable.computeProjection(viewIndex: index)
        let viewFromWorld = simd_inverse(head * view.transform)
        let vpWorld = projection * viewFromWorld

        lineVertices.removeAll(keepingCapacity: true)
        glyphVertices.removeAll(keepingCapacity: true)

        let opacity = frame?.blend.symbologyOpacity ?? 0.9
        let green = Self.rgb(AvionicsColorSystem.active, alpha: min(max(opacity * 0.92, 0.35), 0.98))

        // 1. Degraded-tracking / no-strokes fallback `-W-` nose waterline only.
        // Live flight frames already draw the single `-W-` inside `hwd3dStrokesEnu`, and compact
        // off-axis mode intentionally suppresses the forward waterline.
        let cabinOrigin = SIMD3<Float>(head.columns.3.x, head.columns.3.y, head.columns.3.z)
        let cabinMat = Self.translationMatrix(cabinOrigin) * simd_float4x4(qArkitFromCabin)
        let vpCabin = vpWorld * cabinMat
        let isCompact = frame?.instruments.hwdCompactMode ?? false
        if !isCompact && (trackingDegraded || (frame?.instruments.hwd3dStrokesEnu.isEmpty ?? true)) {
            appendCabinWaterline(vpCabin: vpCabin, viewport: viewport, color: green)
        }

        // 2. Outside conformal 3D elements (ONLY when tracking is healthy & live frame exists).
        if !trackingDegraded, let frame {
            let sceneMat = simd_float4x4(qArkitFromScene)
            let sceneFromEnu = Self.sceneFromEnuMatrix
            let vpEnuCollimated = vpWorld * sceneMat * sceneFromEnu
            let vpEnuAtEye = vpWorld * Self.translationMatrix(cabinOrigin) * sceneMat * sceneFromEnu

            // 2a. Collimated HWD 3D unit-sphere strokes (horizon line, pitch ladder, flight path cues)
            // Keep finite non-zero reversed-Z depth (`0.001 * w` ≈ 100 m) for hardware depth-tile retention.
            for (a, b) in frame.instruments.hwd3dStrokesEnu {
                var ca = vpEnuCollimated * SIMD4<Float>(a, 0.0)
                var cb = vpEnuCollimated * SIMD4<Float>(b, 0.0)
                ca.z = 0.001 * max(ca.w, 0.0)
                cb.z = 0.001 * max(cb.w, 0.0)
                appendSegment(ca, cb, width: 2.8, color: green, viewport: viewport)
            }

            // 2b. 3D runway outlines, centerlines, and 3° HITS approach gates
            appendRunways(frame.terrain.runways, vp: vpEnuAtEye, viewport: viewport, opacity: opacity)

            // 2b-2. Conformal 3D airspace rim fallback (only when Pass 1 MapLibre airspace is inactive).
            if !pass1MapActive {
                appendAirspaceVolumes(frame.airspaces, vp: vpEnuAtEye, viewport: viewport, opacity: opacity)
            }

            // 2c. Conformal 3D ADS-B traffic targets (Panel ADS-B priority) + off-boresight arrows
            appendTraffic(
                frame.traffic,
                vpEnuAtEye: vpEnuAtEye,
                vpCabin: vpCabin,
                headForwardWorld: simd_normalize(SIMD3<Float>(-head.columns.2.x, -head.columns.2.y, -head.columns.2.z)),
                headInv3x3: headInv3x3,
                qArkitFromScene: qArkitFromScene,
                viewport: viewport,
                designatedTrackId: designatedTrackId,
                showCoAltitudeStems: showCoAltitudeStems,
                showOffAxisCues: showOffAxisCues,
                declutterMode: declutterMode,
                opacity: opacity
            )
        }

        // Encode capsule lines with finite non-zero reversed-Z depth write so Vision Pro hardware
        // depth-tile culling never drops above-horizon symbology.
        encoder.setDepthStencilState(depthWriteAlwaysState)
        if !lineVertices.isEmpty && lineVertices.count <= Self.maxLineVertices {
            let buf = lineBuffers[frameSlot][index]
            lineVertices.withUnsafeBytes { raw in
                if let base = raw.baseAddress {
                    buf.contents().copyMemory(from: base, byteCount: raw.count)
                }
            }
            encoder.setRenderPipelineState(linePipeline)
            encoder.setVertexBuffer(buf, offset: 0, index: 0)
            for passIdx: UInt32 in [0, 1] {
                var p = passIdx
                encoder.setFragmentBytes(&p, length: MemoryLayout<UInt32>.size, index: 0)
                encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: lineVertices.count)
            }
        }

        // Encode billboarded PANEL_GLYPHS text labels.
        if let atlasTexture, !glyphVertices.isEmpty && glyphVertices.count <= Self.maxGlyphVertices {
            let buf = glyphBuffers[frameSlot][index]
            glyphVertices.withUnsafeBytes { raw in
                if let base = raw.baseAddress {
                    buf.contents().copyMemory(from: base, byteCount: raw.count)
                }
            }
            encoder.setRenderPipelineState(glyphPipeline)
            encoder.setVertexBuffer(buf, offset: 0, index: 0)
            encoder.setFragmentTexture(atlasTexture.texture, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: glyphVertices.count)
        }

        // 3. Collimated optical-infinity Indicate 2D HUD quad (w = 0, locked to eye direction).
        let vpHud = vpWorld * head
        let b = currentBounds
        let corners: [(SIMD4<Float>, SIMD2<Float>)] = [
            (SIMD4<Float>(b.left, b.top, b.depth, 0), SIMD2<Float>(0, 0)),
            (SIMD4<Float>(b.left, b.bottom, b.depth, 0), SIMD2<Float>(0, 1)),
            (SIMD4<Float>(b.right, b.top, b.depth, 0), SIMD2<Float>(1, 0)),
            (SIMD4<Float>(b.right, b.top, b.depth, 0), SIMD2<Float>(1, 0)),
            (SIMD4<Float>(b.left, b.bottom, b.depth, 0), SIMD2<Float>(0, 1)),
            (SIMD4<Float>(b.right, b.bottom, b.depth, 0), SIMD2<Float>(1, 1)),
        ]
        let hudVerts = corners.map { corner -> HudVertex in
            var pos = vpHud * corner.0
            pos.z = 0.001 * max(pos.w, 0.0)
            return HudVertex(position: pos, uv: corner.1)
        }
        encoder.setRenderPipelineState(hudPipeline)
        hudVerts.withUnsafeBytes { raw in
            if let base = raw.baseAddress {
                encoder.setVertexBytes(base, length: raw.count, index: 0)
            }
        }
        encoder.setFragmentTexture(hudSlots[hudSlot].texture, index: 0)
        encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: hudVerts.count)
    }

    private func appendCabinWaterline(vpCabin: simd_float4x4, viewport: SIMD2<Float>, color: SIMD4<Float>) {
        let z: Float = -2.4
        let segs: [(SIMD3<Float>, SIMD3<Float>)] = [
            (SIMD3(-0.078, 0.0, z), SIMD3(-0.028, 0.0, z)),
            (SIMD3(-0.028, 0.0, z), SIMD3(-0.014, -0.015, z)),
            (SIMD3(-0.014, -0.015, z), SIMD3(0.0, -0.004, z)),
            (SIMD3(0.0, -0.004, z), SIMD3(0.014, -0.015, z)),
            (SIMD3(0.014, -0.015, z), SIMD3(0.028, 0.0, z)),
            (SIMD3(0.028, 0.0, z), SIMD3(0.078, 0.0, z)),
        ]
        for (a, b) in segs {
            var ca = vpCabin * SIMD4<Float>(a, 0.0)
            var cb = vpCabin * SIMD4<Float>(b, 0.0)
            ca.z = 0.001 * max(ca.w, 0.0)
            cb.z = 0.001 * max(cb.w, 0.0)
            appendSegment(ca, cb, width: 3.2, color: color, viewport: viewport)
        }
    }

    private func appendAirspaceVolumes(
        _ airspaces: [AirspaceVolumeMesh],
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        opacity: Float
    ) {
        guard !airspaces.isEmpty else { return }
        let ordered = airspaces.sorted { lhs, rhs in
            if lhs.ownshipInside != rhs.ownshipInside { return lhs.ownshipInside }
            if lhs.active != rhs.active { return lhs.active }
            return simd_length_squared(lhs.labelAnchorEnuM) < simd_length_squared(rhs.labelAnchorEnuM)
        }
        var emittedSegments = 0
        let maxSegments = 1_200
        var emittedLabels = 0
        let maxLabels = 8

        for vol in ordered {
            guard emittedSegments < maxSegments else { break }
            let alpha = min(max(opacity * (vol.ownshipInside ? 0.92 : (vol.active ? 0.62 : 0.34)), 0.18), 0.96)
            let lineWidth: Float = vol.ownshipInside ? 2.6 : 1.8
            let color = SIMD4<Float>(vol.rgb.x, vol.rgb.y, vol.rgb.z, alpha)
            for (a, b) in vol.rimSegmentsEnuM {
                guard emittedSegments < maxSegments else { break }
                let ca = vp * SIMD4<Float>(a, 1.0)
                let cb = vp * SIMD4<Float>(b, 1.0)
                appendSegment(ca, cb, width: lineWidth, color: color, viewport: viewport)
                emittedSegments += 1
            }

            if emittedLabels < maxLabels && !vol.label.isEmpty {
                let clip = vp * SIMD4<Float>(vol.labelAnchorEnuM, 1.0)
                if clip.w > 1.0 {
                    let ndc = SIMD2<Float>(clip.x / clip.w, clip.y / clip.w)
                    if abs(ndc.x) <= 0.92 && abs(ndc.y) <= 0.92 {
                        let scale: Float = vol.ownshipInside ? 1.8 : 1.5
                        let labelColor = SIMD4<Float>(vol.rgb.x, vol.rgb.y, vol.rgb.z, min(alpha + 0.15, 0.98))
                        appendGlyphString(vol.label, startNdc: ndc, pixelScale: scale, color: labelColor, viewport: viewport)
                        emittedLabels += 1
                    }
                }
            }
        }
    }

    private func appendRunways(
        _ runways: [RunwayOverlay3D],
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        opacity: Float
    ) {
        let edgeColor = Self.rgb(AvionicsColorSystem.commanded, alpha: min(max(opacity * 0.90, 0.30), 0.95))
        let centerColor = SIMD4<Float>(1.0, 1.0, 1.0, min(max(opacity * 0.72, 0.25), 0.85))
        let gateColor = Self.rgb(AvionicsColorSystem.plan, alpha: min(max(opacity * 0.75, 0.25), 0.88))

        for runway in runways.prefix(4) {
            let corners = runway.cornersEnuM
            if corners.count >= 4 {
                for i in 0..<corners.count {
                    let a = vp * SIMD4<Float>(corners[i], 1.0)
                    let b = vp * SIMD4<Float>(corners[(i + 1) % corners.count], 1.0)
                    appendSegment(a, b, width: 2.8, color: edgeColor, viewport: viewport)
                }
            }
            let cl = runway.centerlineEnuM
            if cl.count >= 2 {
                for i in 0..<(cl.count - 1) {
                    let a = vp * SIMD4<Float>(cl[i], 1.0)
                    let b = vp * SIMD4<Float>(cl[i + 1], 1.0)
                    appendSegment(a, b, width: 2.0, color: centerColor, viewport: viewport)
                }
            }
            for gate in runway.glideslopeGatesEnuM.prefix(10) where gate.count >= 4 {
                for i in 0..<gate.count {
                    let a = vp * SIMD4<Float>(gate[i], 1.0)
                    let b = vp * SIMD4<Float>(gate[(i + 1) % gate.count], 1.0)
                    appendSegment(a, b, width: 2.2, color: gateColor, viewport: viewport)
                }
            }
        }
    }

    private func appendTraffic(
        _ targets: [TrafficTarget],
        vpEnuAtEye: simd_float4x4,
        vpCabin: simd_float4x4,
        headForwardWorld: SIMD3<Float>,
        headInv3x3: simd_float3x3,
        qArkitFromScene: simd_quatf,
        viewport: SIMD2<Float>,
        designatedTrackId: UInt64?,
        showCoAltitudeStems: Bool,
        showOffAxisCues: Bool,
        declutterMode: TrafficXrDeclutterMode,
        opacity: Float
    ) {
        let filtered = targets.filter { t in
            guard !t.ownshipShadow, t.active else { return false }
            switch declutterMode {
            case .all: return true
            case .relevant: return (!t.onGround && t.slantRangeNm <= 12.0 && abs(t.relAltitudeHundredsFt) <= 35) || t.threat >= .proximate || designatedTrackId == t.trackId
            case .threatsOnly: return t.threat >= .proximate || designatedTrackId == t.trackId
            }
        }
        // Panel ADS-B & higher threat prioritized cleanly.
        let ordered = filtered.sorted { lhs, rhs in
            if lhs.threat != rhs.threat { return lhs.threat > rhs.threat }
            let lhsPanel = (lhs.sourceMask & TrafficTarget.sourceMaskPanel) != 0
            let rhsPanel = (rhs.sourceMask & TrafficTarget.sourceMaskPanel) != 0
            if lhsPanel != rhsPanel { return lhsPanel }
            return lhs.slantRangeNm < rhs.slantRangeNm
        }

        let enuToWorld = simd_float3x3(qArkitFromScene) * Self.sceneFromEnu3x3
        var offAxisCandidates: [(dot: Float, angleRad: Float, color: SIMD4<Float>, threat: TrafficThreatLevel)] = []

        for target in ordered.prefix(24) {
            let posEnu = target.offsetEnuM
            let distM = simd_length(posEnu)
            guard distM.isFinite && distM > 15.0 else { continue }
            let dirEnu = posEnu / distM
            let clip = vpEnuAtEye * SIMD4<Float>(dirEnu, 0.0)
            let isDesignated = designatedTrackId == target.trackId
            let color = Self.trafficColor(threat: target.threat, isDesignated: isDesignated, opacity: opacity)

            let worldDir = simd_normalize(enuToWorld * dirEnu)
            let forwardDot = simd_dot(worldDir, headForwardWorld)

            if clip.w > 0.001 {
                let ndc = SIMD2<Float>(clip.x / clip.w, clip.y / clip.w)
                if abs(ndc.x) <= 1.05 && abs(ndc.y) <= 1.05 {
                    let s: Float = isDesignated ? 0.028 : 0.020
                    let rightPx = SIMD2<Float>(s * viewport.x * 0.5, 0)
                    let upPx = SIMD2<Float>(0, s * viewport.x * 0.5)
                    let centerPx = SIMD2<Float>(ndc.x, ndc.y)
                    appendNdcDiamond(centerNdc: centerPx, halfSizePx: rightPx.x, color: color, viewport: viewport)
                    if isDesignated {
                        appendNdcDiamond(centerNdc: centerPx, halfSizePx: rightPx.x * 1.45, color: color, viewport: viewport)
                    }

                    // Velocity vector (15-second projected track)
                    if simd_length_squared(target.velocityEnuMps) > 4.0 {
                        let tipEnu = posEnu + target.velocityEnuMps * 15.0
                        let tipClip = vpEnuAtEye * SIMD4<Float>(tipEnu, 1.0)
                        let baseClip = vpEnuAtEye * SIMD4<Float>(posEnu, 1.0)
                        appendSegment(baseClip, tipClip, width: 2.2, color: color, viewport: viewport)
                    }

                    // Optional co-altitude vertical stem to ownship horizon plane
                    if showCoAltitudeStems && abs(posEnu.z) > 25.0 {
                        let groundEnu = SIMD3<Float>(posEnu.x, posEnu.y, 0.0)
                        appendSegment(
                            vpEnuAtEye * SIMD4<Float>(posEnu, 1.0),
                            vpEnuAtEye * SIMD4<Float>(groundEnu, 1.0),
                            width: 1.5,
                            color: SIMD4<Float>(color.x, color.y, color.z, color.w * 0.55),
                            viewport: viewport
                        )
                    }

                    // Crisp two-line PANEL_GLYPHS label (callsign + relative altitude trend)
                    let relSign = target.relAltitudeHundredsFt >= 0 ? "+" : ""
                    let line1 = target.callsign.isEmpty ? target.addressHex : target.callsign
                    let line2 = "\(relSign)\(String(format: "%02d", target.relAltitudeHundredsFt))\(target.verticalTrend.arrow)"
                    let labelOriginNdc = centerPx + SIMD2<Float>((rightPx.x + 8.0) * 2.0 / viewport.x, 0.0)
                    appendGlyphString(line1, startNdc: labelOriginNdc, pixelScale: 2.2, color: color, viewport: viewport)
                    let line2Ndc = labelOriginNdc - SIMD2<Float>(0, Float(glyphAtlas.cellHeight + 3) * 2.2 * 2.0 / viewport.y)
                    appendGlyphString(line2, startNdc: line2Ndc, pixelScale: 2.0, color: color, viewport: viewport)
                }
            }

            if showOffAxisCues && forwardDot < cosf(28.0 * .pi / 180.0) {
                // Bug #4 fix: compute off-axis arrow angle from center-head basis so left and right
                // eyes agree identically even when a target is directly behind the pilot.
                let angleRad = XrProjectionMath.offAxisHeadAngleRad(worldDir: worldDir, headInv3x3: headInv3x3)
                offAxisCandidates.append((forwardDot, angleRad, color, target.threat))
            }
        }

        // Up to 3 off-boresight perimeter edge arrows pointing toward targets > 28° off head axis.
        if showOffAxisCues && !offAxisCandidates.isEmpty {
            let topCues = offAxisCandidates.sorted {
                if $0.threat != $1.threat { return $0.threat > $1.threat }
                return $0.dot > $1.dot
            }.prefix(3)
            for cue in topCues {
                let dir = SIMD2<Float>(cosf(cue.angleRad), sinf(cue.angleRad))
                let tip = dir * 0.56
                let tail = dir * 0.44
                let perp = SIMD2<Float>(-dir.y, dir.x) * 0.045
                let tipClip = SIMD4<Float>(tip.x, tip.y, 0.001, 1.0)
                let tailClip = SIMD4<Float>(tail.x, tail.y, 0.001, 1.0)
                let wingL = SIMD4<Float>(tail.x + perp.x, tail.y + perp.y, 0.001, 1.0)
                let wingR = SIMD4<Float>(tail.x - perp.x, tail.y - perp.y, 0.001, 1.0)
                appendSegment(tailClip, tipClip, width: 3.0, color: cue.color, viewport: viewport)
                appendSegment(wingL, tipClip, width: 2.6, color: cue.color, viewport: viewport)
                appendSegment(wingR, tipClip, width: 2.6, color: cue.color, viewport: viewport)
            }
        }
        _ = vpCabin
    }

    private func appendNdcDiamond(centerNdc: SIMD2<Float>, halfSizePx: Float, color: SIMD4<Float>, viewport: SIMD2<Float>) {
        let dx = halfSizePx * 2.0 / viewport.x
        let dy = halfSizePx * 2.0 / viewport.y
        let n = SIMD4<Float>(centerNdc.x, centerNdc.y + dy, 0.001, 1.0)
        let e = SIMD4<Float>(centerNdc.x + dx, centerNdc.y, 0.001, 1.0)
        let s = SIMD4<Float>(centerNdc.x, centerNdc.y - dy, 0.001, 1.0)
        let w = SIMD4<Float>(centerNdc.x - dx, centerNdc.y, 0.001, 1.0)
        appendSegment(n, e, width: 2.8, color: color, viewport: viewport)
        appendSegment(e, s, width: 2.8, color: color, viewport: viewport)
        appendSegment(s, w, width: 2.8, color: color, viewport: viewport)
        appendSegment(w, n, width: 2.8, color: color, viewport: viewport)
    }

    private func appendGlyphString(
        _ text: String,
        startNdc: SIMD2<Float>,
        pixelScale: Float,
        color: SIMD4<Float>,
        viewport: SIMD2<Float>
    ) {
        guard let atlasTexture else { return }
        let gw = Float(atlasTexture.cellWidth) * pixelScale * 2.0 / viewport.x
        let gh = Float(atlasTexture.cellHeight) * pixelScale * 2.0 / viewport.y
        let adv = Float(atlasTexture.advance) * pixelScale * 2.0 / viewport.x
        var cursorX = startNdc.x
        for scalar in text.unicodeScalars {
            guard glyphVertices.count + 6 <= Self.maxGlyphVertices else { return }
            guard let entry = atlasTexture.entry(for: scalar.value) else {
                cursorX += adv
                continue
            }
            let x0 = cursorX
            let x1 = cursorX + gw
            let y1 = startNdc.y + gh * 0.5
            let y0 = startNdc.y - gh * 0.5
            glyphVertices.append(GlyphVertex(position: SIMD4(x0, y1, 0.001, 1), uv: SIMD2(entry.u0, entry.v0), color: color))
            glyphVertices.append(GlyphVertex(position: SIMD4(x0, y0, 0.001, 1), uv: SIMD2(entry.u0, entry.v1), color: color))
            glyphVertices.append(GlyphVertex(position: SIMD4(x1, y1, 0.001, 1), uv: SIMD2(entry.u1, entry.v0), color: color))
            glyphVertices.append(GlyphVertex(position: SIMD4(x1, y1, 0.001, 1), uv: SIMD2(entry.u1, entry.v0), color: color))
            glyphVertices.append(GlyphVertex(position: SIMD4(x0, y0, 0.001, 1), uv: SIMD2(entry.u0, entry.v1), color: color))
            glyphVertices.append(GlyphVertex(position: SIMD4(x1, y0, 0.001, 1), uv: SIMD2(entry.u1, entry.v1), color: color))
            cursorX += adv
        }
    }

    private func appendSegment(
        _ start: SIMD4<Float>,
        _ end: SIMD4<Float>,
        width: Float,
        color: SIMD4<Float>,
        viewport: SIMD2<Float>
    ) {
        guard lineVertices.count + 6 <= Self.maxLineVertices else { return }
        guard width > 0, width.isFinite, viewport.x > 0, viewport.y > 0,
              (0..<4).allSatisfy({ start[$0].isFinite && end[$0].isFinite })
        else { return }
        var a = start
        var b = end
        // Reversed-Z Metal depth clipping (0 <= z <= w).
        let planes = [SIMD4<Float>(0, 0, 1, 0), SIMD4<Float>(0, 0, -1, 1), SIMD4<Float>(0, 0, 0, 1)]
        for plane in planes {
            let epsilon: Float = (plane.w == 1 && plane.z == 0) ? 0.001 : 0
            let da = simd_dot(a, plane) - epsilon
            let db = simd_dot(b, plane) - epsilon
            if da < 0 && db < 0 { return }
            if da < 0 { a = simd_mix(a, b, SIMD4(repeating: da / (da - db))) }
            else if db < 0 { b = simd_mix(a, b, SIMD4(repeating: da / (da - db))) }
        }
        let delta = (SIMD2(b.x, b.y) / b.w - SIMD2(a.x, a.y) / a.w) * viewport * 0.5
        let length = simd_length(delta)
        guard length > 0.001, length.isFinite else { return }
        let tangent = delta / length
        let normal = SIMD2(-tangent.y, tangent.x)
        let radius = width * 0.5
        let extent = radius + 1.0
        for index in 0..<6 {
            let isEnd = index == 1 || index == 4 || index == 5
            let isAbove = index == 2 || index == 3 || index == 5
            let p = SIMD2(isEnd ? length + extent : -extent, isAbove ? extent : -extent)
            var base = p.x < 0 ? a : b
            // Enforce finite non-zero reversed-Z depth (`>= 0.001 * w`) so distant segments keep
            // Vision Pro hardware depth-tiles alive.
            base.z = max(base.z, 0.001 * base.w)
            let offset = (tangent * (p.x < 0 ? p.x : p.x - length) + normal * p.y) * 2.0 / viewport
            lineVertices.append(
                LineVertex(
                    position: base + SIMD4(offset.x * base.w, offset.y * base.w, 0, 0),
                    color: color,
                    capsule: SIMD4(p.x, p.y, length, radius)
                )
            )
        }
    }

    private func drawStatusCaption(_ text: String, isAlert: Bool, context: CGContext) {
        let font = CTFontCreateWithName("Menlo-Bold" as CFString, isAlert ? 22 : 16, nil)
        let color = isAlert
            ? CGColor(red: 1.0, green: 0.72, blue: 0.14, alpha: 1.0)
            : CGColor(red: 0.35, green: 0.95, blue: 0.55, alpha: 0.95)
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color]
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attrs))
        let width = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
        let x = max((CGFloat(XrHudSurface.width) - width) * 0.5, 24.0)
        let y: CGFloat = isAlert ? 290.0 : 576.0

        let padX: CGFloat = isAlert ? 18 : 14
        let padY: CGFloat = isAlert ? 10 : 6
        let boxH: CGFloat = isAlert ? 34 : 22
        let boxY: CGFloat = isAlert ? (y - 26 - padY) : (y - 17 - padY)
        let box = CGRect(x: x - padX, y: boxY, width: width + padX * 2, height: boxH + padY * 2)
        context.saveGState()
        context.setShadow(offset: .zero, blur: 0, color: nil)
        context.setFillColor(
            isAlert
                ? CGColor(red: 0.08, green: 0.05, blue: 0.0, alpha: 0.78)
                : CGColor(red: 0.02, green: 0.06, blue: 0.04, alpha: 0.72)
        )
        context.setStrokeColor(color)
        context.setLineWidth(isAlert ? 2.0 : 1.0)
        let path = CGPath(roundedRect: box, cornerWidth: isAlert ? 10 : 8, cornerHeight: isAlert ? 10 : 8, transform: nil)
        context.addPath(path)
        context.drawPath(using: .fillStroke)
        context.restoreGState()

        context.saveGState()
        context.translateBy(x: x, y: y)
        context.scaleBy(x: 1, y: -1)
        context.textPosition = .zero
        CTLineDraw(line, context)
        context.restoreGState()
    }

    private static let sceneFromEnuMatrix = simd_float4x4(columns: (
        SIMD4<Float>(1, 0, 0, 0),
        SIMD4<Float>(0, 0, -1, 0),
        SIMD4<Float>(0, 1, 0, 0),
        SIMD4<Float>(0, 0, 0, 1)
    ))

    private static let sceneFromEnu3x3 = simd_float3x3(columns: (
        SIMD3<Float>(1, 0, 0),
        SIMD3<Float>(0, 0, -1),
        SIMD3<Float>(0, 1, 0)
    ))

    private static func translationMatrix(_ t: SIMD3<Float>) -> simd_float4x4 {
        var m = matrix_identity_float4x4
        m.columns.3 = SIMD4<Float>(t.x, t.y, t.z, 1.0)
        return m
    }

    private static func rgb(_ token: AvionicsRgb, alpha: Float) -> SIMD4<Float> {
        SIMD4<Float>(Float(token.redUnit), Float(token.greenUnit), Float(token.blueUnit), alpha)
    }

    private static func trafficColor(threat: TrafficThreatLevel, isDesignated: Bool, opacity: Float) -> SIMD4<Float> {
        let alpha = min(max(opacity * 0.96, 0.45), 1.0)
        if isDesignated { return rgb(AvionicsColorSystem.active, alpha: alpha) }
        switch threat {
        case .other: return rgb(AvionicsColorSystem.value, alpha: alpha)
        case .proximate: return rgb(AvionicsColorSystem.commanded, alpha: alpha)
        case .trafficAdvisory: return rgb(AvionicsColorSystem.caution, alpha: alpha)
        case .resolutionAdvisory: return rgb(AvionicsColorSystem.warning, alpha: alpha)
        }
    }
}
