import FlightDeckKit
import SwiftUI

/// Full setup panel. The same page serves pre-flight and, without leaving the immersive space,
/// in-flight settings; sections that the phase of flight locks are disabled in place rather
/// than hidden, so the page never changes shape under the pilot.
struct XrDeckSetupPage: View {
    @Bindable var controller: FlightDeckController
    var bridge: XrCompositorBridge
    @Bindable var deck: XrDeckModel
    let actions: XrDeckActions

    /// Fixed content size so the content-sized window is deterministic in every state.
    static let contentSize = CGSize(width: 424, height: 760)

    private var inFlight: Bool { deck.state.stage == .flight || deck.state.stage == .exiting }
    private var profile: XrPhaseProfile { deck.state.phaseProfile }
    private var setupLocked: Bool { inFlight && !profile.allowsSetupPages }

    var body: some View {
        VStack(spacing: 12) {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    header
                    banners
                    XrMultiSourceSurveillanceCard(
                        controller: controller,
                        onOpenAccountSync: { actions.send(.sheetRequested(.account)) }
                    )
                    .disabled(setupLocked)
                    outsideWorldCard
                    ssiCard
                    setupPagesRow
                }
            }
            footer
        }
        .frame(width: Self.contentSize.width, height: Self.contentSize.height)
    }

    private var header: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text("SOKOLY XR")
                    .font(.title3.monospaced().bold())
                Text(controller.transportStatus)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            Spacer()
            if deck.deployment == .efvsResearch {
                Text("EFVS RESEARCH")
                    .font(.system(size: 9, weight: .bold, design: .monospaced))
                    .foregroundStyle(xrSwiftColor(AvionicsColorSystem.commanded))
            }
            Text(deck.phase.badgeText)
                .font(.caption.monospaced().bold())
                .foregroundStyle(.secondary)
            Circle()
                .fill(actions.statusDotColor)
                .frame(width: 10, height: 10)
        }
    }

    @ViewBuilder
    private var banners: some View {
        if bridge.isTrackingDegraded, let reason = bridge.trackingAlertMessage {
            banner(reason, systemImage: "exclamationmark.triangle.fill")
        }
        if let notice = deck.state.notice {
            banner(notice, systemImage: "info.circle.fill")
        } else if setupLocked, let restriction = profile.restrictionAnnunciation {
            banner(restriction, systemImage: "lock.fill")
        }
        if let blocked = deck.entryBlockedReason {
            banner(blocked, systemImage: "exclamationmark.triangle.fill")
        }
    }

    private func banner(_ text: String, systemImage: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: systemImage)
            Text(text)
                .font(.caption2.monospaced().bold())
        }
        .foregroundStyle(xrSwiftColor(AvionicsColorSystem.caution))
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(xrSwiftColor(AvionicsColorSystem.caution).opacity(0.18), in: RoundedRectangle(cornerRadius: 10))
    }

    // MARK: - Outside world (the removable side of the cut, except SVS)

    private var outsideWorldCard: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Label("Outside World", systemImage: "mountain.2")
                    .font(.caption.bold())
                Spacer()
                Text(outsideWorldSummary)
                    .font(.caption2.monospaced().bold())
                    .foregroundStyle(xrSwiftColor(deck.imageryCleared ? AvionicsColorSystem.caution : AvionicsColorSystem.commanded))
            }
            if deck.selectableBases.count > 1 {
                Picker("Outside World", selection: $deck.requestedBase) {
                    ForEach(deck.selectableBases) { base in
                        Text(base.rawValue).tag(base)
                    }
                }
                .pickerStyle(.segmented)
            }
            if deck.effectiveBase == .realWorld {
                Slider(value: actions.crownTurnBinding, in: 0.0...1.0)
                    .disabled(deck.imageryCleared)
                HStack(spacing: 6) {
                    Button("HUD 0%") { controller.crownTurn = 0.0 }
                    Button("Grid 14%") { controller.crownTurn = 0.16 }
                    Button("IMC 72%") { controller.crownTurn = 0.85 }
                }
                .buttonStyle(.bordered)
                .controlSize(.mini)
                .disabled(deck.imageryCleared)
            } else {
                Text("Full VR draws the synthetic world fully opaque with no see-through.")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
            Toggle("Clear outside imagery (symbology stays)", isOn: $deck.imageryCleared)
                .font(.caption2)
        }
        .padding(12)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14))
    }

    private var outsideWorldSummary: String {
        if deck.imageryCleared {
            return "IMAGE OFF"
        }
        if deck.effectiveBase == .virtualWorld {
            return "FULL VR"
        }
        if deck.isBlendLimited(crownTurn: controller.crownTurn) {
            return "SVS LIMITED"
        }
        return "SVS \(actions.selectedBlendPercent)% (≤85%)"
    }

    // MARK: - SSI

    private var ssiCard: some View {
        let planning = bridge.currentSsiMode == .vrPlanning
        return VStack(alignment: .leading, spacing: 6) {
            HStack {
                Label("3D SSI & VR Planning", systemImage: "globe.americas.fill")
                    .font(.caption.bold())
                Spacer()
                Text(bridge.currentSsiMode.rawValue.uppercased())
                    .font(.system(size: 9, weight: .bold, design: .monospaced))
                    .foregroundStyle(xrSwiftColor(planning ? AvionicsColorSystem.plan : AvionicsColorSystem.commanded))
            }
            HStack(spacing: 6) {
                Button("Hidden") { actions.hideSsi() }
                Button("Globe") { actions.showSsi(shape: .sphere) }
                Button("Slice") { actions.showSsi(shape: .cylinder) }
                Button(planning ? "Flight XR" : "VR Plan") { actions.togglePlanning() }
                    .tint(xrSwiftColor(AvionicsColorSystem.plan))
                    .disabled(!planning && !profile.allowsOpaquePlanning)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)

            HStack(spacing: 6) {
                Button("World") { actions.showSsiWorld() }
                Button("Local") { actions.showSsiLocal() }
                Button(bridge.ssiOrientationMode.shortLabel) {
                    _ = controller.applySsiIntent(.toggleOrientationMode)
                }
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)

            if let plate = controller.pinnedMapPlate {
                HStack(spacing: 6) {
                    Image(systemName: "doc.text.image")
                        .font(.caption2)
                        .foregroundStyle(xrSwiftColor(AvionicsColorSystem.active))
                    Text("d-TPP: \(plate.descriptor.title)")
                        .font(.caption2.monospaced())
                        .lineLimit(1)
                    Spacer()
                    Button("Clear") { controller.pinnedMapPlate = nil }
                        .buttonStyle(.bordered)
                        .controlSize(.mini)
                }
            }
        }
        .padding(12)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14))
    }

    // MARK: - Modal setup pages

    private var setupPagesRow: some View {
        HStack(spacing: 10) {
            Button {
                actions.send(.sheetRequested(.account))
            } label: {
                Label(
                    "Account & Sync",
                    systemImage: controller.cockpitFeedSummary.hasKey ? "checkmark.icloud.fill" : "person.crop.circle"
                )
                .frame(maxWidth: .infinity)
            }
            .disabled(!deck.state.canPresent(.account))

            Button {
                actions.send(.sheetRequested(.offlinePacks))
            } label: {
                Label("Offline Packs", systemImage: "arrow.down.circle")
                    .frame(maxWidth: .infinity)
            }
            .disabled(!deck.state.canPresent(.offlinePacks))
        }
        .buttonStyle(.bordered)
    }

    // MARK: - Footer (always visible, never scrolls away)

    @ViewBuilder
    private var footer: some View {
        if inFlight {
            HStack(spacing: 10) {
                Button {
                    actions.send(.pageSelected(.flightBar))
                } label: {
                    Label("Flight Bar", systemImage: "rectangle.compress.vertical")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                }
                .buttonStyle(.borderedProminent)
                .tint(xrSwiftColor(AvionicsColorSystem.commanded))

                Button {
                    actions.send(.exitRequested)
                } label: {
                    Label("Exit Flight XR", systemImage: "xmark")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                }
                .buttonStyle(.bordered)
            }
            .disabled(deck.state.isTransitioning)
        } else {
            Button {
                actions.send(.enterRequested)
            } label: {
                Label(
                    deck.state.stage == .entering ? "Opening Flight XR…" : "Enter Flight XR",
                    systemImage: "visionpro"
                )
                .font(.headline)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 6)
            }
            .buttonStyle(.borderedProminent)
            .tint(xrSwiftColor(AvionicsColorSystem.commanded))
            .disabled(deck.state.isTransitioning || deck.entryBlockedReason != nil)
        }
    }
}
