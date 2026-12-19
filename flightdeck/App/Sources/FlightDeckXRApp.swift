import CompositorServices
import FlightDeckKit
import SwiftUI
import UIKit

@main
struct FlightDeckXRApp: App {
    private static let crownProgressiveStyle = ProgressiveImmersionStyle(
        immersion: 0.10...Double(SvsBlendWeights.maxVirtualOpacity),
        initialAmount: 0.55
    )

    @Environment(\.scenePhase) private var scenePhase
    @State private var controller: FlightDeckController = {
        let c = FlightDeckController(body: .earthWgs84Egm96)
        // Default to Natural See-Through (`14%` subtle terrain contour grid, `86%` pure outside passthrough).
        c.crownTurn = 0.16
        c.openUserStore()
        c.openNoticeCacheStore()
        c.reloadUserFilingStore()
        _ = c.syncDocSyncKeyToRust()
        c.startCockpitFeedReceiver()
        c.publishXrRenderSnapshot()
        return c
    }()
    @State private var compositorBridge = XrCompositorBridge()
    @State private var isImmersiveOpen = false
    /// Default `.mixed` keeps 100% undimmed camera passthrough of the real cockpit & sky;
    /// `ProgressiveImmersionStyle` is opt-in only when the pilot wants simulated IMC environment dimming.
    @State private var useProgressiveCrownStyle = false
    @State private var immersionStyle: ImmersionStyle = .mixed

    var body: some Scene {
        WindowGroup("Sokoly XR", id: "cockpit-deck") {
            CockpitControlView(
                controller: controller,
                compositorBridge: compositorBridge,
                isImmersiveOpen: $isImmersiveOpen,
                useProgressiveCrownStyle: $useProgressiveCrownStyle
            )
            .onChange(of: useProgressiveCrownStyle) { _, progressive in
                immersionStyle = progressive ? Self.crownProgressiveStyle : .mixed
            }
            .task {
                // Sweep any persisted volumetric scene sessions from older builds.
                for session in UIApplication.shared.openSessions where session.role == .windowApplicationVolumetric {
                    UIApplication.shared.requestSceneSessionDestruction(session, options: nil)
                }
                // Mount/refresh installed offline DataPackStore packs on launch without blocking UI.
                let online = !ProcessInfo.processInfo.arguments.contains("--offline")
                if online {
                    await controller.dataPackStore.syncIfNeededInBackground()
                }
            }
            .task(id: "\(scenePhase == .active):\(controller.activeUserId)") {
                guard scenePhase == .active else { return }
                let online = !ProcessInfo.processInfo.arguments.contains("--offline")
                controller.notifyDocSyncForeground()
                await controller.monitorDocSync(online: online)
            }
            .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
                _ = controller.syncDocSyncKeyToRust()
                if controller.xrOperatingMode == .liveCockpit {
                    controller.startCockpitFeedReceiver()
                }
                controller.publishXrRenderSnapshot()
            }
        }
        .windowResizability(.contentSize)
        .defaultSize(width: 460, height: 620)
        .defaultWindowPlacement { _, _ in
            // Place compact pre-flight / glare-shield pill in the lower lap utility zone so the
            // forward windshield and sky remain unobstructed.
            WindowPlacement(.utilityPanel)
        }

        ImmersiveSpace(id: "svs-mixed") {
            CompositorLayer(configuration: XrCompositorConfiguration()) { layer in
                let (styleJson, glyphAtlas) = MainActor.assumeIsolated {
                    (controller.buildXrMapLibreStyleJson(), controller.instrumentGlyphAtlas)
                }
                XrCompositorRenderer(
                    layerRenderer: layer,
                    controller: controller,
                    bridge: compositorBridge,
                    initialStyleJson: styleJson,
                    glyphAtlas: glyphAtlas
                ).start()
            }
        }
        .immersionStyle(
            selection: $immersionStyle,
            in: .mixed,
            Self.crownProgressiveStyle
        )

        // Upgrade-safe shim: dismisses any persisted `terrain-volume` session restored by visionOS
        // from older builds instead of trapping on missing `UIWindowSceneSessionRoleVolumetricApplication`.
        WindowGroup(id: "terrain-volume") {
            LegacyVolumetricSessionDismissView()
        }
        .windowStyle(.volumetric)
        .defaultSize(width: 0.01, height: 0.01, depth: 0.01, in: .meters)
    }
}

private struct LegacyVolumetricSessionDismissView: View {
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow

    var body: some View {
        Color.clear
            .task {
                let hasMainWindow = UIApplication.shared.connectedScenes.contains {
                    $0.session.role == .windowApplication
                }
                if !hasMainWindow {
                    openWindow(id: "cockpit-deck")
                }
                dismissWindow(id: "terrain-volume")
                for session in UIApplication.shared.openSessions where session.role == .windowApplicationVolumetric {
                    UIApplication.shared.requestSceneSessionDestruction(session, options: nil)
                }
            }
    }
}
