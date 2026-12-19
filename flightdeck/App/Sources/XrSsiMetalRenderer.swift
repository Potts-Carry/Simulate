import CompositorServices
import CoreGraphics
import FlightDeckKit
import Foundation
import Metal
import simd

/// Same-frame Pass 2 renderer for the floating 3D Spatial Situation Instrument (`SSI`):
/// - Independent depth sub-pass after Pass 1 terrain composite and before Pass 3 HWD.
/// - Spherical / cylindrical fragment-clipping Metal shader locking the physical SSI to ~35 cm
///   diameter (`radius = 0.175 m`) across all zoom scales, expanding to unbounded in `VrPlanning`.
/// - Drapes geo-referenced d-TPP procedure plates onto `ssi.plateQuadEnuM`.
/// - Renders pure-Rust `SsiRenderFrame` overlays: FPL route legs, waypoint pins, ownship chevron,
///   Panel-priority traffic chevrons, active airspace rings, and translucent glass clip rim.
final class XrSsiMetalRenderer {
    private struct SsiColorVertex {
        var position: SIMD4<Float>
        var localPos: SIMD3<Float>
        var color: SIMD4<Float>
    }

    private struct SsiTexVertex {
        var position: SIMD4<Float>
        var localPos: SIMD3<Float>
        var uv: SIMD2<Float>
    }

    private struct ClipUniforms {
        var mode: UInt32          // 0 = unbounded, 1 = spherical, 2 = cylindrical
        var radius: Float
        var halfHeight: Float
        var padding: Float = 0.0
    }

    private static let shaderSource = """
    #include <metal_stdlib>
    using namespace metal;

    struct ClipUniforms {
        uint mode;
        float radius;
        float halfHeight;
        float padding;
    };

    inline bool isClipped(float3 localPos, constant ClipUniforms &clip) {
        if (clip.mode == 1u) {
            return length(localPos) > clip.radius;
        }
        if (clip.mode == 2u) {
            return length(localPos.xz) > clip.radius || abs(localPos.y) > clip.halfHeight;
        }
        return false;
    }

    struct ColorVertexIn {
        float4 position;
        float3 localPos;
        float4 color;
    };

    struct ColorFragIn {
        float4 position [[position]];
        float3 localPos;
        float4 color;
    };

    vertex ColorFragIn ssiColorVertex(
        uint id [[vertex_id]],
        constant ColorVertexIn *verts [[buffer(0)]]
    ) {
        ColorVertexIn v = verts[id];
        return { v.position, v.localPos, v.color };
    }

    fragment float4 ssiColorFragment(
        ColorFragIn in [[stage_in]],
        constant ClipUniforms &clip [[buffer(0)]]
    ) {
        if (isClipped(in.localPos, clip)) {
            discard_fragment();
        }
        return float4(in.color.rgb * in.color.a, in.color.a);
    }

    struct TexVertexIn {
        float4 position;
        float3 localPos;
        float2 uv;
    };

    struct TexFragIn {
        float4 position [[position]];
        float3 localPos;
        float2 uv;
    };

    vertex TexFragIn ssiTexVertex(
        uint id [[vertex_id]],
        constant TexVertexIn *verts [[buffer(0)]]
    ) {
        TexVertexIn v = verts[id];
        return { v.position, v.localPos, v.uv };
    }

    fragment float4 ssiTexFragment(
        TexFragIn in [[stage_in]],
        texture2d<float> plateTex [[texture(0)]],
        constant ClipUniforms &clip [[buffer(0)]]
    ) {
        if (isClipped(in.localPos, clip)) {
            discard_fragment();
        }
        constexpr sampler linearSampler(filter::linear, address::clamp_to_edge);
        const float4 c = plateTex.sample(linearSampler, in.uv);
        if (c.a < 0.01f) {
            discard_fragment();
        }
        return float4(c.rgb * c.a * 0.92f, c.a * 0.92f);
    }

    fragment float4 ssiRimFragment(ColorFragIn in [[stage_in]]) {
        return float4(in.color.rgb * in.color.a, in.color.a);
    }
    """

    private static let maxLineVertices = 16_384
    private static let maxFillVertices = 4_096

