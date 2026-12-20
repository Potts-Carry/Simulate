import CompositorServices
import CoreGraphics
import CoreText
import FlightDeckKit
import Foundation
import Metal
import simd

/// Same-frame Pass 2 renderer for the floating 3D Spatial Situation Instrument (`SSI`):
/// - Independent depth sub-pass after Pass 1 terrain composite and before Pass 3 HWD.
/// - Triple-buffered per-eye `MTLBuffer`s (`XrSsiBufferLayout`) — zero `setVertexBytes` > 4 KB.
/// - Dual `MTLDepthStencilState`s (`depthWriteEnabledState` vs `depthWriteDisabledState`).
/// - Real 3D depth-reconstructed spherical/cylindrical fragment-clipping composite pass
///   (`ssiGlobeClipVertex`/`ssiGlobeClipFragment`, writing premultiplied color + `[[depth(any)]]`).
/// - Screen-space AA capsule ribbons for all 3D lines (routes, waypoints, ownship, traffic,
///   airspace rings, and glass clip rim) + geo-referenced d-TPP plate draping.
final class XrSsiMetalRenderer {
    private struct SsiCapsuleVertex {
        var position: SIMD4<Float>
        var localPos: SIMD3<Float>
        var _pad0: Float = 0.0
        var color: SIMD4<Float>
        var capsule: SIMD4<Float> // (x along seg, y perp, length, halfWidth)
    }

    private struct SsiFillVertex {
        var position: SIMD4<Float>
        var localPos: SIMD3<Float>
        var _pad0: Float = 0.0
        var color: SIMD4<Float>
    }

    private struct SsiTexVertex {
        var position: SIMD4<Float>
        var localPos: SIMD3<Float>
        var _pad0: Float = 0.0
        var uv: SIMD2<Float>
    }

    private struct ClipUniforms {
        var mode: UInt32          // 0 = unbounded, 1 = spherical, 2 = cylindrical
        var radius: Float
        var halfHeight: Float
        var edgeFade: Float = 0.0 // 1.0 = smooth radial edge fade (local/regional slice), 0.0 = crisp limb (whole-Earth)
    }

    private struct GlobeClipVertex {
        var position: SIMD4<Float>
        var uv: SIMD2<Float>
    }

    private struct GlobeClipUniforms {
        var ssiFromSubClip: simd_float4x4
        var mainVpFromSsi: simd_float4x4
        var clip: ClipUniforms
    }

    private static let shaderSource = """
    #include <metal_stdlib>
    using namespace metal;

    struct ClipUniforms {
        uint mode;
        float radius;
        float halfHeight;
        float edgeFade;
    };

    struct GlobeClipUniforms {
        float4x4 ssiFromSubClip;
        float4x4 mainVpFromSsi;
        ClipUniforms clip;
    };

    inline bool isClipped(float3 localPos, ClipUniforms clip) {
        if (clip.mode == 1u) {
            return length(localPos) > clip.radius;
        }
        if (clip.mode == 2u) {
            return length(localPos.xz) > clip.radius || abs(localPos.y) > clip.halfHeight;
        }
        return false;
    }

    inline float radialEdgeFade(float3 localPos, ClipUniforms clip) {
        if (clip.mode == 0u || clip.edgeFade < 0.5f) {
            return 1.0f;
        }
        const float dist = (clip.mode == 2u) ? length(localPos.xz) : length(localPos);
        const float t = clamp(dist / max(clip.radius, 0.05f), 0.0f, 1.0f);
        return 1.0f - smoothstep(0.76f, 1.0f, t);
    }

    struct GlobeClipVertexIn {
        float4 position;
        float2 uv;
    };

    struct GlobeClipFragIn {
        float4 position [[position]];
        float2 uv;
    };

    struct GlobeClipOut {
        float4 color [[color(0)]];
        float depth [[depth(any)]];
    };

    vertex GlobeClipFragIn ssiGlobeClipVertex(
        uint id [[vertex_id]],
        constant GlobeClipVertexIn *verts [[buffer(0)]]
    ) {
        GlobeClipVertexIn v = verts[id];
        return { v.position, v.uv };
    }

    fragment GlobeClipOut ssiGlobeClipFragment(
        GlobeClipFragIn in [[stage_in]],
        texture2d<float> colorTex [[texture(0)]],
        depth2d<float> depthTex [[texture(1)]],
        constant GlobeClipUniforms &u [[buffer(0)]]
    ) {
        constexpr sampler linearSampler(filter::linear, address::clamp_to_edge);
        constexpr sampler depthSampler(filter::nearest, address::clamp_to_edge);
        const float d = depthTex.sample(depthSampler, in.uv);
        if (d <= 0.0f) {
            discard_fragment();
        }
        const float2 ndc = float2(in.uv.x * 2.0f - 1.0f, 1.0f - in.uv.y * 2.0f);
        const float4 localH = u.ssiFromSubClip * float4(ndc, d, 1.0f);
        if (abs(localH.w) < 1e-6f) {
            discard_fragment();
        }
        const float3 localPos = localH.xyz / localH.w;
        if (isClipped(localPos, u.clip)) {
            discard_fragment();
        }
        const float fade = radialEdgeFade(localPos, u.clip);
        if (fade < 0.004f) {
            discard_fragment();
        }
        const float4 c = colorTex.sample(linearSampler, in.uv);
        const float alpha = c.a * fade;
        if (alpha < 0.002f) {
            discard_fragment();
        }
        const float4 mainClip = u.mainVpFromSsi * float4(localPos, 1.0f);
        const float outDepth = (mainClip.w > 1e-6f) ? clamp(max(mainClip.z / mainClip.w, 0.0005f), 0.0005f, 1.0f) : 0.0005f;
        return { float4(c.rgb * alpha, alpha), outDepth };
    }

    struct CapsuleVertexIn {
        float4 position;
        float3 localPos;
        float _pad0;
        float4 color;
        float4 capsule;
    };

    struct CapsuleFragIn {
        float4 position [[position]];
        float3 localPos;
        float4 color;
        float4 capsule [[center_no_perspective]];
    };

    vertex CapsuleFragIn ssiCapsuleVertex(
        uint id [[vertex_id]],
        constant CapsuleVertexIn *verts [[buffer(0)]]
    ) {
        CapsuleVertexIn v = verts[id];
        return { v.position, v.localPos, v.color, v.capsule };
    }

    fragment float4 ssiCapsuleFragment(
        CapsuleFragIn in [[stage_in]],
        constant ClipUniforms &clip [[buffer(0)]]
    ) {
        if (isClipped(in.localPos, clip)) {
            discard_fragment();
        }
        const float fade = radialEdgeFade(in.localPos, clip);
        if (fade < 0.004f) {
            discard_fragment();
        }
        const float2 delta = float2(
            in.capsule.x - clamp(in.capsule.x, 0.0f, in.capsule.z),
            in.capsule.y
        );
        const float dist = length(delta) - in.capsule.w;
        const float coverage = 1.0f - smoothstep(-0.75f, 0.75f, dist);
        const float alpha = in.color.a * coverage * fade;
        if (alpha < 0.002f) {
            discard_fragment();
        }
        return float4(in.color.rgb * alpha, alpha);
    }

    struct FillVertexIn {
        float4 position;
        float3 localPos;
        float _pad0;
        float4 color;
    };

    struct FillFragIn {
        float4 position [[position]];
        float3 localPos;
        float4 color;
    };

    vertex FillFragIn ssiFillVertex(
        uint id [[vertex_id]],
        constant FillVertexIn *verts [[buffer(0)]]
    ) {
        FillVertexIn v = verts[id];
        return { v.position, v.localPos, v.color };
    }

    fragment float4 ssiFillFragment(
        FillFragIn in [[stage_in]],
        constant ClipUniforms &clip [[buffer(0)]]
    ) {
        if (isClipped(in.localPos, clip)) {
            discard_fragment();
        }
        const float fade = radialEdgeFade(in.localPos, clip);
        if (fade < 0.004f) {
            discard_fragment();
        }
        const float alpha = in.color.a * fade;
        return float4(in.color.rgb * alpha, alpha);
    }

    struct TexVertexIn {
        float4 position;
        float3 localPos;
        float _pad0;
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
        const float fade = radialEdgeFade(in.localPos, clip);
        if (fade < 0.004f) {
            discard_fragment();
        }
        constexpr sampler linearSampler(filter::linear, address::clamp_to_edge);
        const float4 c = plateTex.sample(linearSampler, in.uv);
        const float alpha = c.a * 0.92f * fade;
        if (alpha < 0.01f) {
            discard_fragment();
        }
        return float4(c.rgb * alpha, alpha);
    }

    fragment float4 ssiPillFragment(
        TexFragIn in [[stage_in]],
        texture2d<float> pillTex [[texture(0)]],
        constant float &alphaMul [[buffer(0)]]
    ) {
        constexpr sampler linearSampler(filter::linear, address::clamp_to_edge);
        const float4 c = pillTex.sample(linearSampler, in.uv);
        const float alpha = c.a * alphaMul;
        if (alpha < 0.01f) {
            discard_fragment();
        }
        return float4(c.rgb * alphaMul, alpha);
    }
    """

