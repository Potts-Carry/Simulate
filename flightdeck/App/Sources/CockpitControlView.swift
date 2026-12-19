import CoreGraphics
import FlightDeckKit
import Foundation
import Observation
import QuartzCore
import SwiftUI

/// Lightweight shared bridge coordinating alerts, tracking-guard resets, SSI state, d-TPP plate
/// texture handoff, and spatial tap recall between the 90 Hz render thread and SwiftUI controls.
@Observable
final class XrCompositorBridge: @unchecked Sendable {
    var isTrackingDegraded: Bool = false
    var trackingAlertMessage: String?
    var showPreflightRequest: UInt64 = 0
    var currentSsiMode: XrSsiMode = .hidden

    @ObservationIgnored private let lock = NSLock()
    @ObservationIgnored private var _trackingResetSequence: UInt64 = 0
    @ObservationIgnored private var _showCoAltitudeStems: Bool = false
    @ObservationIgnored private var _showOffAxisCues: Bool = true
    @ObservationIgnored private var _declutterMode: TrafficXrDeclutterMode = .all
    @ObservationIgnored private var _plateImage: CGImage?
    @ObservationIgnored private var _plateImageRevision: UInt64 = 0

    var trackingResetSequence: UInt64 {
        lock.withLock { _trackingResetSequence }
    }

    var plateImageRevision: UInt64 {
        lock.withLock { _plateImageRevision }
    }

    func requestTrackingReset() {
        lock.withLock { _trackingResetSequence &+= 1 }
    }

    func publishPinnedPlateImage(_ image: CGImage?) {
        lock.withLock {
            _plateImage = image
            _plateImageRevision &+= 1
        }
    }

    func readPinnedPlateImage() -> CGImage? {
        lock.withLock { _plateImage }
    }

    func syncSymbologyOptions(
        showCoAltitudeStems: Bool,
        showOffAxisCues: Bool,
        declutterMode: TrafficXrDeclutterMode
    ) {
        lock.withLock {
            _showCoAltitudeStems = showCoAltitudeStems
            _showOffAxisCues = showOffAxisCues
            _declutterMode = declutterMode
        }
    }

    func readSymbologyOptions() -> (stems: Bool, offAxis: Bool, declutter: TrafficXrDeclutterMode) {
        lock.withLock { (_showCoAltitudeStems, _showOffAxisCues, _declutterMode) }
    }
}

/// Compact pre-flight companion window (`~460 x 620 pt`) and floating glare-shield control pill
/// for `FlightDeckXR`. On launch, auto-enters the 90 Hz `CompositorServices` stereo space and
/// collapses to the minimal glare-shield pill so the cockpit & outside sky stay clear.
struct CockpitControlView: View {
    @Bindable var controller: FlightDeckController
    @Bindable var compositorBridge: XrCompositorBridge
    @Binding var isImmersiveOpen: Bool
    @Binding var useProgressiveCrownStyle: Bool

    @Environment(\.openImmersiveSpace) private var openImmersiveSpace
    @Environment(\.dismissImmersiveSpace) private var dismissImmersiveSpace

    @State private var crownScalar: Double = 0.16
    @State private var isCompactGlareShield: Bool = false
    @State private var showOpticalTrimRow: Bool = false
    @State private var isAccountSheetPresented: Bool = false
    @State private var isOfflinePacksPresented: Bool = false
    @State private var didAutoLaunch: Bool = false

