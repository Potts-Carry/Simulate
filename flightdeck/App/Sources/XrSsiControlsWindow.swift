import FlightDeckKit
import SwiftUI

/// Native visionOS floating glass utility bar for the 3D SSI (`N-UP / HDG-UP`, one-handed zoom,
/// recenter, and mode switching), replacing the custom Metal-drawn pill with genuine system
/// eye-gaze hover glow, spatial sound, and pinch feedback.
struct XrSsiControlsWindow: View {
    @Bindable var controller: FlightDeckController
    @Bindable var compositorBridge: XrCompositorBridge

    private var isNorthUp: Bool {
        compositorBridge.ssiOrientationMode == .northUp
    }

    var body: some View {
        HStack(spacing: 8) {
            Button {
                _ = controller.applySsiIntent(.toggleOrientationMode)
                compositorBridge.ssiOrientationMode = isNorthUp ? .headingUp : .northUp
            } label: {
                Label(compositorBridge.ssiOrientationMode.shortLabel, systemImage: isNorthUp ? "location.north.line.fill" : "safari")
                    .font(.caption.monospaced().bold())
                    .lineLimit(1)
            }
            .buttonStyle(.borderedProminent)
            .tint(xrSwiftColor(isNorthUp ? AvionicsColorSystem.active : AvionicsColorSystem.commanded))
            .help("Toggle North-Up / Heading-Up")

            Divider().frame(height: 18)

            Button {
                _ = controller.applySsiIntent(.pinchZoom(factor: 0.72))
            } label: {
                Image(systemName: "minus.magnifyingglass")
                    .font(.caption.bold())
            }
            .buttonStyle(.bordered)
            .accessibilityLabel("Zoom Out SSI")

            Button {
                _ = controller.applySsiIntent(.pinchZoom(factor: 1.38))
            } label: {
                Image(systemName: "plus.magnifyingglass")
                    .font(.caption.bold())
            }
            .buttonStyle(.bordered)
            .accessibilityLabel("Zoom In SSI")

            Button {
                _ = controller.applySsiIntent(.recenterOwnship)
            } label: {
                Image(systemName: "scope")
                    .font(.caption.bold())
            }
            .buttonStyle(.bordered)
            .accessibilityLabel("Recenter SSI on Ownship")

            Divider().frame(height: 18)

            Button {
                let nextShape: XrSsiClipShape = .sphere
                _ = controller.applySsiIntent(.setClipShape(nextShape))
                _ = controller.applySsiIntent(.setMode(.floatingGlobe))
            } label: {
                Image(systemName: "globe.americas.fill")
                    .font(.caption.bold())
            }
            .buttonStyle(.bordered)
            .accessibilityLabel("Globe Mode")

            Button {
                _ = controller.applySsiIntent(.setClipShape(.cylinder))
                _ = controller.applySsiIntent(.setMode(.floatingGlobe))
            } label: {
                Image(systemName: "circle.dashed")
                    .font(.caption.bold())
            }
            .buttonStyle(.bordered)
            .accessibilityLabel("Tactical Slice Mode")

            Button {
                _ = controller.applySsiIntent(.toggleVrPlanning)
            } label: {
                Text(compositorBridge.currentSsiMode == .vrPlanning ? "XR" : "VR")
                    .font(.caption.monospaced().bold())
            }
            .buttonStyle(.bordered)
            .tint(xrSwiftColor(compositorBridge.currentSsiMode == .vrPlanning ? AvionicsColorSystem.active : AvionicsColorSystem.plan))
            .accessibilityLabel("Toggle VR Planning")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .glassBackgroundEffect(in: Capsule())
        .fixedSize()
    }
}