    private let device: MTLDevice
    private let depthFormat: MTLPixelFormat
    private let globeClipPipeline: MTLRenderPipelineState
    private let capsulePipeline: MTLRenderPipelineState
    private let fillPipeline: MTLRenderPipelineState
    private let texPipeline: MTLRenderPipelineState
    private let pillPipeline: MTLRenderPipelineState
    private let depthWriteEnabledState: MTLDepthStencilState
    private let depthWriteDisabledState: MTLDepthStencilState

    private var capsuleBuffers: [[MTLBuffer]] = []
    private var fillBuffers: [[MTLBuffer]] = []
    private var symbolFillBuffers: [[MTLBuffer]] = []
    private var texBuffers: [[MTLBuffer]] = []
    private var pillBuffers: [[MTLBuffer]] = []
    private var subQuadBuffers: [[MTLBuffer]] = []
    private var slotIndex: Int = 0

    private var depthTextures: [MTLTexture] = []
    private var capsuleVerts: [SsiCapsuleVertex] = []
    private var fillVerts: [SsiFillVertex] = []
    private var symbolFillVerts: [SsiFillVertex] = []
    private var texVerts: [SsiTexVertex] = []
    private var plateTexture: MTLTexture?
    private var plateImageObjectId: ObjectIdentifier?
    private var pillTextures: [String: MTLTexture] = [:]

