import FlightDeckKit
import QuartzCore
import SwiftUI

/// The single `FlightDeckXR` control window.
///
/// It routes between the setup panel and the in-flight bar purely from ``XrDeckModel/state``.
/// The immersive space is opened and dismissed only as effects of that router, and the stage
/// follows the render loop's own lifecycle report, so a space closed by the system always lands
/// back on a complete setup page instead of a stranded bar.
struct CockpitControlView: View {
    @Bindable var controller: FlightDeckController
    @Bindable var compositorBridge: XrCompositorBridge
    @Bindable var deck: XrDeckModel

    @Environment(\.openImmersiveSpace) private var openImmersiveSpace
    @Environment(\.dismissImmersiveSpace) private var dismissImmersiveSpace
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow

    @State private var didAutoLaunch: Bool = false
    @State private var lastTerrainPackCount: Int = -1

    private var actions: XrDeckActions {
        XrDeckActions(controller: controller, bridge: compositorBridge, deck: deck, send: send)
    }

    private var isCompact: Bool { deck.state.isCompact }

    /// The SSI utility bar exists only while the flight view is open and the SSI is shown.
    private var wantsSsiControls: Bool {
        deck.state.isInFlight && compositorBridge.currentSsiMode != .hidden
    }

    private var sheetBinding: Binding<XrDeckSheet?> {
        Binding(
            get: { deck.state.sheet },
            set: { if $0 == nil { send(.sheetDismissed) } }
        )
    }

    var body: some View {
        Group {
            if isCompact {
                XrFlightBar(controller: controller, bridge: compositorBridge, deck: deck, actions: actions)
            } else {
                XrDeckSetupPage(controller: controller, bridge: compositorBridge, deck: deck, actions: actions)
            }
        }
        .padding(isCompact ? 10 : 18)
        .glassBackgroundEffect(
            in: RoundedRectangle(cornerRadius: isCompact ? 22 : 24),
            displayMode: isCompact ? .implicit : .always
        )
        .sheet(item: sheetBinding) { sheet in
            switch sheet {
            case .account:
                XrAccountSyncSheet(controller: controller)
            case .offlinePacks:
                XrOfflinePacksSheet(controller: controller)
                    .onDisappear { refreshMapStyleIfPacksChanged() }
            }
        }
        .onAppear { deck.isDeckWindowVisible = true }
        .onDisappear {
            deck.isDeckWindowVisible = false
            send(.deckWindowClosed)
        }
        .onChange(of: compositorBridge.controlsRequest) { _, _ in
            send(.controlsRequested)
        }
        .onChange(of: compositorBridge.isImmersiveSpaceOpen) { _, open in
            perform(deck.reconcile(spaceOpen: open))
        }
        .onChange(of: deck.state.stage) { _, stage in
            if stage == .flight, ProcessInfo.processInfo.arguments.contains("--expand-deck") {
                send(.pageSelected(.flightSettings))
            }
        }
        .onChange(of: wantsSsiControls) { _, wanted in
            if wanted {
                openWindow(id: "ssi-controls")
            } else {
                dismissWindow(id: "ssi-controls")
            }
        }
        .onChange(of: controller.pinnedMapPlate?.pngFileUrl) { _, _ in
            compositorBridge.publishPinnedPlateImage(controller.pinnedPlateRgbaImage())
        }
        .task {
            compositorBridge.publishHwdConfig(controller.hwdCockpitConfig())
            refreshMapStyleIfPacksChanged()
            compositorBridge.publishPinnedPlateImage(controller.pinnedPlateRgbaImage())
            perform(deck.tick(controller: controller, bridge: compositorBridge))
            controller.publishXrRenderSnapshot()
            try? await Task.sleep(nanoseconds: 100_000_000)
            autoLaunchIfNeeded()
            while !Task.isCancelled {
                // Keep snapshot fresh for the 90 Hz CompositorServices render thread; step frames
                // when the setup page is open without an active compositor loop.
                if !compositorBridge.isImmersiveSpaceOpen {
                    _ = controller.stepFrame(
                        nowMs: UInt64(max(CACurrentMediaTime() * 1000.0, 0))
                    )
                }
                perform(deck.tick(controller: controller, bridge: compositorBridge))
                refreshMapStyleIfPacksChanged()
                controller.publishXrRenderSnapshot()
                controller.prefetchNearbyBasemapWaterIfNeeded()
                try? await Task.sleep(nanoseconds: 50_000_000)
            }
        }
    }