    private let device: MTLDevice
    private let linePipeline: MTLRenderPipelineState
    private let fillPipeline: MTLRenderPipelineState
    private let texPipeline: MTLRenderPipelineState
    private let rimPipeline: MTLRenderPipelineState
    private let depthState: MTLDepthStencilState
    private var depthTextures: [MTLTexture] = []
    private var lineVerts: [SsiColorVertex] = []
    private var fillVerts: [SsiColorVertex] = []
    private var rimVerts: [SsiColorVertex] = []
    private var plateTexture: MTLTexture?
    private var plateImageObjectId: ObjectIdentifier?

    init(device: MTLDevice) throws {
        enum SetupError: Error { case depthState }
        let library = try device.makeLibrary(source: Self.shaderSource, options: nil)
        self.device = device

        func makePipeline(vertex: String, fragment: String, depthWrite: Bool) throws -> MTLRenderPipelineState {
            let desc = MTLRenderPipelineDescriptor()
            desc.vertexFunction = library.makeFunction(name: vertex)
            desc.fragmentFunction = library.makeFunction(name: fragment)
            desc.depthAttachmentPixelFormat = .depth32Float
            let color = desc.colorAttachments[0]
            color?.pixelFormat = .bgra8Unorm_srgb
            color?.isBlendingEnabled = true
            color?.sourceRGBBlendFactor = .one
            color?.destinationRGBBlendFactor = .oneMinusSourceAlpha
            color?.sourceAlphaBlendFactor = .one
            color?.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            _ = depthWrite
            return try device.makeRenderPipelineState(descriptor: desc)
        }

        self.linePipeline = try makePipeline(vertex: "ssiColorVertex", fragment: "ssiColorFragment", depthWrite: true)
        self.fillPipeline = try makePipeline(vertex: "ssiColorVertex", fragment: "ssiColorFragment", depthWrite: false)
        self.texPipeline = try makePipeline(vertex: "ssiTexVertex", fragment: "ssiTexFragment", depthWrite: true)
        self.rimPipeline = try makePipeline(vertex: "ssiColorVertex", fragment: "ssiRimFragment", depthWrite: false)

        let dsDesc = MTLDepthStencilDescriptor()
        dsDesc.depthCompareFunction = .greaterEqual // Reversed-Z
        dsDesc.isDepthWriteEnabled = true
        guard let ds = device.makeDepthStencilState(descriptor: dsDesc) else {
            throw SetupError.depthState
        }
        self.depthState = ds
        self.lineVerts.reserveCapacity(2_048)
        self.fillVerts.reserveCapacity(512)
        self.rimVerts.reserveCapacity(1_024)
    }

