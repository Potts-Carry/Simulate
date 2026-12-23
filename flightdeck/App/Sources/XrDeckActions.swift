import FlightDeckKit
import QuartzCore
import SwiftUI

/// Shared intents used by every page of the control window, so the setup panel and the in-flight
/// bar drive the same state through the same code paths.
@MainActor
struct XrDeckActions {
    let controller: FlightDeckController
    let bridge: XrCompositorBridge
    let deck: XrDeckModel
    /// Sends an event to the router and performs the resulting effects.
    let send: (XrDeckEvent) -> Void

    var crownTurnBinding: Binding<Double> {
        Binding(
            get: { Double(controller.crownTurn) },
            set: { newValue in
                let next = Float(min(max(newValue, 0.0), 1.0))
                if abs(controller.crownTurn - next) > 0.001 {
                    controller.crownTurn = next
                }
            }
        )
    }

    /// `SVS` terrain opacity (`percent`) the pilot's blend selects before any phase limit.
    var selectedBlendPercent: Int {
        // Capped, not scaled: this is the opacity `XrOutsideWorldDirective` draws with.
        let turn = max(Double(controller.crownTurn), 0.0)
        return Int((min(turn, Double(SvsBlendWeights.maxVirtualOpacity)) * 100.0).rounded())
    }

    var statusDotColor: Color {
        if bridge.isTrackingDegraded {
            return xrSwiftColor(AvionicsColorSystem.caution)
        }
        let linked: Bool = switch controller.xrOperatingMode {
        case .liveCockpit:
            controller.cockpitFeedSummary.activeSenderId != 0 || controller.isConnextConnected
        case .simulator:
            controller.externalSimPacketsReceived > 0 || controller.isConnextConnected
        }
        return xrSwiftColor(linked ? AvionicsColorSystem.active : AvionicsColorSystem.label)
    }

    func alignCabinBoresight() {
        if let m = controller.rawHeadTransform {
            controller.alignXrBoresightToHeadTransform(m)
        } else {
            controller.alignXrBoresightToCurrentHead()
        }
        bridge.requestTrackingReset()
        controller.publishXrRenderSnapshot()
    }

    func hideSsi() {
        _ = controller.applySsiIntent(.setMode(.hidden))
    }

    func showSsi(shape: XrSsiClipShape) {
        _ = controller.applySsiIntent(.setClipShape(shape))
        _ = controller.applySsiIntent(.setMode(.floatingGlobe))
    }

    func showSsiWorld() {
        showSsi(shape: .sphere)
        setSsiZoom(targetZoomMPerM: XrSsiSubfrustumBuilder.worldPresetZoomMPerM)
    }

    func showSsiLocal() {
        showSsi(shape: .sphere)
        setSsiZoom(targetZoomMPerM: XrSsiSubfrustumBuilder.localPresetZoomMPerM)
        _ = controller.applySsiIntent(.recenterOwnship)
    }

    /// Toggles the opaque planning view; entering it is refused while the phase forbids it.
    func togglePlanning() {
        if bridge.currentSsiMode != .vrPlanning, !deck.state.phaseProfile.allowsOpaquePlanning {
            return
        }
        _ = controller.applySsiIntent(.toggleVrPlanning)
    }

    func setSsiZoom(targetZoomMPerM: Double) {
        let nowMs = UInt64(max(CACurrentMediaTime() * 1000.0, 0))
        let currentZoom = controller.stepAndFetchSsiFrame(dtSec: 0.0, nowMs: nowMs)?.zoomScaleMPerM
            ?? XrSsiSubfrustumBuilder.localPresetZoomMPerM
        guard currentZoom.isFinite, currentZoom > 0.0, targetZoomMPerM.isFinite, targetZoomMPerM > 0.0 else {
            return
        }
        let factor = currentZoom / targetZoomMPerM
        if abs(factor - 1.0) > 0.005 {
            _ = controller.applySsiIntent(.pinchZoom(factor: factor))
        }
    }
}