    init(
        device: MTLDevice,
        colorFormat: MTLPixelFormat = .bgra8Unorm_srgb,
        depthFormat: MTLPixelFormat = .depth32Float
    ) throws {
        enum SetupError: Error { case depthState, bufferAllocation }
        let library = try device.makeLibrary(source: Self.shaderSource, options: nil)
        self.device = device
        self.depthFormat = depthFormat

        func makePipeline(vertex: String, fragment: String) throws -> MTLRenderPipelineState {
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

        self.globeClipPipeline = try makePipeline(vertex: "ssiGlobeClipVertex", fragment: "ssiGlobeClipFragment")
        self.capsulePipeline = try makePipeline(vertex: "ssiCapsuleVertex", fragment: "ssiCapsuleFragment")
        self.fillPipeline = try makePipeline(vertex: "ssiFillVertex", fragment: "ssiFillFragment")
        self.texPipeline = try makePipeline(vertex: "ssiTexVertex", fragment: "ssiTexFragment")
        self.pillPipeline = try makePipeline(vertex: "ssiTexVertex", fragment: "ssiPillFragment")

        let writeOn = MTLDepthStencilDescriptor()
        writeOn.depthCompareFunction = .greaterEqual // Reversed-Z
        writeOn.isDepthWriteEnabled = true
        guard let dsOn = device.makeDepthStencilState(descriptor: writeOn) else {
            throw SetupError.depthState
        }
        self.depthWriteEnabledState = dsOn

        let writeOff = MTLDepthStencilDescriptor()
        writeOff.depthCompareFunction = .greaterEqual
        writeOff.isDepthWriteEnabled = false
        guard let dsOff = device.makeDepthStencilState(descriptor: writeOff) else {
            throw SetupError.depthState
        }
        self.depthWriteDisabledState = dsOff

        func makePool(capacity: Int, stride: Int, label: String) throws -> [[MTLBuffer]] {
            let length = XrSsiBufferLayout.byteSize(vertexCount: capacity, stride: stride)
            return try (0..<XrSsiBufferLayout.slotsInFlight).map { slot in
                try (0..<XrSsiBufferLayout.maxEyes).map { eye in
                    guard let buf = device.makeBuffer(length: length, options: .storageModeShared) else {
                        throw SetupError.bufferAllocation
                    }
                    buf.label = "\(label) s\(slot) e\(eye)"
                    return buf
                }
            }
        }

        self.capsuleBuffers = try makePool(
            capacity: XrSsiBufferLayout.maxCapsuleVertices,
            stride: MemoryLayout<SsiCapsuleVertex>.stride,
            label: "SSI Capsule"
        )
        self.fillBuffers = try makePool(
            capacity: XrSsiBufferLayout.maxFillVertices,
            stride: MemoryLayout<SsiFillVertex>.stride,
            label: "SSI Fill"
        )
        self.symbolFillBuffers = try makePool(
            capacity: XrSsiBufferLayout.maxFillVertices,
            stride: MemoryLayout<SsiFillVertex>.stride,
            label: "SSI Symbol Fill"
        )
        self.texBuffers = try makePool(
            capacity: XrSsiBufferLayout.maxTexVertices,
            stride: MemoryLayout<SsiTexVertex>.stride,
            label: "SSI d-TPP"
        )
        self.pillBuffers = try makePool(
            capacity: 6,
            stride: MemoryLayout<SsiTexVertex>.stride,
            label: "SSI Mode Pill"
        )
        self.subQuadBuffers = try makePool(
            capacity: 6,
            stride: MemoryLayout<GlobeClipVertex>.stride,
            label: "SSI SubQuad"
        )

        self.capsuleVerts.reserveCapacity(2_048)
        self.fillVerts.reserveCapacity(512)
        self.symbolFillVerts.reserveCapacity(1_024)
        self.texVerts.reserveCapacity(16)
    }

    func beginFrame() {
        slotIndex = (slotIndex + 1) % XrSsiBufferLayout.slotsInFlight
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
                tex.replace(
                    region: MTLRegionMake2D(0, 0, width, height),
                    mipmapLevel: 0,
                    withBytes: base,
                    bytesPerRow: bytesPerRow
                )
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
        globeColorTexture: MTLTexture?,
        globeDepthTexture: MTLTexture?,
        globeSubfrustum: XrSsiSubfrustum?,
        globePlacement: XrSsiGlobePlacement?,
        ssiOrientation: simd_quatf,
        edgeFadeActive: Bool,
        orientationButton: XrSsiOrientationButtonGeometry? = nil,
        orientationButtonAlpha: Float = 0.0,
        orientationButtonGazed: Bool = false,
        vrWorldFromSceneEnu: simd_float4x4?,
        commandBuffer: MTLCommandBuffer
    ) {
        guard frame.mode != .hidden, index < XrSsiBufferLayout.maxEyes else { return }
        let view = drawable.views[index]
        let map = view.textureMap
        let colorTex = drawable.colorTextures[map.textureIndex]
        let vpW = map.viewport.width > 0 ? Float(map.viewport.width) : Float(colorTex.width)
        let vpH = map.viewport.height > 0 ? Float(map.viewport.height) : Float(colorTex.height)
        let viewport = SIMD2<Float>(vpW, vpH)

        // Write Pass 2 color AND finite reversed-Z depth directly to `drawable.depthTextures` so
        // Vision Pro hardware depth-tile culling retains every floating SSI pixel above the horizon.
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = colorTex
        pass.colorAttachments[0].slice = map.sliceIndex
        pass.colorAttachments[0].loadAction = .load
        pass.colorAttachments[0].storeAction = .store
        if map.textureIndex < drawable.depthTextures.count {
            pass.depthAttachment.texture = drawable.depthTextures[map.textureIndex]
            pass.depthAttachment.slice = map.sliceIndex
            pass.depthAttachment.loadAction = .load
            pass.depthAttachment.storeAction = .store
        } else {
            ensureDepthTextures(matching: drawable)
            guard index < depthTextures.count else { return }
            pass.depthAttachment.texture = depthTextures[index]
            pass.depthAttachment.loadAction = .clear
            pass.depthAttachment.storeAction = .dontCare
            pass.depthAttachment.clearDepth = 0.0
        }

        guard let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: pass) else { return }
        encoder.label = "XR Pass2 SSI Eye \(index)"
        if map.viewport.width > 0 && map.viewport.height > 0 {
            encoder.setViewport(map.viewport)
        }

        let projection = drawable.computeProjection(viewIndex: index)
        let viewFromWorld = simd_inverse(headMatrix * view.transform)
        let vpWorld = projection * viewFromWorld

        let worldFromSsi: simd_float4x4
        let scale: Float
        let surfaceOffsetM: Float
        if let vrWorldFromSceneEnu, frame.mode == .vrPlanning {
            // In VR Planning, lock Pass 2 overlays 1:1 with Pass 1's VrPlanning camera placement.
            worldFromSsi = vrWorldFromSceneEnu
            scale = 1.0
            surfaceOffsetM = 0.0
        } else {
            var m = simd_float4x4(ssiOrientation)
            m.columns.3 = SIMD4<Float>(ssiCenterWorld.x, ssiCenterWorld.y, ssiCenterWorld.z, 1.0)
            worldFromSsi = m
            scale = globePlacement?.effectiveScale ?? Float(max(frame.metersPerWorldMeter, 1e-9))
            surfaceOffsetM = globePlacement?.surfaceOffsetM ?? 0.0
        }
        let vpSsi = vpWorld * worldFromSsi

        var clip = makeClipUniforms(frame.clipVolume, edgeFadeActive: edgeFadeActive)
        let isUnbounded = (clip.mode == 0)
        let isVrPlanning = (frame.mode == .vrPlanning)

        capsuleVerts.removeAll(keepingCapacity: true)
        fillVerts.removeAll(keepingCapacity: true)
        symbolFillVerts.removeAll(keepingCapacity: true)
        texVerts.removeAll(keepingCapacity: true)

        // 1. Real 3D Clipped Globe / Terrain Slice projected via tight HD sub-frustum quad!
        let hasRealGlobe = (!isVrPlanning && globeColorTexture != nil && globeDepthTexture != nil && globeSubfrustum != nil)
        if hasRealGlobe, let gc = globeColorTexture, let gd = globeDepthTexture, let sub = globeSubfrustum {
            var globeClip = clip
            if globeClip.mode != 0 {
                globeClip.radius += 0.004
            }
            let subVpFromSsi = sub.subProjection * sub.subViewFromWorld * worldFromSsi
            let mainVpFromSubEye = vpWorld * sub.worldFromSubEye
            let t = sub.tanHalf
            let quadCorners: [(SIMD3<Float>, SIMD2<Float>)] = [
                (SIMD3<Float>(-t,  t, -1.0), SIMD2<Float>(0, 0)),
                (SIMD3<Float>(-t, -t, -1.0), SIMD2<Float>(0, 1)),
                (SIMD3<Float>( t,  t, -1.0), SIMD2<Float>(1, 0)),
                (SIMD3<Float>( t,  t, -1.0), SIMD2<Float>(1, 0)),
                (SIMD3<Float>(-t, -t, -1.0), SIMD2<Float>(0, 1)),
                (SIMD3<Float>( t, -t, -1.0), SIMD2<Float>(1, 1)),
            ]
            let quadVerts = quadCorners.map {
                GlobeClipVertex(position: mainVpFromSubEye * SIMD4<Float>($0.0, 1.0), uv: $0.1)
            }
            let quadBuf = subQuadBuffers[slotIndex][index]
            copyIntoBuffer(quadVerts, count: quadVerts.count, buffer: quadBuf)

            var u = GlobeClipUniforms(
                ssiFromSubClip: simd_inverse(subVpFromSsi),
                mainVpFromSsi: vpSsi,
                clip: globeClip
            )
            encoder.setDepthStencilState(depthWriteEnabledState)
            encoder.setRenderPipelineState(globeClipPipeline)
            encoder.setVertexBuffer(quadBuf, offset: 0, index: 0)
            encoder.setFragmentTexture(gc, index: 0)
            encoder.setFragmentTexture(gd, index: 1)
            encoder.setFragmentBytes(&u, length: MemoryLayout<GlobeClipUniforms>.size, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 6)
        } else if !isVrPlanning {
            let effectiveRadius: Float = isUnbounded ? 1.5 : clip.radius
            buildFallbackDisc(vpSsi: vpSsi, radius: effectiveRadius)
            buildFallbackRings(vpSsi: vpSsi, radius: effectiveRadius, viewport: viewport)
        }

        // 2. Pure-Rust SSI route segments, waypoints, ownship chevron, traffic, and airspace rings.
        buildOverlays(frame: frame, scale: scale, surfaceOffsetM: surfaceOffsetM, vpSsi: vpSsi, viewport: viewport, isVrPlanning: isVrPlanning)

        // Draw translucent fallback fill (depth write OFF).
        if !fillVerts.isEmpty {
            let buf = fillBuffers[slotIndex][index]
            let count = XrSsiBufferLayout.clampedVertexCount(fillVerts.count, capacity: XrSsiBufferLayout.maxFillVertices)
            copyIntoBuffer(fillVerts, count: count, buffer: buf)
            encoder.setDepthStencilState(depthWriteDisabledState)
            encoder.setRenderPipelineState(fillPipeline)
            encoder.setVertexBuffer(buf, offset: 0, index: 0)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: count)
        }

