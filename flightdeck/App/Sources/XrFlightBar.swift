import FlightDeckKit
import SwiftUI

/// Minimal in-flight control bar. It keeps the forward view clear and always carries the
/// one-touch imagery clear, so outside-world imagery can be removed and restored without
/// opening any page.
struct XrFlightBar: View {
    @Bindable var controller: FlightDeckController
    var bridge: XrCompositorBridge
    @Bindable var deck: XrDeckModel
    let actions: XrDeckActions

    private var showsControls: Bool { deck.state.page == .flightControls }
    private var profile: XrPhaseProfile { deck.state.phaseProfile }

    var body: some View {
        VStack(spacing: 8) {
            primaryRow
            if let line = annunciation {
                Text(line)
                    .font(.caption2.monospaced().bold())
                    .foregroundStyle(xrSwiftColor(AvionicsColorSystem.caution))
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
            }
            if showsControls {
                quickControls
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 2)
        .fixedSize()
    }

    /// Highest-priority single line: tracking loss, then router notice, then phase restriction.
    private var annunciation: String? {
        if bridge.isTrackingDegraded {
            return bridge.trackingAlertMessage ?? XrTrackingGuard.degradedAlertMessage
        }
        if let notice = deck.state.notice {
            return notice
        }
        if deck.isBlendLimited(crownTurn: controller.crownTurn) || !profile.allowsSetupPages {
            return profile.restrictionAnnunciation
        }
        return nil
    }

    private var primaryRow: some View {
        HStack(spacing: 10) {
            Circle()
                .fill(actions.statusDotColor)
                .frame(width: 9, height: 9)

            Text(deck.phase.badgeText)
                .font(.caption.monospaced().bold())
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)

            Button {
                deck.imageryCleared.toggle()
            } label: {
                barLabel(
                    deck.imageryCleared ? "Image Off" : "Clear Image",
                    systemImage: deck.imageryCleared ? "eye.slash.fill" : "eye"
                )
            }
            .buttonStyle(.borderedProminent)
            .tint(xrSwiftColor(deck.imageryCleared ? AvionicsColorSystem.caution : AvionicsColorSystem.commanded))
            .accessibilityLabel(deck.imageryCleared ? "Restore outside imagery" : "Clear outside imagery")

            Button {
                actions.alignCabinBoresight()
            } label: {
                barLabel("Align", systemImage: "scope")
            }
            .buttonStyle(.bordered)

            Button {
                actions.send(.pageSelected(showsControls ? .flightBar : .flightControls))
            } label: {
                barLabel("Controls", systemImage: showsControls ? "chevron.up" : "slider.horizontal.3")
            }
            .buttonStyle(.bordered)

            Button {
                actions.send(.pageSelected(.flightSettings))
            } label: {
                barLabel("Settings", systemImage: "gearshape.fill")
            }
            .buttonStyle(.bordered)

            Button {
                actions.send(.exitRequested)
            } label: {
                barLabel("Exit", systemImage: "xmark")
            }
            .buttonStyle(.bordered)
            .disabled(deck.state.isTransitioning)
            .accessibilityLabel("Exit Flight XR")
        }
    }

    private func barLabel(_ title: String, systemImage: String) -> some View {
        Label(title, systemImage: systemImage)
            .font(.caption.bold())
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
    }

    private var quickControls: some View {
        VStack(spacing: 6) {
            HStack(spacing: 8) {
                Text(String(format: "Y %+.1f°", controller.boresightTrimYawDeg))
                    .font(.caption2.monospaced().bold())
                    .foregroundStyle(.secondary)
                Button("-0.5°") { controller.adjustXrBoresightTrim(dYawDeg: -0.5, dPitchDeg: 0.0) }
                Button("+0.5°") { controller.adjustXrBoresightTrim(dYawDeg: 0.5, dPitchDeg: 0.0) }

                Divider().frame(height: 14)

                Text(String(format: "P %+.1f°", controller.boresightTrimPitchDeg))
                    .font(.caption2.monospaced().bold())
                    .foregroundStyle(.secondary)
                Button("-0.5°") { controller.adjustXrBoresightTrim(dYawDeg: 0.0, dPitchDeg: -0.5) }
                Button("+0.5°") { controller.adjustXrBoresightTrim(dYawDeg: 0.0, dPitchDeg: 0.5) }

                Button("Reset") {
                    controller.resetXrBoresightTrim()
                    controller.publishXrRenderSnapshot()
                }
                .tint(xrSwiftColor(AvionicsColorSystem.caution))
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)

            if deck.effectiveBase == .realWorld {
                HStack(spacing: 6) {
                    Text("SVS")
                        .font(.caption2.monospaced().bold())
                        .foregroundStyle(.secondary)
                    Slider(value: actions.crownTurnBinding, in: 0.0...1.0)
                        .frame(width: 150)
                    Text("\(actions.selectedBlendPercent)%")
                        .font(.caption2.monospaced().bold())
                        .frame(width: 34, alignment: .trailing)
                }
                .disabled(deck.imageryCleared)
            }

            HStack(spacing: 6) {
                Text("SSI")
                    .font(.caption2.monospaced().bold())
                    .foregroundStyle(.secondary)
                Button("Off") { actions.hideSsi() }
                Button("Globe") { actions.showSsi(shape: .sphere) }
                Button("Slice") { actions.showSsi(shape: .cylinder) }
                Button("World") { actions.showSsiWorld() }
                Button("Local") { actions.showSsiLocal() }
                Button(bridge.currentSsiMode == .vrPlanning ? "Flight XR" : "VR Plan") {
                    actions.togglePlanning()
                }
                .tint(xrSwiftColor(bridge.currentSsiMode == .vrPlanning ? AvionicsColorSystem.active : AvionicsColorSystem.plan))
                .disabled(bridge.currentSsiMode != .vrPlanning && !profile.allowsOpaquePlanning)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)
        }
    }
}