    // MARK: - Router effects

    private func send(_ event: XrDeckEvent) {
        perform(deck.send(event))
    }

    private func perform(_ effects: [XrDeckEffect]) {
        for effect in effects {
            switch effect {
            case .openImmersiveSpace:
                Task { @MainActor in
                    switch await openImmersiveSpace(id: "svs-mixed") {
                    case .opened:
                        // May ask for a dismissal when an exit was requested while opening.
                        send(.spaceOpened)
                    case .userCancelled:
                        send(.spaceOpenFailed(reason: "Flight XR entry was cancelled"))
                    case .error:
                        send(.spaceOpenFailed(reason: "Flight XR could not open"))
                    @unknown default:
                        send(.spaceOpenFailed(reason: "Flight XR could not open"))
                    }
                }
            case .dismissImmersiveSpace:
                // The render loop reports the close; `XrDeckModel.reconcile` completes the exit.
                Task { @MainActor in
                    await dismissImmersiveSpace()
                }
            }
        }
    }

    private func refreshMapStyleIfPacksChanged() {
        let count = controller.dataPackStore.installedTerrainPaths().count
        guard count != lastTerrainPackCount else { return }
        lastTerrainPackCount = count
        compositorBridge.publishStyleJson(controller.buildXrMapLibreStyleJson())
    }

    // MARK: - Launch arguments

    private func autoLaunchIfNeeded() {
        guard !didAutoLaunch else { return }
        didAutoLaunch = true
        let args = ProcessInfo.processInfo.arguments
        if args.contains("--simulator") {
            controller.xrOperatingMode = .simulator
            controller.xrReferenceFrameMode = .gravityHorizon
        }
        if let endpoint = Self.argumentValue(named: "--connext-host", in: args) {
            let parts = endpoint.split(separator: ":", maxSplits: 1).map(String.init)
            if let host = parts.first, !host.isEmpty {
                controller.connextHost = host
            }
            if parts.count == 2, let port = UInt16(parts[1]), port > 0 {
                controller.connextPort = port
            }
            if !controller.isConnextConnected {
                controller.toggleConnextConnection()
            }
        }
        if let rawBlend = Self.argumentValue(named: "--svs-blend", in: args),
           let blend = Double(rawBlend) {
            actions.crownTurnBinding.wrappedValue = blend
        } else if args.contains("--imc-svs") {
            actions.crownTurnBinding.wrappedValue = 0.72
        }
        if args.contains("--full-vr") {
            deck.requestedBase = .virtualWorld
        }
        if let rawSsiZoom = Self.argumentValue(named: "--ssi-zoom", in: args),
           let targetZoom = Double(rawSsiZoom), targetZoom.isFinite, targetZoom > 1_000.0 {
            actions.showSsi(shape: .sphere)
            actions.setSsiZoom(targetZoomMPerM: targetZoom)
        }
        // The setup page is shown first; the flight view opens only on `--open-immersive`.
        if args.contains("--open-immersive"), deck.entryBlockedReason == nil {
            send(.enterRequested)
        }
    }

    private static func argumentValue(named flag: String, in args: [String]) -> String? {
        let prefix = "\(flag)="
        for (idx, arg) in args.enumerated() {
            if arg == flag, idx + 1 < args.count {
                return args[idx + 1]
            }
            if arg.hasPrefix(prefix) {
                return String(arg.dropFirst(prefix.count))
            }
        }
        return nil
    }
}
