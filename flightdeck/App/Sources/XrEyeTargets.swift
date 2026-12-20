import CompositorServices
import Metal
import os
import simd

/// Double-buffered private stereo color & depth targets for Pass 1 (`maplibre_visionos_render_frame`),
/// composited into the drawable with a full-screen premultiplied-alpha Metal quad so `safeVirtualOpacity`
/// (`<= 0.85` in XR, `1.0` in opaque `VrPlanning`) is enforced cleanly on the GPU.
final class XrEyeTargets {
    private static let logger = Logger(subsystem: "systems.sokoly.efb", category: "XrEyeTargets")
    private static let compositeShaderSource = """
    #include <metal_stdlib>
    using namespace metal;

    struct CompositeOut {
        float4 position [[position]];
        float2 uv;
    };

    vertex CompositeOut xrPass1CompositeVertex(uint id [[vertex_id]]) {
        const float2 positions[3] = {
            float2(-1.0f, -1.0f),
            float2( 3.0f, -1.0f),
            float2(-1.0f,  3.0f),
        };
        const float2 uvs[3] = {
            float2(0.0f, 1.0f),
            float2(2.0f, 1.0f),
            float2(0.0f, -1.0f),
        };
        return { float4(positions[id], 0.0f, 1.0f), uvs[id] };
    }

    struct CompositeFragOut {
        float4 color [[color(0)]];
        float depth [[depth(any)]];
    };

    fragment CompositeFragOut xrPass1CompositeFragment(
        CompositeOut in [[stage_in]],
        texture2d<float> srcColor [[texture(0)]],
        depth2d<float> srcDepth [[texture(1)]],
        constant float &opacity [[buffer(0)]]
    ) {
        constexpr sampler linearSampler(filter::linear, address::clamp_to_edge);
        constexpr sampler depthSampler(filter::nearest, address::clamp_to_edge);
        const float4 c = srcColor.sample(linearSampler, in.uv);
        const float outA = clamp(c.a * opacity, 0.0f, 1.0f);
        if (outA < 0.001f) {
            discard_fragment();
        }
        // Write finite non-zero reversed-Z depth (~200 m minimum) for ALL visible pixels including
        // above-horizon translucent airspace so Vision Pro hardware depth-tile culling never drops them.
        const float d = srcDepth.sample(depthSampler, in.uv);
        const float outDepth = clamp(max(d, 0.0005f), 0.0005f, 1.0f);
        // Premultiplied alpha output matching `.bgra8Unorm_srgb` compositor blending.
        return { float4(c.rgb * opacity, outA), outDepth };
    }
    """

    private var drawingColors: [MTLTexture] = []
    private var drawingDepths: [MTLTexture] = []
    private var presentedColors: [MTLTexture] = []
    private var presentedDepths: [MTLTexture] = []
    private var compositePipeline: MTLRenderPipelineState?
    private var compositeDepthState: MTLDepthStencilState?
    private var pipelineDevice: MTLDevice?
    private var pipelineColorFormat: MTLPixelFormat?
    private var pipelineDepthFormat: MTLPixelFormat?

    var hasPresentedFrame: Bool { !presentedColors.isEmpty }

    func publishedColorTexture(index: Int) -> MTLTexture? {
        guard index >= 0 && index < presentedColors.count else { return nil }
        return presentedColors[index]
    }

    func publishedDepthTexture(index: Int) -> MTLTexture? {
        guard index >= 0 && index < presentedDepths.count else { return nil }
        return presentedDepths[index]
    }

    func invalidatePresented() {
        presentedColors = []
        presentedDepths = []
    }

    func colors(
        for drawable: LayerRenderer.Drawable,
        device: MTLDevice,
        fixedSize: (width: Int, height: Int)? = nil
    ) -> [MTLTexture]? {
        let sizes = drawable.views.map { view -> (width: Int, height: Int) in
            if let fixedSize {
                return (max(fixedSize.width, 1), max(fixedSize.height, 1))
            }
            let tex = drawable.colorTextures[view.textureMap.textureIndex]
            let vp = view.textureMap.viewport
            let w = vp.width > 0 ? Int(vp.width) : tex.width
            let h = vp.height > 0 ? Int(vp.height) : tex.height
            return (max(w, 1), max(h, 1))
        }
        if !presentedColors.isEmpty, !matches(presentedColors, sizes) {
            presentedColors = []
            presentedDepths = []
        }
        if !matches(drawingColors, sizes) {
            guard let colors = allocate(sizes, format: .bgra8Unorm, device: device),
                  let depths = allocate(sizes, format: .depth32Float, device: device)
            else {
                return nil
            }
            drawingColors = colors
            drawingDepths = depths
        }
        return drawingColors
    }