        // Draw draped geo-referenced d-TPP plate if pinned (depth write ON).
        if let plateTexture, let quad = frame.plateQuadEnuM, quad.count == 4 {
            let p = quad.map { enuToLocal($0, scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning) }
            let uvs: [SIMD2<Float>] = [
                SIMD2(0, 0), SIMD2(1, 0), SIMD2(1, 1),
                SIMD2(0, 0), SIMD2(1, 1), SIMD2(0, 1),
            ]
            for (idx, lp) in [p[0], p[1], p[2], p[0], p[2], p[3]].enumerated() {
                var pos = vpSsi * SIMD4<Float>(lp, 1.0)
                pos.z = max(pos.z, 0.0005 * max(pos.w, 0.0))
                texVerts.append(SsiTexVertex(position: pos, localPos: lp, uv: uvs[idx]))
            }
            let buf = texBuffers[slotIndex][index]
            let count = XrSsiBufferLayout.clampedVertexCount(texVerts.count, capacity: XrSsiBufferLayout.maxTexVertices)
            copyIntoBuffer(texVerts, count: count, buffer: buf)
            encoder.setDepthStencilState(depthWriteEnabledState)
            encoder.setRenderPipelineState(texPipeline)
            encoder.setVertexBuffer(buf, offset: 0, index: 0)
            encoder.setFragmentTexture(plateTexture, index: 0)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: count)
        }

        // Draw clipped solid ownship/traffic symbol fills (depth write ON).
        if !symbolFillVerts.isEmpty {
            let buf = symbolFillBuffers[slotIndex][index]
            let count = XrSsiBufferLayout.clampedVertexCount(symbolFillVerts.count, capacity: XrSsiBufferLayout.maxFillVertices)
            copyIntoBuffer(symbolFillVerts, count: count, buffer: buf)
            encoder.setDepthStencilState(depthWriteEnabledState)
            encoder.setRenderPipelineState(fillPipeline)
            encoder.setVertexBuffer(buf, offset: 0, index: 0)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: count)
        }

        // Draw clipped AA capsule overlays (depth write ON).
        if !capsuleVerts.isEmpty {
            let buf = capsuleBuffers[slotIndex][index]
            let count = XrSsiBufferLayout.clampedVertexCount(capsuleVerts.count, capacity: XrSsiBufferLayout.maxCapsuleVertices)
            copyIntoBuffer(capsuleVerts, count: count, buffer: buf)
            encoder.setDepthStencilState(depthWriteEnabledState)
            encoder.setRenderPipelineState(capsulePipeline)
            encoder.setVertexBuffer(buf, offset: 0, index: 0)
            encoder.setFragmentBytes(&clip, length: MemoryLayout<ClipUniforms>.size, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: count)
        }

        // Contextual native frosted-glass N-UP / HDG-UP pill beside SSI upper-right edge.
        if !isVrPlanning,
           orientationButtonAlpha > 0.01,
           let button = orientationButton,
           let pillTex = ensurePillTexture(label: frame.orientationMode.shortLabel, gazed: orientationButtonGazed) {
            let corners = button.cornersWorld
            if corners.count == 4 {
                let ordered: [(SIMD3<Float>, SIMD2<Float>)] = [
                    (corners[0], SIMD2(0, 0)),
                    (corners[3], SIMD2(0, 1)),
                    (corners[1], SIMD2(1, 0)),
                    (corners[1], SIMD2(1, 0)),
                    (corners[3], SIMD2(0, 1)),
                    (corners[2], SIMD2(1, 1)),
                ]
                let pillVerts = ordered.map { pt, uv -> SsiTexVertex in
                    var pos = vpWorld * SIMD4<Float>(pt, 1.0)
                    pos.z = max(pos.z, 0.0005 * max(pos.w, 0.0))
                    return SsiTexVertex(position: pos, localPos: .zero, uv: uv)
                }
                let buf = pillBuffers[slotIndex][index]
                copyIntoBuffer(pillVerts, count: pillVerts.count, buffer: buf)
                var alphaMul = min(max(orientationButtonAlpha, 0.0), 1.0)
                encoder.setDepthStencilState(depthWriteEnabledState)
                encoder.setRenderPipelineState(pillPipeline)
                encoder.setVertexBuffer(buf, offset: 0, index: 0)
                encoder.setFragmentTexture(pillTex, index: 0)
                encoder.setFragmentBytes(&alphaMul, length: MemoryLayout<Float>.size, index: 0)
                encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: pillVerts.count)
            }
        }

        encoder.endEncoding()
    }

    private func buildFallbackDisc(vpSsi: simd_float4x4, radius: Float) {
        let discColor = SIMD4<Float>(0.03, 0.08, 0.14, 0.36)
        let segs = 40
        for i in 0..<segs {
            let a0 = Float(i) / Float(segs) * 2.0 * .pi
            let a1 = Float(i + 1) / Float(segs) * 2.0 * .pi
            appendFillTri(
                .zero,
                SIMD3<Float>(cosf(a0) * radius, 0.0, sinf(a0) * radius),
                SIMD3<Float>(cosf(a1) * radius, 0.0, sinf(a1) * radius),
                vp: vpSsi,
                color: discColor
            )
        }
    }

    private func buildFallbackRings(vpSsi: simd_float4x4, radius: Float, viewport: SIMD2<Float>) {
        let ringColor = SIMD4<Float>(0.24, 0.62, 0.86, 0.42)
        for frac: Float in [0.33, 0.66, 0.98] {
            appendHorizontalCircle(radius: radius * frac, y: 0.001, segs: 36, widthPx: 2.0, vp: vpSsi, viewport: viewport, color: ringColor, into: &capsuleVerts, capacity: XrSsiBufferLayout.maxCapsuleVertices)
        }
        // Subtle latitude parallels and longitude meridians so SSI reads as a 3D globe during initial tile fetch.
        let meridianColor = SIMD4<Float>(0.32, 0.72, 0.95, 0.28)
        for deg: Float in [-45, 45] {
            let rad = deg * (.pi / 180.0)
            appendHorizontalCircle(radius: radius * cosf(rad), y: radius * sinf(rad), segs: 36, widthPx: 1.4, vp: vpSsi, viewport: viewport, color: meridianColor, into: &capsuleVerts, capacity: XrSsiBufferLayout.maxCapsuleVertices)
        }
        for k in 0..<4 {
            let yaw = Float(k) * (.pi / 4.0)
            appendVerticalRing(radius: radius, segs: 40, rotateY: yaw, widthPx: 1.3, vp: vpSsi, viewport: viewport, color: meridianColor, into: &capsuleVerts, capacity: XrSsiBufferLayout.maxCapsuleVertices)
        }
        appendCapsule(SIMD3(-radius, 0.001, 0), SIMD3(radius, 0.001, 0), widthPx: 1.8, vp: vpSsi, viewport: viewport, color: ringColor, into: &capsuleVerts, capacity: XrSsiBufferLayout.maxCapsuleVertices)
        appendCapsule(SIMD3(0, 0.001, -radius), SIMD3(0, 0.001, radius), widthPx: 1.8, vp: vpSsi, viewport: viewport, color: ringColor, into: &capsuleVerts, capacity: XrSsiBufferLayout.maxCapsuleVertices)
    }

    private func buildOverlays(
        frame: XrSsiRenderFrame,
        scale: Float,
        surfaceOffsetM: Float,
        vpSsi: simd_float4x4,
        viewport: SIMD2<Float>,
        isVrPlanning: Bool
    ) {
        let magenta = rgb(AvionicsColorSystem.plan, alpha: 0.96)
        let cyan = rgb(AvionicsColorSystem.commanded, alpha: 0.95)
        let green = rgb(AvionicsColorSystem.active, alpha: 0.98)
        let cap = XrSsiBufferLayout.maxCapsuleVertices
        let markerScale: Float = isVrPlanning ? 60.0 : 1.0

        for seg in frame.routeSegmentsEnuM where seg.count >= 2 {
            let a = enuToLocal(seg[0], scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
            let b = enuToLocal(seg[1], scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
            appendCapsule(a, b, widthPx: isVrPlanning ? 4.0 : 2.8, vp: vpSsi, viewport: viewport, color: magenta, into: &capsuleVerts, capacity: cap)
        }

        for wp in frame.waypointMarkers {
            let p = enuToLocal(wp.enuM, scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
            let base = isVrPlanning ? SIMD3(p.x, p.y, p.z) : enuToLocal([wp.enuM[0], wp.enuM[1], 0.0], scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: false)
            let col = wp.selected ? green : magenta
            let stem = 0.014 * markerScale
            let diam = (wp.selected ? 0.0085 : 0.006) * markerScale
            appendCapsule(base, p + SIMD3(0, stem, 0), widthPx: 2.2, vp: vpSsi, viewport: viewport, color: col, into: &capsuleVerts, capacity: cap)
            appendFlatDiamondSymbol(center: p + SIMD3(0, stem, 0), halfSize: diam, vp: vpSsi, color: col, isVrPlanning: isVrPlanning)
        }

        for ring in frame.airspaceRings {
            let c = ring.rgb.count >= 3
                ? SIMD4<Float>(ring.rgb[0], ring.rgb[1], ring.rgb[2], ring.ownshipInside ? 0.95 : 0.62)
                : cyan
            for seg in ring.ringSegmentsEnuM where seg.count >= 2 {
                let a = enuToLocal(seg[0], scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
                let b = enuToLocal(seg[1], scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
                appendCapsule(a, b, widthPx: ring.ownshipInside ? 2.8 : 2.0, vp: vpSsi, viewport: viewport, color: c, into: &capsuleVerts, capacity: cap)
            }
        }

        // Unified iPad / SAE ARP5289A swept airplane silhouette (filled #ECF0F3 white + cyan outline).
        if let own = frame.ownshipMarker {
            let p = enuToLocal(own.enuM, scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
            appendOwnshipSilhouette(
                center: p,
                headingDeg: own.headingTrueDeg,
                radius: 0.015 * markerScale,
                vp: vpSsi,
                viewport: viewport,
                isVrPlanning: isVrPlanning
            )
        }

        // Standard RTCA DO-317B traffic symbols (filled directional chevron, amber TA circle, red RA square, muted surface diamond).
        for t in frame.trafficMarkers {
            let p = enuToLocal(t.enuM, scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: isVrPlanning)
            let col = trafficColor(threat: t.threat, selected: t.selected, panel: t.panelSourced)
            let baseSize: Float = (t.selected ? 0.011 : 0.008) * markerScale
            let trackDeg: Float = {
                if let hdg = t.headingTrueDeg, hdg.isFinite { return hdg }
                if t.velocityEnuMps.count >= 2 && hypotf(t.velocityEnuMps[0], t.velocityEnuMps[1]) > 2.0 {
                    return atan2f(t.velocityEnuMps[0], t.velocityEnuMps[1]) * (180.0 / .pi)
                }
                return 0.0
            }()
            appendDo317bSsiTrafficSymbol(
                center: p,
                size: baseSize,
                threat: t.threat,
                onGround: t.onGround,
                headingDeg: trackDeg,
                color: col,
                vp: vpSsi,
                viewport: viewport,
                isVrPlanning: isVrPlanning
            )
            if t.velocityEnuMps.count >= 3 && !t.onGround {
                let vel = isVrPlanning
                    ? SIMD3<Float>(t.velocityEnuMps[0], t.velocityEnuMps[1], t.velocityEnuMps[2]) * 20.0
                    : SIMD3<Float>(t.velocityEnuMps[0], t.velocityEnuMps[2], -t.velocityEnuMps[1]) * (20.0 * scale)
                appendCapsule(p, p + vel, widthPx: 1.8, vp: vpSsi, viewport: viewport, color: col, into: &capsuleVerts, capacity: cap)
            }
            if !isVrPlanning && t.enuM.count >= 3 && abs(t.enuM[2] * scale) > 0.005 {
                let ground = enuToLocal([t.enuM[0], t.enuM[1], 0.0], scale: scale, surfaceOffsetM: surfaceOffsetM, isVrPlanning: false)
                appendCapsule(p, ground, widthPx: 1.4, vp: vpSsi, viewport: viewport, color: SIMD4(col.x, col.y, col.z, col.w * 0.45), into: &capsuleVerts, capacity: cap)
            }
        }
    }

    private func appendHorizontalCircle(
        radius: Float,
        y: Float,
        segs: Int,
        widthPx: Float,
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        color: SIMD4<Float>,
        into target: inout [SsiCapsuleVertex],
        capacity: Int
    ) {
        for i in 0..<segs {
            let a0 = Float(i) / Float(segs) * 2.0 * .pi
            let a1 = Float(i + 1) / Float(segs) * 2.0 * .pi
            appendCapsule(
                SIMD3(cosf(a0) * radius, y, sinf(a0) * radius),
                SIMD3(cosf(a1) * radius, y, sinf(a1) * radius),
                widthPx: widthPx,
                vp: vp,
                viewport: viewport,
                color: color,
                into: &target,
                capacity: capacity
            )
        }
    }

    private func appendVerticalRing(
        radius: Float,
        segs: Int,
        rotateY: Float,
        widthPx: Float,
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        color: SIMD4<Float>,
        into target: inout [SsiCapsuleVertex],
        capacity: Int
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
            appendCapsule(
                SIMD3(x0 * cy, y0, x0 * sy),
                SIMD3(x1 * cy, y1, x1 * sy),
                widthPx: widthPx,
                vp: vp,
                viewport: viewport,
                color: color,
                into: &target,
                capacity: capacity
            )
        }
    }

    private func mapLocalPoint(center: SIMD3<Float>, sx: Float, sy: Float, headingRad: Float, scale: Float, isVrPlanning: Bool) -> SIMD3<Float> {
        let ch = cosf(headingRad)
        let sh = sinf(headingRad)
        // Input `(sx, sy)` uses sprite coords: `+sx` right, `-sy` nose forward.
        let rx = (sx * ch + sy * sh) * scale
        let ry = (sx * sh - sy * ch) * scale
        if isVrPlanning {
            return center + SIMD3<Float>(rx, ry, 0.0)
        }
        return center + SIMD3<Float>(rx, 0.0012, -ry)
    }

    private func appendSymbolFillTri(_ a: SIMD3<Float>, _ b: SIMD3<Float>, _ c: SIMD3<Float>, vp: simd_float4x4, color: SIMD4<Float>) {
        guard symbolFillVerts.count + 3 <= XrSsiBufferLayout.maxFillVertices else { return }
        for pt in [a, b, c] {
            var pos = vp * SIMD4<Float>(pt, 1.0)
            pos.z = max(pos.z, 0.0005 * max(pos.w, 0.0))
            symbolFillVerts.append(SsiFillVertex(position: pos, localPos: pt, color: color))
        }
    }

    private func appendOwnshipSilhouette(
        center: SIMD3<Float>,
        headingDeg: Float,
        radius: Float,
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        isVrPlanning: Bool
    ) {
        let raw = CdtiSpriteProvider.ownshipSilhouetteNormalized
        guard raw.count >= 3 else { return }
        let hdgRad = headingDeg * (.pi / 180.0)
        let pts = raw.map { mapLocalPoint(center: center, sx: $0.0, sy: $0.1, headingRad: hdgRad, scale: radius, isVrPlanning: isVrPlanning) }
        let white = SIMD4<Float>(0.925, 0.941, 0.953, 1.0) // #ECF0F3
        let cyan = SIMD4<Float>(0.0, 1.0, 1.0, 0.98)       // #00FFFF
        let cap = XrSsiBufferLayout.maxCapsuleVertices
        let cRaised = isVrPlanning ? center : (center + SIMD3<Float>(0.0, 0.0012, 0.0))
        for i in 0..<pts.count {
            let a = pts[i]
            let b = pts[(i + 1) % pts.count]
            appendSymbolFillTri(cRaised, a, b, vp: vp, color: white)
            appendCapsule(a, b, widthPx: 1.8, vp: vp, viewport: viewport, color: cyan, into: &capsuleVerts, capacity: cap)
        }
    }

    private func appendFlatDiamondSymbol(center: SIMD3<Float>, halfSize: Float, vp: simd_float4x4, color: SIMD4<Float>, isVrPlanning: Bool) {
        let pts = [(0, -1), (1, 0), (0, 1), (-1, 0)].map {
            mapLocalPoint(center: center, sx: Float($0.0), sy: Float($0.1), headingRad: 0, scale: halfSize, isVrPlanning: isVrPlanning)
        }
        appendSymbolFillTri(pts[0], pts[1], pts[2], vp: vp, color: color)
        appendSymbolFillTri(pts[0], pts[2], pts[3], vp: vp, color: color)
    }

    private func appendDo317bSsiTrafficSymbol(
        center: SIMD3<Float>,
        size: Float,
        threat: UInt8,
        onGround: Bool,
        headingDeg: Float,
        color: SIMD4<Float>,
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        isVrPlanning: Bool
    ) {
        let cap = XrSsiBufferLayout.maxCapsuleVertices
        let halo = SIMD4<Float>(0.02, 0.04, 0.06, 0.72 * color.w)
        if threat >= 3 {
            // RA: filled red square + halo outline.
            let pts = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map {
                mapLocalPoint(center: center, sx: Float($0.0), sy: Float($0.1), headingRad: 0, scale: size, isVrPlanning: isVrPlanning)
            }
            appendSymbolFillTri(pts[0], pts[1], pts[2], vp: vp, color: color)
            appendSymbolFillTri(pts[0], pts[2], pts[3], vp: vp, color: color)
            for i in 0..<4 {
                appendCapsule(pts[i], pts[(i + 1) % 4], widthPx: 1.8, vp: vp, viewport: viewport, color: halo, into: &capsuleVerts, capacity: cap)
            }
        } else if threat == 2 {
            // TA: filled amber circle (14 segments).
            let segs = 14
            let cRaised = isVrPlanning ? center : (center + SIMD3<Float>(0.0, 0.0012, 0.0))
            for i in 0..<segs {
                let a0 = Float(i) / Float(segs) * 2.0 * .pi
                let a1 = Float(i + 1) / Float(segs) * 2.0 * .pi
                let p0 = mapLocalPoint(center: center, sx: cosf(a0), sy: sinf(a0), headingRad: 0, scale: size, isVrPlanning: isVrPlanning)
                let p1 = mapLocalPoint(center: center, sx: cosf(a1), sy: sinf(a1), headingRad: 0, scale: size, isVrPlanning: isVrPlanning)
                appendSymbolFillTri(cRaised, p0, p1, vp: vp, color: color)
            }
        } else if onGround {
            // Surface target: muted flat diamond.
            let muted = SIMD4<Float>(color.x * 0.8, color.y * 0.8, color.z * 0.8, min(color.w, 0.72))
            appendFlatDiamondSymbol(center: center, halfSize: size * 0.85, vp: vp, color: muted, isVrPlanning: isVrPlanning)
        } else {
            // Airborne Other / Proximate: directional filled chevron rotated by heading/track.
            let hdgRad = headingDeg * (.pi / 180.0)
            let shape: [(Float, Float)] = [(0.0, -1.05), (0.85, 0.85), (0.0, 0.35), (-0.85, 0.85)]
            let pts = shape.map { mapLocalPoint(center: center, sx: $0.0, sy: $0.1, headingRad: hdgRad, scale: size, isVrPlanning: isVrPlanning) }
            let cRaised = mapLocalPoint(center: center, sx: 0, sy: 0.05, headingRad: hdgRad, scale: size, isVrPlanning: isVrPlanning)
            for i in 0..<pts.count {
                let a = pts[i]
                let b = pts[(i + 1) % pts.count]
                appendSymbolFillTri(cRaised, a, b, vp: vp, color: color)
                appendCapsule(a, b, widthPx: 1.4, vp: vp, viewport: viewport, color: halo, into: &capsuleVerts, capacity: cap)
            }
        }
    }

    private func ensurePillTexture(label: String, gazed: Bool) -> MTLTexture? {
        let key = "\(label)|\(gazed ? "1" : "0")"
        if let cached = pillTextures[key] { return cached }
        let width = 256
        let height = 96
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
        ) else { return nil }
        ctx.clear(CGRect(x: 0, y: 0, width: width, height: height))

        let pillRect = CGRect(x: 4, y: 4, width: width - 8, height: height - 8)
        let path = CGPath(roundedRect: pillRect, cornerWidth: 44, cornerHeight: 44, transform: nil)
        ctx.addPath(path)
        ctx.setFillColor(red: gazed ? 0.14 : 0.07, green: gazed ? 0.24 : 0.11, blue: gazed ? 0.34 : 0.17, alpha: gazed ? 0.88 : 0.78)
        ctx.fillPath()
        ctx.addPath(path)
        ctx.setStrokeColor(red: gazed ? 0.35 : 0.65, green: gazed ? 0.88 : 0.82, blue: gazed ? 1.0 : 0.96, alpha: gazed ? 0.96 : 0.65)
        ctx.setLineWidth(gazed ? 5.0 : 3.0)
        ctx.strokePath()

        let font = CTFontCreateWithName("Menlo-Bold" as CFString, 38, nil)
        let attrs: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: CGColor(red: 0.94, green: 0.97, blue: 1.0, alpha: 0.98),
        ]
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: label, attributes: attrs))
        let bounds = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
        ctx.textPosition = CGPoint(
            x: (CGFloat(width) - bounds.width) * 0.5 - bounds.origin.x,
            y: (CGFloat(height) - bounds.height) * 0.5 - bounds.origin.y
        )
        CTLineDraw(line, ctx)

        let desc = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm_srgb,
            width: width,
            height: height,
            mipmapped: false
        )
        desc.storageMode = .shared
        desc.usage = .shaderRead
        guard let tex = device.makeTexture(descriptor: desc) else { return nil }
        tex.label = "XR SSI Mode Pill \(key)"
        rgba.withUnsafeBytes { raw in
            if let base = raw.baseAddress {
                tex.replace(region: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0, withBytes: base, bytesPerRow: bytesPerRow)
            }
        }
        pillTextures[key] = tex
        return tex
    }

    private func appendCapsule(
        _ aLocal: SIMD3<Float>,
        _ bLocal: SIMD3<Float>,
        widthPx: Float,
        vp: simd_float4x4,
        viewport: SIMD2<Float>,
        color: SIMD4<Float>,
        into target: inout [SsiCapsuleVertex],
        capacity: Int
    ) {
        guard target.count + 6 <= capacity,
              widthPx > 0, viewport.x > 0, viewport.y > 0
        else { return }
        var aClip = vp * SIMD4<Float>(aLocal, 1.0)
        var bClip = vp * SIMD4<Float>(bLocal, 1.0)
        var la = aLocal
        var lb = bLocal

        // Reversed-Z Metal depth clipping (0 <= z <= w, w >= 0.001).
        let planes = [SIMD4<Float>(0, 0, 1, 0), SIMD4<Float>(0, 0, -1, 1), SIMD4<Float>(0, 0, 0, 1)]
        for plane in planes {
            let eps: Float = (plane.w == 1 && plane.z == 0) ? 0.001 : 0
            let da = simd_dot(aClip, plane) - eps
            let db = simd_dot(bClip, plane) - eps
            if da < 0 && db < 0 { return }
            if da < 0 {
                let t = da / (da - db)
                aClip = simd_mix(aClip, bClip, SIMD4(repeating: t))
                la = simd_mix(la, lb, SIMD3(repeating: t))
            } else if db < 0 {
                let t = da / (da - db)
                bClip = simd_mix(aClip, bClip, SIMD4(repeating: t))
                lb = simd_mix(la, lb, SIMD3(repeating: t))
            }
        }

        let delta = (SIMD2(bClip.x, bClip.y) / bClip.w - SIMD2(aClip.x, aClip.y) / aClip.w) * viewport * 0.5
        let length = simd_length(delta)
        guard length > 0.001, length.isFinite else { return }
        let tangent = delta / length
        let normal = SIMD2(-tangent.y, tangent.x)
        let radius = widthPx * 0.5
        let extent = radius + 1.0
        for index in 0..<6 {
            let isEnd = index == 1 || index == 4 || index == 5
            let isAbove = index == 2 || index == 3 || index == 5
            let p = SIMD2(isEnd ? length + extent : -extent, isAbove ? extent : -extent)
            var baseClip = p.x < 0 ? aClip : bClip
            baseClip.z = max(baseClip.z, 0.0005 * max(baseClip.w, 0.0))
            let baseLocal = p.x < 0 ? la : lb
            let offset = (tangent * (p.x < 0 ? p.x : p.x - length) + normal * p.y) * 2.0 / viewport
            target.append(
                SsiCapsuleVertex(
                    position: baseClip + SIMD4(offset.x * baseClip.w, offset.y * baseClip.w, 0, 0),
                    localPos: baseLocal,
                    color: color,
                    capsule: SIMD4(p.x, p.y, length, radius)
                )
            )
        }
    }

    private func appendFillTri(
        _ a: SIMD3<Float>,
        _ b: SIMD3<Float>,
        _ c: SIMD3<Float>,
        vp: simd_float4x4,
        color: SIMD4<Float>
    ) {
        guard fillVerts.count + 3 <= XrSsiBufferLayout.maxFillVertices else { return }
        for pt in [a, b, c] {
            var pos = vp * SIMD4<Float>(pt, 1.0)
            pos.z = max(pos.z, 0.0005 * max(pos.w, 0.0))
            fillVerts.append(SsiFillVertex(position: pos, localPos: pt, color: color))
        }
    }

    private func copyIntoBuffer<T>(_ array: [T], count: Int, buffer: MTLBuffer) {
        guard count > 0 else { return }
        let bytes = XrSsiBufferLayout.byteSize(vertexCount: count, stride: MemoryLayout<T>.stride)
        guard bytes > 0 && bytes <= buffer.length else { return }
        array.withUnsafeBytes { raw in
            if let base = raw.baseAddress {
                buffer.contents().copyMemory(from: base, byteCount: bytes)
            }
        }
    }

    private func makeClipUniforms(_ volume: XrSsiClipVolume, edgeFadeActive: Bool) -> ClipUniforms {
        let fade: Float = edgeFadeActive ? 1.0 : 0.0
        switch volume {
        case .unbounded:
            return ClipUniforms(mode: 0, radius: 1_000.0, halfHeight: 1_000.0, edgeFade: 0.0)
        case let .spherical(radiusM):
            return ClipUniforms(mode: 1, radius: max(radiusM, 0.05), halfHeight: max(radiusM, 0.05), edgeFade: fade)
        case let .cylindrical(radiusM, halfHeightM):
            return ClipUniforms(mode: 2, radius: max(radiusM, 0.05), halfHeight: max(halfHeightM, 0.03), edgeFade: fade)
        }
    }

    private func enuToLocal(_ enu: [Float], scale: Float, surfaceOffsetM: Float, isVrPlanning: Bool) -> SIMD3<Float> {
        guard enu.count >= 3 else { return .zero }
        if isVrPlanning {
            // In VR Planning, `vrWorldFromSceneEnu` already includes `sceneFromEnuMatrix`.
            return SIMD3<Float>(enu[0], enu[1], enu[2])
        }
        // Project ENU tangent offset onto the exact Earth sphere matching `vertical-perspective`
        // and shift by `surfaceOffsetM` so overlays and d-TPP plates stay glued to terrain at all zooms.
        let e = enu[0]
        let n = enu[1]
        let u = enu[2]
        let rEarth = XrSsiSubfrustumBuilder.earthRadiusMeters
        let horizDist = hypotf(e, n)
        let theta = horizDist / rEarth
        let pScaled: SIMD3<Float>
        if theta > 1e-4 && horizDist > 1e-4 {
            let radial = rEarth + u
            let scaleH = (radial * sinf(theta)) / horizDist
            pScaled = SIMD3<Float>(e * scaleH, radial * cosf(theta) - rEarth, -n * scaleH) * scale
        } else {
            pScaled = SIMD3<Float>(e, u, -n) * scale
        }
        return SIMD3<Float>(0.0, surfaceOffsetM, 0.0) + pScaled
    }

    private func ensureDepthTextures(matching drawable: LayerRenderer.Drawable) {
        let sizes = drawable.views.map { view -> (width: Int, height: Int) in
            let ref = drawable.colorTextures[view.textureMap.textureIndex]
            let vp = view.textureMap.viewport
            let w = vp.width > 0 ? Int(vp.width) : ref.width
            let h = vp.height > 0 ? Int(vp.height) : ref.height
            return (max(w, 1), max(h, 1))
        }
        if depthTextures.count == sizes.count,
           zip(depthTextures, sizes).allSatisfy({ $0.width == $1.width && $0.height == $1.height }) {
            return
        }
        depthTextures = sizes.map { size in
            let desc = MTLTextureDescriptor.texture2DDescriptor(
                pixelFormat: depthFormat,
                width: size.width,
                height: size.height,
                mipmapped: false
            )
            desc.storageMode = .private
            desc.usage = [.renderTarget]
            let tex = device.makeTexture(descriptor: desc)
            tex?.label = "XR Pass2 SSI Depth"
            return tex
        }.compactMap { $0 }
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