    func updatePinnedPlateImage(_ image: CGImage?) {
        guard let image else {
            plateTexture = nil
            plateImageObjectId = nil
            return
        }
        let oid = ObjectIdentifier(image)
        if oid == plateImageObjectId && plateTexture != nil { return }
        let width = image.width
        let height = image.height
        guard width > 0, height > 0 else { return }
        let bytesPerRow = width * 4
        var rgba = [UInt8](repeating: 0, count: bytesPerRow * height)
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: &rgba,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: bytesPerRow,
            space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue
        ) else { return }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))

        let desc = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm_srgb,
            width: width,
            height: height,
            mipmapped: false
        )
        desc.storageMode = .shared
        desc.usage = .shaderRead
        guard let tex = device.makeTexture(descriptor: desc) else { return }
        tex.label = "XR SSI d-TPP Plate"
        rgba.withUnsafeBytes { raw in
            if let base = raw.baseAddress {
                tex.replace(region: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0, withBytes: base, bytesPerRow: bytesPerRow)
            }
        }
        plateTexture = tex
        plateImageObjectId = oid
    }

    func encodeEye(
        index: Int,
        drawable: LayerRenderer.Drawable,
        headMatrix: simd_float4x4,
        ssiCenterWorld: SIMD3<Float>,
        qArkitFromCabin: simd_quatf,
        frame: XrSsiRenderFrame,
        commandBuffer: MTLCommandBuffer
    ) {
        guard frame.mode != .hidden else { return }
        let view = drawable.views[index]
        let map = view.textureMap
        let colorTex = drawable.colorTextures[map.textureIndex]
        ensureDepthTextures(matching: drawable)
        guard index < depthTextures.count else { return }

        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = colorTex
        pass.colorAttachments[0].slice = map.sliceIndex
        pass.colorAttachments[0].loadAction = .load
        pass.colorAttachments[0].storeAction = .store
        pass.depthAttachment.texture = depthTextures[index]
        pass.depthAttachment.loadAction = .clear
        pass.depthAttachment.storeAction = .dontCare
        pass.depthAttachment.clearDepth = 0.0 // Reversed-Z far

        guard let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: pass) else { return }
        encoder.label = "XR Pass2 SSI Eye \(index)"
        encoder.setDepthStencilState(depthState)

        let projection = drawable.computeProjection(viewIndex: index)
        let viewFromWorld = simd_inverse(headMatrix * view.transform)
        let vpWorld = projection * viewFromWorld

        // SSI rotation applies operator yaw/tilt relative to cabin boresight.
        let qYaw = simd_quatf(angle: -frame.yawOffsetDeg * (.pi / 180.0), axis: SIMD3<Float>(0, 1, 0))
        let qTilt = simd_quatf(angle: frame.tiltDeg * (.pi / 180.0), axis: SIMD3<Float>(1, 0, 0))
        let qSsiWorld = qArkitFromCabin * qTilt * qYaw
        var worldFromSsi = simd_float4x4(qSsiWorld)
        worldFromSsi.columns.3 = SIMD4<Float>(ssiCenterWorld.x, ssiCenterWorld.y, ssiCenterWorld.z, 1.0)
        let vpSsi = vpWorld * worldFromSsi

        // Physical scale factor: ENU metres -> SSI local metres (locks ~35 cm diameter across zoom).
        let scale = Float(max(frame.metersPerWorldMeter, 1e-9))

        var clip = makeClipUniforms(frame.clipVolume)
        lineVerts.removeAll(keepingCapacity: true)
        fillVerts.removeAll(keepingCapacity: true)
        rimVerts.removeAll(keepingCapacity: true)

        let isUnbounded = (clip.mode == 0)
        let effectiveRadius: Float = isUnbounded ? 1.5 : clip.radius

        // 1. Subtle translucent base disc / tactical range rings inside the clip volume.
        buildBaseGridAndRings(vpSsi: vpSsi, radius: effectiveRadius, clip: clip)

        // 2. Pure-Rust SSI route segments, waypoints, ownship chevron, traffic, and airspace rings.
        buildOverlays(frame: frame, scale: scale, vpSsi: vpSsi)

        // 3. Glass rim around spherical / cylindrical clip volume (only when bounded).
        if !isUnbounded {
            buildClipRim(vpSsi: vpSsi, clip: clip)
        }

        // Draw translucent base fills first.
        if !fillVerts.isEmpty {
            encoder.setRenderPipelineState(fillPipeline)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            fillVerts.withUnsafeBytes { raw in
                if let base = raw.baseAddress {
                    encoder.setVertexBytes(base, length: raw.count, index: 0)
                    encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: fillVerts.count)
                }
            }
        }

        // Draw draped geo-referenced d-TPP plate if pinned.
        if let plateTexture, let quad = frame.plateQuadEnuM, quad.count == 4 {
            let p = quad.map { enuToLocal($0, scale: scale) }
            let uvs: [SIMD2<Float>] = [
                SIMD2(0, 0), SIMD2(1, 0), SIMD2(1, 1),
                SIMD2(0, 0), SIMD2(1, 1), SIMD2(0, 1),
            ]
            let verts = [p[0], p[1], p[2], p[0], p[2], p[3]].enumerated().map { idx, lp in
                SsiTexVertex(position: vpSsi * SIMD4<Float>(lp, 1.0), localPos: lp, uv: uvs[idx])
            }
            encoder.setRenderPipelineState(texPipeline)
            encoder.setFragmentTexture(plateTexture, index: 0)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            verts.withUnsafeBytes { raw in
                if let base = raw.baseAddress {
                    encoder.setVertexBytes(base, length: raw.count, index: 0)
                    encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: verts.count)
                }
            }
        }

        // Draw clipped 3D overlay lines (route, waypoints, ownship, traffic, airspace rings).
        if !lineVerts.isEmpty {
            encoder.setRenderPipelineState(linePipeline)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            lineVerts.withUnsafeBytes { raw in
                if let base = raw.baseAddress {
                    encoder.setVertexBytes(base, length: raw.count, index: 0)
                    encoder.drawPrimitives(type: .line, vertexStart: 0, vertexCount: lineVerts.count)
                }
            }
        }

        // Draw unclipped subtle glass rim around the floating SSI instrument.
        if !rimVerts.isEmpty {
            encoder.setRenderPipelineState(rimPipeline)
            rimVerts.withUnsafeBytes { raw in
                if let base = raw.baseAddress {
                    encoder.setVertexBytes(base, length: raw.count, index: 0)
                    encoder.drawPrimitives(type: .line, vertexStart: 0, vertexCount: rimVerts.count)
                }
            }
        }

        encoder.endEncoding()
    }

    private func buildBaseGridAndRings(vpSsi: simd_float4x4, radius: Float, clip: ClipUniforms) {
        let discColor = SIMD4<Float>(0.03, 0.08, 0.14, 0.42)
        let segs = 40
        for i in 0..<segs {
            let a0 = Float(i) / Float(segs) * 2.0 * .pi
            let a1 = Float(i + 1) / Float(segs) * 2.0 * .pi
            let p0 = SIMD3<Float>(cosf(a0) * radius, 0.0, sinf(a0) * radius)
            let p1 = SIMD3<Float>(cosf(a1) * radius, 0.0, sinf(a1) * radius)
            appendFillTri(SIMD3<Float>(0, 0, 0), p0, p1, vp: vpSsi, color: discColor)
        }

        let ringColor = SIMD4<Float>(0.24, 0.62, 0.86, 0.34)
        for frac: Float in [0.33, 0.66, 0.98] {
            let r = radius * frac
            appendHorizontalCircle(radius: r, y: 0.001, segs: 36, vp: vpSsi, color: ringColor, target: &lineVerts)
        }

        // Cardinal N/S/E/W crosshairs on the reference horizon plane.
        appendLine(SIMD3(-radius, 0.001, 0), SIMD3(radius, 0.001, 0), vp: vpSsi, color: ringColor, target: &lineVerts)
        appendLine(SIMD3(0, 0.001, -radius), SIMD3(0, 0.001, radius), vp: vpSsi, color: ringColor, target: &lineVerts)
        _ = clip
    }

    private func buildOverlays(frame: XrSsiRenderFrame, scale: Float, vpSsi: simd_float4x4) {
        let magenta = rgb(AvionicsColorSystem.plan, alpha: 0.95)
        let cyan = rgb(AvionicsColorSystem.commanded, alpha: 0.95)
        let green = rgb(AvionicsColorSystem.active, alpha: 0.98)

        // Flight plan route legs
        for seg in frame.routeSegmentsEnuM where seg.count >= 2 {
            let a = enuToLocal(seg[0], scale: scale)
            let b = enuToLocal(seg[1], scale: scale)
            appendLine(a, b, vp: vpSsi, color: magenta, target: &lineVerts)
        }

        // Waypoint pins (vertical stem + diamond cap)
        for wp in frame.waypointMarkers {
            let p = enuToLocal(wp.enuM, scale: scale)
            let col = wp.selected ? green : magenta
            appendLine(SIMD3(p.x, 0.0, p.z), p + SIMD3(0, 0.014, 0), vp: vpSsi, color: col, target: &lineVerts)
            appendMarkerDiamond(center: p + SIMD3(0, 0.014, 0), size: wp.selected ? 0.010 : 0.007, vp: vpSsi, color: col)
        }

        // Active airspace rings
        for ring in frame.airspaceRings {
            let c = ring.rgb.count >= 3
                ? SIMD4<Float>(ring.rgb[0], ring.rgb[1], ring.rgb[2], ring.ownshipInside ? 0.95 : 0.58)
                : cyan
            for seg in ring.ringSegmentsEnuM where seg.count >= 2 {
                let a = enuToLocal(seg[0], scale: scale)
                let b = enuToLocal(seg[1], scale: scale)
                appendLine(a, b, vp: vpSsi, color: c, target: &lineVerts)
            }
        }

        // Ownship chevron
        if let own = frame.ownshipMarker {
            let p = enuToLocal(own.enuM, scale: scale)
            let hdgRad = own.headingTrueDeg * (.pi / 180.0)
            let fwd = SIMD3<Float>(sinf(hdgRad), 0, -cosf(hdgRad))
            let right = SIMD3<Float>(cosf(hdgRad), 0, sinf(hdgRad))
            let nose = p + fwd * 0.018
            let tailL = p - fwd * 0.012 - right * 0.012
            let tailR = p - fwd * 0.012 + right * 0.012
            appendLine(nose, tailL, vp: vpSsi, color: green, target: &lineVerts)
            appendLine(nose, tailR, vp: vpSsi, color: green, target: &lineVerts)
            appendLine(tailL, tailR, vp: vpSsi, color: green, target: &lineVerts)
        }

        // Panel-priority traffic chevrons + 20 s velocity vector
        for t in frame.trafficMarkers {
            let p = enuToLocal(t.enuM, scale: scale)
            let col = trafficColor(threat: t.threat, selected: t.selected, panel: t.panelSourced)
            appendMarkerDiamond(center: p, size: t.selected ? 0.010 : 0.0065, vp: vpSsi, color: col)
            if t.velocityEnuMps.count >= 3 {
                let vel = SIMD3<Float>(t.velocityEnuMps[0], t.velocityEnuMps[2], -t.velocityEnuMps[1]) * (20.0 * scale)
                appendLine(p, p + vel, vp: vpSsi, color: col, target: &lineVerts)
            }
            if abs(p.y) > 0.005 {
                appendLine(p, SIMD3(p.x, 0, p.z), vp: vpSsi, color: SIMD4(col.x, col.y, col.z, col.w * 0.45), target: &lineVerts)
            }
        }
    }

    private func buildClipRim(vpSsi: simd_float4x4, clip: ClipUniforms) {
        let rimColor = SIMD4<Float>(0.55, 0.85, 1.0, 0.40)
        let r = clip.radius
        if clip.mode == 1 {
            // Spherical glass meridian + equatorial rings
            appendHorizontalCircle(radius: r, y: 0, segs: 64, vp: vpSsi, color: rimColor, target: &rimVerts)
            appendVerticalRing(radius: r, segs: 64, rotateY: 0, vp: vpSsi, color: rimColor * SIMD4(1, 1, 1, 0.6), target: &rimVerts)
            appendVerticalRing(radius: r, segs: 64, rotateY: .pi * 0.5, vp: vpSsi, color: rimColor * SIMD4(1, 1, 1, 0.6), target: &rimVerts)
        } else if clip.mode == 2 {
            // Cylindrical top & bottom rims + 4 vertical glass struts
            let hh = clip.halfHeight
            appendHorizontalCircle(radius: r, y: hh, segs: 64, vp: vpSsi, color: rimColor, target: &rimVerts)
            appendHorizontalCircle(radius: r, y: -hh, segs: 64, vp: vpSsi, color: rimColor, target: &rimVerts)
            for k in 0..<4 {
                let a = Float(k) * (.pi * 0.5)
                let x = cosf(a) * r
                let z = sinf(a) * r
                appendLine(SIMD3(x, -hh, z), SIMD3(x, hh, z), vp: vpSsi, color: rimColor * SIMD4(1, 1, 1, 0.6), target: &rimVerts)
            }
        }
    }

    private func appendHorizontalCircle(
        radius: Float,
        y: Float,
        segs: Int,
        vp: simd_float4x4,
        color: SIMD4<Float>,
        target: inout [SsiColorVertex]
    ) {
        for i in 0..<segs {
            let a0 = Float(i) / Float(segs) * 2.0 * .pi
            let a1 = Float(i + 1) / Float(segs) * 2.0 * .pi
            appendLine(
                SIMD3(cosf(a0) * radius, y, sinf(a0) * radius),
                SIMD3(cosf(a1) * radius, y, sinf(a1) * radius),
                vp: vp,
                color: color,
                target: &target
            )
        }
    }

    private func appendVerticalRing(
        radius: Float,
        segs: Int,
        rotateY: Float,
        vp: simd_float4x4,
        color: SIMD4<Float>,
        target: inout [SsiColorVertex]
    ) {
        let cy = cosf(rotateY)
        let sy = sinf(rotateY)
        for i in 0..<segs {
            let a0 = Float(i) / Float(segs) * 2.0 * .pi
            let a1 = Float(i + 1) / Float(segs) * 2.0 * .pi
            let x0 = cosf(a0) * radius
            let y0 = sinf(a0) * radius
            let x1 = cosf(a1) * radius
            let y1 = sinf(a1) * radius
            appendLine(
                SIMD3(x0 * cy, y0, x0 * sy),
                SIMD3(x1 * cy, y1, x1 * sy),
                vp: vp,
                color: color,
                target: &target
            )
        }
    }

    private func appendMarkerDiamond(center: SIMD3<Float>, size: Float, vp: simd_float4x4, color: SIMD4<Float>) {
        let n = center + SIMD3(0, 0, -size)
        let s = center + SIMD3(0, 0, size)
        let e = center + SIMD3(size, 0, 0)
        let w = center + SIMD3(-size, 0, 0)
        let u = center + SIMD3(0, size, 0)
        let d = center + SIMD3(0, -size, 0)
        appendLine(n, e, vp: vp, color: color, target: &lineVerts)
        appendLine(e, s, vp: vp, color: color, target: &lineVerts)
        appendLine(s, w, vp: vp, color: color, target: &lineVerts)
        appendLine(w, n, vp: vp, color: color, target: &lineVerts)
        appendLine(u, n, vp: vp, color: color, target: &lineVerts)
        appendLine(u, s, vp: vp, color: color, target: &lineVerts)
        appendLine(d, n, vp: vp, color: color, target: &lineVerts)
        appendLine(d, s, vp: vp, color: color, target: &lineVerts)
    }

    private func appendLine(
        _ a: SIMD3<Float>,
        _ b: SIMD3<Float>,
        vp: simd_float4x4,
        color: SIMD4<Float>,
        target: inout [SsiColorVertex]
    ) {
        guard target.count + 2 <= Self.maxLineVertices else { return }
        target.append(SsiColorVertex(position: vp * SIMD4<Float>(a, 1.0), localPos: a, color: color))
        target.append(SsiColorVertex(position: vp * SIMD4<Float>(b, 1.0), localPos: b, color: color))
    }

    private func appendFillTri(
        _ a: SIMD3<Float>,
        _ b: SIMD3<Float>,
        _ c: SIMD3<Float>,
        vp: simd_float4x4,
        color: SIMD4<Float>
    ) {
        guard fillVerts.count + 3 <= Self.maxFillVertices else { return }
        fillVerts.append(SsiColorVertex(position: vp * SIMD4<Float>(a, 1.0), localPos: a, color: color))
        fillVerts.append(SsiColorVertex(position: vp * SIMD4<Float>(b, 1.0), localPos: b, color: color))
        fillVerts.append(SsiColorVertex(position: vp * SIMD4<Float>(c, 1.0), localPos: c, color: color))
    }

    private func makeClipUniforms(_ volume: XrSsiClipVolume) -> ClipUniforms {
        switch volume {
        case .unbounded:
            ClipUniforms(mode: 0, radius: 1_000.0, halfHeight: 1_000.0)
        case let .spherical(radiusM):
            ClipUniforms(mode: 1, radius: max(radiusM, 0.05), halfHeight: max(radiusM, 0.05))
        case let .cylindrical(radiusM, halfHeightM):
            ClipUniforms(mode: 2, radius: max(radiusM, 0.05), halfHeight: max(halfHeightM, 0.03))
        }
    }

    private func enuToLocal(_ enu: [Float], scale: Float) -> SIMD3<Float> {
        guard enu.count >= 3 else { return .zero }
        return SIMD3<Float>(enu[0], enu[2], -enu[1]) * scale
    }

    private func ensureDepthTextures(matching drawable: LayerRenderer.Drawable) {
        let count = drawable.views.count
        if depthTextures.count == count,
           zip(depthTextures, drawable.views).allSatisfy({
               let t = drawable.colorTextures[$1.textureMap.textureIndex]
               return $0.width == t.width && $0.height == t.height
           }) {
            return
        }
        depthTextures = drawable.views.compactMap { view in
            let ref = drawable.colorTextures[view.textureMap.textureIndex]
            let desc = MTLTextureDescriptor.texture2DDescriptor(
                pixelFormat: .depth32Float,
                width: ref.width,
                height: ref.height,
                mipmapped: false
            )
            desc.storageMode = .private
            desc.usage = [.renderTarget]
            let tex = device.makeTexture(descriptor: desc)
            tex?.label = "XR Pass2 SSI Depth"
            return tex
        }
    }

    private func rgb(_ tok: AvionicsRgb, alpha: Float) -> SIMD4<Float> {
        SIMD4<Float>(Float(tok.redUnit), Float(tok.greenUnit), Float(tok.blueUnit), alpha)
    }

    private func trafficColor(threat: UInt8, selected: Bool, panel: Bool) -> SIMD4<Float> {
        if selected { return rgb(AvionicsColorSystem.active, alpha: 1.0) }
        switch threat {
        case 3: return rgb(AvionicsColorSystem.warning, alpha: 1.0)
        case 2: return rgb(AvionicsColorSystem.caution, alpha: 1.0)
        case 1: return rgb(AvionicsColorSystem.commanded, alpha: 0.96)
        default: return panel ? rgb(AvionicsColorSystem.active, alpha: 0.90) : rgb(AvionicsColorSystem.value, alpha: 0.85)
        }
    }
}
