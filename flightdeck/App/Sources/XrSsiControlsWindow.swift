import FlightDeckKit
import SwiftUI

/// Native visionOS floating glass utility bar for the 3D SSI (`N-UP / HDG-UP`, one-handed zoom,
/// recenter, and mode switching), replacing the custom Metal-drawn pill with genuine system
/// eye-gaze hover glow, spatial sound, and pinch feedback.
struct XrSsiControlsWindow: View {
    @Bindable var controller: FlightDeckController
    @Bindable var compositorBridge: XrCompositorBridge
    var deck: XrDeckModel

    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow

    private var isNorthUp: Bool {
        compositorBridge.ssiOrientationMode == .northUp
    }

    /// Whether there is an SSI in an open flight view for this bar to control.
    private var hasSsi: Bool {
        deck.state.isInFlight && compositorBridge.isImmersiveSpaceOpen
            && compositorBridge.currentSsiMode != .hidden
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
            .disabled(
                compositorBridge.currentSsiMode != .vrPlanning
                    && !deck.state.phaseProfile.allowsOpaquePlanning
            )
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .glassBackgroundEffect(in: Capsule())
        .fixedSize()
        .task {
            // This bar is meaningless without the flight view. If the system ever presents it
            // alone (scene restoration, app relaunch), hand over to the control window and leave.
            try? await Task.sleep(nanoseconds: 300_000_000)
            if !hasSsi { leave() }
        }
        .onChange(of: hasSsi) { _, stillHasSsi in
            // The control window dismisses this bar, but it may already have been closed.
            if !stillHasSsi { leave() }
        }
    }

    private func leave() {
        if !deck.isDeckWindowVisible {
            openWindow(id: "cockpit-deck")
        }
        dismissWindow(id: "ssi-controls")
    }
}