    var body: some View {
        Group {
            if isCompactGlareShield {
                compactGlareShieldPill
            } else {
                preflightWindow
            }
        }
        .padding(isCompactGlareShield ? 10 : 18)
        .glassBackgroundEffect(
            in: RoundedRectangle(cornerRadius: isCompactGlareShield ? 22 : 24),
            displayMode: isCompactGlareShield ? .implicit : .always
        )
        .sheet(isPresented: $isAccountSheetPresented) {
            XrAccountSyncSheet(controller: controller)
        }
        .sheet(isPresented: $isOfflinePacksPresented) {
            XrOfflinePacksSheet(controller: controller)
        }
        .onChange(of: compositorBridge.showPreflightRequest) { _, _ in
            Task { @MainActor in
                await dismissImmersiveSpace()
                isImmersiveOpen = false
                isCompactGlareShield = false
            }
        }
        .onChange(of: isImmersiveOpen) { _, opened in
            if opened, !ProcessInfo.processInfo.arguments.contains("--expand-deck") {
                isCompactGlareShield = true
            } else if !opened {
                isCompactGlareShield = false
            }
        }
        .onChange(of: crownScalar) { _, newValue in
            controller.crownTurn = Float(newValue)
            controller.publishXrRenderSnapshot()
        }
        .onChange(of: controller.crownTurn) { _, newTurn in
            let d = Double(newTurn)
            if abs(crownScalar - d) > 0.005 {
                crownScalar = d
            }
        }
        .onChange(of: controller.showCoAltitudeStems) { _, _ in syncSymbology() }
        .onChange(of: controller.showOffAxisTargetCues) { _, _ in syncSymbology() }
        .onChange(of: controller.xrDeclutterMode) { _, _ in syncSymbology() }
        .onChange(of: controller.pinnedMapPlate?.pngFileUrl) { _, _ in
            compositorBridge.publishPinnedPlateImage(controller.pinnedPlateRgbaImage())
        }
        .task {
            crownScalar = Double(controller.crownTurn)
            syncSymbology()
            compositorBridge.publishPinnedPlateImage(controller.pinnedPlateRgbaImage())
            controller.publishXrRenderSnapshot()
            await autoLaunchIfNeeded()
            while !Task.isCancelled {
                // Keep snapshot fresh for the 90 Hz CompositorServices render thread; step frames
                // when the pre-flight window is open without an active compositor loop.
                if !isImmersiveOpen {
                    _ = controller.stepFrame(
                        nowMs: UInt64(max(CACurrentMediaTime() * 1000.0, 0))
                    )
                }
                controller.publishXrRenderSnapshot()
                try? await Task.sleep(nanoseconds: 50_000_000)
            }
        }
    }

    private func syncSymbology() {
        compositorBridge.syncSymbologyOptions(
            showCoAltitudeStems: controller.showCoAltitudeStems,
            showOffAxisCues: controller.showOffAxisTargetCues,
            declutterMode: controller.xrDeclutterMode
        )
    }

    @MainActor
    private func autoLaunchIfNeeded() async {
        guard !didAutoLaunch else { return }
        didAutoLaunch = true
        let args = ProcessInfo.processInfo.arguments
        if args.contains("--imc-svs") {
            controller.crownTurn = 0.72
            crownScalar = 0.72
        }
        // Default to showing the clean compact Pre-Flight window first; auto-enter `svs-mixed`
        // only when `--open-immersive` is explicitly passed.
        guard args.contains("--open-immersive"), !isImmersiveOpen else { return }
        let result = await openImmersiveSpace(id: "svs-mixed")
        if case .opened = result {
            isImmersiveOpen = true
            isCompactGlareShield = true
        }
    }

    private func alignCabinBoresight() {
        if let m = controller.rawHeadTransform {
            controller.alignXrBoresightToHeadTransform(m)
        } else {
            controller.alignXrBoresightToCurrentHead()
        }
        compositorBridge.requestTrackingReset()
        controller.publishXrRenderSnapshot()
    }

    // MARK: - Compact Pre-Flight Window (~460 x 620 pt)