    func depths() -> [MTLTexture?] {
        drawingDepths.map { $0 }
    }

    func publish() {
        swap(&drawingColors, &presentedColors)
        swap(&drawingDepths, &presentedDepths)
    }

    /// Composites Pass 1 stereo textures into `drawable` applying `safeVirtualOpacity` via a
    /// full-screen Metal quad pass that also writes finite non-zero reversed-Z depth (`>= 0.0005`)
    /// directly into `drawable.depthTextures` so Vision Pro hardware depth-tile culling never drops
    /// above-horizon translucent airspace.
    func copy(
        to drawable: LayerRenderer.Drawable,
        commandBuffer: MTLCommandBuffer,
        device: MTLDevice,
        colorFormat: MTLPixelFormat,
        depthFormat: MTLPixelFormat,
        safeVirtualOpacity: Float,
        opaqueClear: Bool = false
    ) {
        ensureCompositePipeline(device: device, colorFormat: colorFormat, depthFormat: depthFormat)
        guard presentedColors.count == drawable.views.count,
              presentedDepths.count == drawable.views.count,
              let pipeline = compositePipeline,
              let depthState = compositeDepthState
        else {
            clear(drawable, commandBuffer: commandBuffer, opaque: opaqueClear)
            return
        }

        // Deduplicate `.clear` per `(textureIndex, sliceIndex)` so `.shared` side-by-side layouts
        // clear the shared texture only on eye 0 and preserve eye 0 when rendering eye 1.
        var clearedTargets = Set<Int>()
        var opacity = min(max(safeVirtualOpacity, 0.0), 1.0)
        for (index, view) in drawable.views.enumerated() {
            let map = view.textureMap
            let key = map.textureIndex * 1024 + map.sliceIndex
            let shouldClear = clearedTargets.insert(key).inserted
            let pass = MTLRenderPassDescriptor()
            pass.colorAttachments[0].texture = drawable.colorTextures[map.textureIndex]
            pass.colorAttachments[0].slice = map.sliceIndex
            pass.colorAttachments[0].loadAction = shouldClear ? .clear : .load
            pass.colorAttachments[0].storeAction = .store
            pass.colorAttachments[0].clearColor = opaqueClear
                ? MTLClearColor(red: 0.02, green: 0.03, blue: 0.05, alpha: 1.0)
                : MTLClearColor(red: 0.0, green: 0.0, blue: 0.0, alpha: 0.0)
            if map.textureIndex < drawable.depthTextures.count {
                pass.depthAttachment.texture = drawable.depthTextures[map.textureIndex]
                pass.depthAttachment.slice = map.sliceIndex
                pass.depthAttachment.loadAction = shouldClear ? .clear : .load
                pass.depthAttachment.storeAction = .store
                pass.depthAttachment.clearDepth = opaqueClear ? 1e-8 : 0.0
            }
            guard let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: pass) else { continue }
            encoder.label = "XR Pass1 composite eye \(index)"
            if map.viewport.width > 0 && map.viewport.height > 0 {
                encoder.setViewport(map.viewport)
            }
            if opacity > 0.001 {
                encoder.setDepthStencilState(depthState)
                encoder.setRenderPipelineState(pipeline)
                encoder.setFragmentTexture(presentedColors[index], index: 0)
                encoder.setFragmentTexture(presentedDepths[index], index: 1)
                encoder.setFragmentBytes(&opacity, length: MemoryLayout<Float>.size, index: 0)
                encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            }
            encoder.endEncoding()
        }
    }

    func clearTransparent(_ drawable: LayerRenderer.Drawable, commandBuffer: MTLCommandBuffer) {
        clear(drawable, commandBuffer: commandBuffer, opaque: false)
    }

    func clear(_ drawable: LayerRenderer.Drawable, commandBuffer: MTLCommandBuffer, opaque: Bool) {
        var clearedTargets = Set<Int>()
        for view in drawable.views {
            let map = view.textureMap
            let key = map.textureIndex * 1024 + map.sliceIndex
            guard clearedTargets.insert(key).inserted else { continue }
            let pass = MTLRenderPassDescriptor()
            pass.colorAttachments[0].texture = drawable.colorTextures[map.textureIndex]
            pass.colorAttachments[0].slice = map.sliceIndex
            pass.colorAttachments[0].loadAction = .clear
            pass.colorAttachments[0].storeAction = .store
            pass.colorAttachments[0].clearColor = opaque
                ? MTLClearColor(red: 0.02, green: 0.03, blue: 0.05, alpha: 1.0)
                : MTLClearColor(red: 0.0, green: 0.0, blue: 0.0, alpha: 0.0)
            if map.textureIndex < drawable.depthTextures.count {
                pass.depthAttachment.texture = drawable.depthTextures[map.textureIndex]
                pass.depthAttachment.slice = map.sliceIndex
                pass.depthAttachment.loadAction = .clear
                pass.depthAttachment.storeAction = .store
                pass.depthAttachment.clearDepth = opaque ? 1e-8 : 0.0
            }
            commandBuffer.makeRenderCommandEncoder(descriptor: pass)?.endEncoding()
        }
    }

    private func ensureCompositePipeline(
        device: MTLDevice,
        colorFormat: MTLPixelFormat,
        depthFormat: MTLPixelFormat
    ) {
        if compositePipeline != nil && compositeDepthState != nil
            && pipelineDevice === device
            && pipelineColorFormat == colorFormat
            && pipelineDepthFormat == depthFormat {
            return
        }
        let library: MTLLibrary
        do {
            library = try device.makeLibrary(source: Self.compositeShaderSource, options: nil)
        } catch {
            Self.logger.error("Failed to compile XR Pass1 composite shader library: \(error.localizedDescription)")
            return
        }
        let desc = MTLRenderPipelineDescriptor()
        desc.vertexFunction = library.makeFunction(name: "xrPass1CompositeVertex")
        desc.fragmentFunction = library.makeFunction(name: "xrPass1CompositeFragment")
        desc.depthAttachmentPixelFormat = depthFormat
        let color = desc.colorAttachments[0]
        color?.pixelFormat = colorFormat
        color?.isBlendingEnabled = true
        color?.sourceRGBBlendFactor = .one
        color?.destinationRGBBlendFactor = .oneMinusSourceAlpha
        color?.sourceAlphaBlendFactor = .one
        color?.destinationAlphaBlendFactor = .oneMinusSourceAlpha

        let depthDesc = MTLDepthStencilDescriptor()
        depthDesc.depthCompareFunction = .always
        depthDesc.isDepthWriteEnabled = true

        do {
            let state = try device.makeRenderPipelineState(descriptor: desc)
            guard let depthState = device.makeDepthStencilState(descriptor: depthDesc) else {
                Self.logger.error("Failed to create XR Pass1 composite depth stencil state")
                return
            }
            compositePipeline = state
            compositeDepthState = depthState
            pipelineDevice = device
            pipelineColorFormat = colorFormat
            pipelineDepthFormat = depthFormat
        } catch {
            Self.logger.error("Failed to create XR Pass1 composite pipeline state: \(error.localizedDescription)")
        }
    }

    private func matches(_ textures: [MTLTexture], _ sizes: [(width: Int, height: Int)]) -> Bool {
        textures.count == sizes.count && zip(textures, sizes).allSatisfy {
            $0.width == $1.width && $0.height == $1.height
        }
    }

    private func allocate(_ sizes: [(width: Int, height: Int)], format: MTLPixelFormat, device: MTLDevice) -> [MTLTexture]? {
        var textures: [MTLTexture] = []
        textures.reserveCapacity(sizes.count)
        for (i, size) in sizes.enumerated() {
            let descriptor = MTLTextureDescriptor.texture2DDescriptor(
                pixelFormat: format,
                width: size.width,
                height: size.height,
                mipmapped: false
            )
            descriptor.storageMode = .private
            descriptor.usage = (format == .depth32Float)
                ? [.renderTarget, .shaderRead]
                : [.renderTarget, .shaderRead, .pixelFormatView]
            guard let texture = device.makeTexture(descriptor: descriptor) else { return nil }
            texture.label = "XR Pass1 Eye \(i) \(format == .depth32Float ? "Depth" : "Color")"
            textures.append(texture)
        }
        return textures
    }

    private func copyTexture(
        _ source: MTLTexture,
        to destination: MTLTexture,
        slice: Int,
        origin: MTLOrigin,
        blit: MTLBlitCommandEncoder
    ) {
        let clampedW = min(source.width, max(destination.width - origin.x, 0))
        let clampedH = min(source.height, max(destination.height - origin.y, 0))
        guard clampedW > 0, clampedH > 0 else { return }
        blit.copy(
            from: source,
            sourceSlice: 0,
            sourceLevel: 0,
            sourceOrigin: MTLOrigin(x: 0, y: 0, z: 0),
            sourceSize: MTLSize(width: clampedW, height: clampedH, depth: 1),
            to: destination,
            destinationSlice: slice,
            destinationLevel: 0,
            destinationOrigin: origin
        )
    }
}
