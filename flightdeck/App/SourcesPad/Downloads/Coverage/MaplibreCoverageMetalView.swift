import FlightDeckKit
import Metal
import MetalKit
import QuartzCore
import SwiftUI
import UIKit

/// Metal view of the coverage map.
struct MaplibreCoverageMetalView: UIViewRepresentable {
    let items: [PadCoverageItem]
    @Binding var selectedIds: Set<String>
    @Binding var camera: OrbitCameraState

    func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    func makeUIView(context: Context) -> PadMapHostView {
        let hostView = PadMapHostView(
            frame: .zero,
            overscanBucketPt: 128.0,
            expandToScreenOnDrag: false,
            settleDelaySeconds: 0.50
        )
        hostView.backgroundColor = .padCoverageGround
        let view = hostView.metalView
        view.colorPixelFormat = .bgra8Unorm
        view.framebufferOnly = false
        view.autoResizeDrawable = false
        view.contentMode = .center
        view.preferredFramesPerSecond = 60
        view.isPaused = false
        view.enableSetNeedsDisplay = false
        view.isOpaque = true
        view.clearColor = .padCoverageGround
        if let metalLayer = view.layer as? CAMetalLayer {
            metalLayer.contentsGravity = .center
            metalLayer.presentsWithTransaction = true
        }
        let coordinator = context.coordinator
        coordinator.hostView = hostView
        coordinator.metalView = view
        hostView.onCanvasResize = { [weak coordinator] host, mtkView, isSettleOrInitial in
            coordinator?.handleCanvasResize(in: host, metalView: mtkView, isSettleOrInitial: isSettleOrInitial)
        }
        coordinator.attach(to: view)
        return hostView
    }

    func updateUIView(_ uiView: PadMapHostView, context: Context) {
        context.coordinator.parent = self
        context.coordinator.hostView = uiView
        context.coordinator.metalView = uiView.metalView
        context.coordinator.syncHostState()
    }

    static func dismantleUIView(_ uiView: PadMapHostView, coordinator: Coordinator) {
        uiView.cancelPendingSettle()
        uiView.onCanvasResize = nil
        uiView.onVisibleBoundsChange = nil
        uiView.metalView.delegate = nil
        uiView.metalView.isPaused = true
        coordinator.destroyMap()
    }
}