    private var preflightWindow: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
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
                    Circle()
                        .fill(statusDotColor)
                        .frame(width: 10, height: 10)
                }

                if compositorBridge.isTrackingDegraded, let reason = compositorBridge.trackingAlertMessage {
                    HStack(spacing: 8) {
                        Image(systemName: "exclamationmark.triangle.fill")
                        Text(reason)
                            .font(.caption2.monospaced().bold())
                    }
                    .foregroundStyle(xrSwiftColor(AvionicsColorSystem.caution))
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(xrSwiftColor(AvionicsColorSystem.caution).opacity(0.18), in: RoundedRectangle(cornerRadius: 10))
                }

                XrMultiSourceSurveillanceCard(
                    controller: controller,
                    onOpenAccountSync: { isAccountSheetPresented = true }
                )

                // Compact SVS / Passthrough blend control
                let virtPct = Int((min(max(crownScalar, 0.0), 1.0) * Double(SvsBlendWeights.maxVirtualOpacity) * 100.0).rounded())
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Label("SVS Terrain Blend", systemImage: "mountain.2")
                            .font(.caption.bold())
                        Spacer()
                        Text("\(virtPct)% (≤85%)")
                            .font(.caption2.monospaced().bold())
                            .foregroundStyle(xrSwiftColor(AvionicsColorSystem.commanded))
                    }
                    Slider(value: $crownScalar, in: 0.0...1.0)
                    HStack(spacing: 6) {
                        Button("HUD 0%") { crownScalar = 0.0 }
                        Button("Grid 14%") { crownScalar = 0.16 }
                        Button("IMC 72%") { crownScalar = 0.85 }
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                    Toggle("Progressive IMC Sky Dimming", isOn: $useProgressiveCrownStyle)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
                .padding(12)
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14))

                // Compact 3D SSI & VR Planning controls
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Label("3D SSI & VR Planning", systemImage: "globe.americas.fill")
                            .font(.caption.bold())
                        Spacer()
                        Text(compositorBridge.currentSsiMode.rawValue.uppercased())
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(xrSwiftColor(compositorBridge.currentSsiMode == .vrPlanning ? AvionicsColorSystem.plan : AvionicsColorSystem.commanded))
                    }
                    HStack(spacing: 6) {
                        Button("Hidden") { _ = controller.applySsiIntent(.setMode(.hidden)) }
                        Button("Globe") {
                            _ = controller.applySsiIntent(.setClipShape(.sphere))
                            _ = controller.applySsiIntent(.setMode(.floatingGlobe))
                        }
                        Button("Slice") {
                            _ = controller.applySsiIntent(.setClipShape(.cylinder))
                            _ = controller.applySsiIntent(.setMode(.floatingGlobe))
                        }
                        Button(compositorBridge.currentSsiMode == .vrPlanning ? "Flight XR" : "VR Plan") {
                            _ = controller.applySsiIntent(.toggleVrPlanning)
                        }
                        .tint(xrSwiftColor(AvionicsColorSystem.plan))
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
                            Button("Clear") {
                                controller.pinnedMapPlate = nil
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.mini)
                        }
                    }
                }
                .padding(12)
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14))

                HStack(spacing: 10) {
                    Button {
                        isAccountSheetPresented = true
                    } label: {
                        Label(
                            "Account & Sync",
                            systemImage: controller.cockpitFeedSummary.hasKey ? "checkmark.icloud.fill" : "person.crop.circle"
                        )
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.bordered)

                    Button {
                        isOfflinePacksPresented = true
                    } label: {
                        Label("Offline Packs", systemImage: "arrow.down.circle")
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.bordered)
                }

                Button {
                    Task {
                        if isImmersiveOpen {
                            isCompactGlareShield = true
                        } else {
                            let res = await openImmersiveSpace(id: "svs-mixed")
                            if case .opened = res {
                                isImmersiveOpen = true
                                isCompactGlareShield = true
                            }
                        }
                    }
                } label: {
                    Label(
                        isImmersiveOpen ? "Return to Flight XR" : "Enter Flight XR",
                        systemImage: "visionpro"
                    )
                    .font(.headline)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6)
                }
                .buttonStyle(.borderedProminent)
                .tint(xrSwiftColor(AvionicsColorSystem.commanded))
            }
        }
        .frame(width: 424)
    }

    // MARK: - Floating Glare-Shield Pill (while immersed)

    private var compactGlareShieldPill: some View {
        VStack(spacing: 8) {
            HStack(spacing: 10) {
                Circle()
                    .fill(statusDotColor)
                    .frame(width: 9, height: 9)

                Text(compositorBridge.isTrackingDegraded ? "TRACKING LOST" : controller.xrOperatingMode.title.uppercased())
                    .font(.caption.monospaced().bold())
                    .foregroundStyle(compositorBridge.isTrackingDegraded ? xrSwiftColor(AvionicsColorSystem.caution) : .primary)

                Button {
                    alignCabinBoresight()
                } label: {
                    Label("Align Cabin", systemImage: "scope")
                        .font(.caption.bold())
                }
                .buttonStyle(.bordered)
                .tint(xrSwiftColor(AvionicsColorSystem.commanded))

                Button {
                    showOpticalTrimRow.toggle()
                } label: {
                    Label("Trim", systemImage: showOpticalTrimRow ? "chevron.up" : "slider.horizontal.3")
                        .font(.caption.bold())
                }
                .buttonStyle(.bordered)

                Button {
                    isCompactGlareShield = false
                } label: {
                    Label("Preflight", systemImage: "rectangle.expand.vertical")
                        .font(.caption.bold())
                }
                .buttonStyle(.bordered)

                Button {
                    Task {
                        await dismissImmersiveSpace()
                        isImmersiveOpen = false
                        isCompactGlareShield = false
                    }
                } label: {
                    Label("Exit XR", systemImage: "xmark.circle.fill")
                        .font(.caption.bold())
                }
                .buttonStyle(.borderedProminent)
                .tint(xrSwiftColor(AvionicsColorSystem.caution))
            }

            if showOpticalTrimRow {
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

                    HStack(spacing: 6) {
                        Text("SVS")
                            .font(.caption2.monospaced().bold())
                            .foregroundStyle(.secondary)
                        Slider(value: $crownScalar, in: 0.0...1.0)
                            .frame(width: 150)
                        Text("\(Int((crownScalar * Double(SvsBlendWeights.maxVirtualOpacity) * 100.0).rounded()))%")
                            .font(.caption2.monospaced().bold())
                            .frame(width: 34, alignment: .trailing)
                    }

                    HStack(spacing: 6) {
                        Text("SSI")
                            .font(.caption2.monospaced().bold())
                            .foregroundStyle(.secondary)
                        Button("Off") { _ = controller.applySsiIntent(.setMode(.hidden)) }
                        Button("Globe") {
                            _ = controller.applySsiIntent(.setClipShape(.sphere))
                            _ = controller.applySsiIntent(.setMode(.floatingGlobe))
                        }
                        Button("Slice") {
                            _ = controller.applySsiIntent(.setClipShape(.cylinder))
                            _ = controller.applySsiIntent(.setMode(.floatingGlobe))
                        }
                        Button(compositorBridge.currentSsiMode == .vrPlanning ? "Flight XR" : "VR Plan") {
                            _ = controller.applySsiIntent(.toggleVrPlanning)
                        }
                        .tint(xrSwiftColor(compositorBridge.currentSsiMode == .vrPlanning ? AvionicsColorSystem.active : AvionicsColorSystem.plan))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                }
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 2)
    }

    private var statusDotColor: Color {
        if compositorBridge.isTrackingDegraded {
            return xrSwiftColor(AvionicsColorSystem.caution)
        }
        switch controller.xrOperatingMode {
        case .liveCockpit:
            return xrSwiftColor(controller.cockpitFeedSummary.activeSenderId != 0 || controller.isConnextConnected ? AvionicsColorSystem.active : AvionicsColorSystem.label)
        case .simulator:
            return xrSwiftColor(controller.externalSimPacketsReceived > 0 || controller.isConnextConnected ? AvionicsColorSystem.active : AvionicsColorSystem.label)
        }
    }
}
