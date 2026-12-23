import AuthgateKit
import FlightDeckAuth
import IndicateAppleDisplay
import SwiftUI
import FlightDeckKit

/// Main iPadOS viewport uniting the full-screen 3D globe/chart canvas, dead-center transparent
/// conformal HUD (`FPV` boresight only), icon-only top-left Layers button, top-right `Map | SVS`
/// controls, and bottom EFB `FPL` + `Sokoly` GCS command bar.
struct PadCockpitView: View {
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var svsSubMode: SvsSubMode
    @Binding var svsLookOffset: SvsLookOffset
    @Binding var followMode: MapFollowMode
    @Binding var northLocked: Bool
    @Binding var layers: PadLayerConfiguration
    @Binding var orbit: OrbitCameraState
    @Binding var showHudOverlay: Bool
    @Binding var isLayersPanelExpanded: Bool
    @Binding var layersSubmenu: LayersSubmenuPage?
    @Binding var isFplSheetPresented: Bool
    @Binding var isReceiverSheetPresented: Bool
    @Binding var isDownloadsSheetPresented: Bool
    @Binding var presentedPlateRequest: PresentedPlateRequest?
    @Binding var mapHoldSelection: MapHoldSelection?
    @Binding var inspectedWaypoint: NavigationPoint?
    @Binding var bannerText: String?
    var fplInitialQuery: String = ""
    @Binding var fplInitialTab: PadFplSheetTab

    @State private var effectiveZoom: Double = 1.55
    @State private var isSvsGlanceHudActive: Bool = false
    @State private var hudGlanceFadeOpacity: Double = 1.0
    @State private var isPlateOptionsPopoverPresented: Bool = false
    @State private var preferredFollowOrientation: MapFollowMode = .northUp
    @State private var legInsertSelection: LegInsertSelection?
    @State private var pinnedLegDropPreview: PadRubberBandPreview?
    @State private var routeLegDragHud: RouteLegDragHudState?
    @State private var isMapSearchExpanded: Bool = false
    @State private var inspectedAirspace: InspectedAirspace?
    @State private var selectedHoldAirspaceId: String?
    @State private var highlightedAirspace: InspectedAirspace?
    @State private var keepAirspaceHighlightOnDismiss: Bool = false
    /// Non-reactive live canvas size box so resize never invalidates `PadCockpitView.body` per pixel.
    @State private var viewportSizeBox = PadViewportSizeBox()
    /// Quantized responsive layout context injected into HUD chrome and floating panels.
    @State private var layoutContext = PadLayoutContext()
    @State private var inspectedHotspot: (icao: String, label: String, csText: String)?
    @State private var isBriefingPanelOpen = false
    @State private var briefingFocusGroupId: String?
    @State private var briefingClock = Date()
    @State private var mapFlyRequest: MapFlyRequest?
    @State private var briefingPdfRequest: BriefingPdfRequest?
    @State private var isBriefingAssistantOpen = false
    @State private var isBriefingStopDetailOpen = false
    @State private var isAccountSheetPresented = false
    @State private var pendingVfrClosePrompt: PendingVfrClosePrompt?
    @State private var passkeyOnboardingPresentation: PasskeyOnboardingPresentation?
    @State private var hasCheckedLaunchSignIn = false
    @State private var launchAuthCoordinator = PadPasskeyAuthCoordinator()
    @State private var liveMapOrientation = PadLiveMapOrientation()

    /// Conformal HUD is strictly a 1st-person cockpit (`SVS -> FPV`) boresight instrument;
    /// exiting `SVS` or switching to `Chase` never leaves HUD symbology over the map.
    private var isConformalHudVisible: Bool {
        primaryMode == .svs && svsSubMode == .fpv && showHudOverlay
    }

    /// Hide the collapsed bottom dock whenever an editor/receiver/downloads/plate modal sheet is presented (`Pilotage` pattern)
    /// so the planner sheet and bottom controls never overlap.
    private var isModalSheetPresented: Bool {
        isFplSheetPresented || isReceiverSheetPresented || isDownloadsSheetPresented
            || isAccountSheetPresented || passkeyOnboardingPresentation != nil
            || presentedPlateRequest != nil || inspectedWaypoint != nil || inspectedAirspace != nil
            || (isLayersPanelExpanded && layoutContext.isCompact)
            || (isBriefingPanelOpen && layoutContext.isCompact)
    }

    private var compactLayersSheetBinding: Binding<Bool> {
        Binding(
            get: { isLayersPanelExpanded && layoutContext.isCompact },
            set: { presented in
                if !presented {
                    isLayersPanelExpanded = false
                    layersSubmenu = nil
                }
            }
        )
    }

    private var compactBriefingSheetBinding: Binding<Bool> {
        Binding(
            get: {
                isBriefingPanelOpen
                    && layoutContext.isCompact
                    && briefingSummary != nil
                    && briefingSummary?.state != .fetching
            },
            set: { presented in
                if !presented {
                    controller.selectBriefingItem(nil)
                    isBriefingPanelOpen = false
                }
            }
        )
    }

    private var isBriefingTourKeyboardActive: Bool {
        controller.isBriefingTourExpanded
            && primaryMode == .map
            && controller.primaryBody == .earth
            && controller.activeBriefingTour != nil
            && !isMapSearchExpanded
            && !isModalSheetPresented
            && !isBriefingAssistantOpen
            && !isBriefingStopDetailOpen
            && briefingPdfRequest == nil
            && mapHoldSelection == nil
            && legInsertSelection == nil
    }

    /// Computes any active offline-pack invalidation or missing-download alert for enabled layers on Earth.
    private var activePackInvalidationAlert: (message: String, isExpired: Bool)? {
        guard controller.primaryBody == .earth else { return nil }
        let store = controller.dataPackStore
        var expiredItems: [String] = []
        var missingItems: [String] = []

        switch layers.aeroChart {
        case .none:
            break
        case .usVfr:
            switch store.usVfrChartStatus() {
            case .valid:
                break
            case .expired:
                expiredItems.append("US VFR Chart")
            case .notYetEffective, .notDownloaded:
                missingItems.append("US VFR Chart")
            }
        case .ifrLow:
            let lowVal = store.validity(for: .faaIfrLow)
            if lowVal.isExpiredInvalid {
                expiredItems.append("IFR Low Chart")
            } else if !lowVal.isValidForUse {
                missingItems.append("IFR Low Chart")
            }
        case .ifrHigh:
            let highVal = store.validity(for: .faaIfrHigh)
            if highVal.isExpiredInvalid {
                expiredItems.append("IFR High Chart")
            } else if !highVal.isValidForUse {
                missingItems.append("IFR High Chart")
            }
        }

        if layers.airspace3D {
            let airVal = store.validity(for: .faaNasrAirspace)
            if airVal.isExpiredInvalid {
                expiredItems.append("3D Airspace")
            } else if !airVal.isValidForUse {
                missingItems.append("3D Airspace")
            }
        }

        if layers.aeroNavOverlay {
            let wptVal = store.validity(for: .faaNasrWaypoints)
            if wptVal.isExpiredInvalid {
                expiredItems.append("Navdata")
            }
        }

        if layers.airportSurface && layers.airportRunways {
            let surfVal = store.validity(for: .faaAirportSurface)
            if surfVal.isExpiredInvalid {
                expiredItems.append("Airport Surface")
            }
        }

        if !expiredItems.isEmpty {
            return ("\(expiredItems.joined(separator: " + ")) EXPIRED — INVALID & SUPPRESSED", true)
        }
        if !missingItems.isEmpty {
            return ("\(missingItems.joined(separator: " + ")) NOT DOWNLOADED — OFFLINE PACK REQUIRED", false)
        }
        return nil
    }

    var body: some View {
        withModalSheets(cockpitWithEvents)
            .environment(\.padLayoutContext, layoutContext)
            .onChange(of: controller.graphicTfrRevision) { _, _ in refreshGraphicTfrSelection() }
    }

    @ViewBuilder
    private var coreCockpitBase: some View {
        ZStack {
            // Full-screen (`ignoresSafeArea`) container shared identically by `MaplibreMetalView`
            // and `TransparentHudOverlay` so HUD boresight (`Layout.centre`) is at exact (50%, 50%).
            GeometryReader { fullGeo in
                ZStack {
                    MaplibreMetalView(
                        controller: controller,
                        primaryMode: $primaryMode,
                        svsSubMode: $svsSubMode,
                        svsLookOffset: $svsLookOffset,
                        followMode: $followMode,
                        northLocked: $northLocked,
                        layers: $layers,
                        orbit: $orbit,
                        liveOrientation: liveMapOrientation,
                        showHudOverlay: $showHudOverlay,
                        effectiveZoom: $effectiveZoom,
                        isSvsGlanceHudActive: $isSvsGlanceHudActive,
                        onCanvasInteraction: {
                            if inspectedHotspot != nil {
                                inspectedHotspot = nil
                            }
                            if legInsertSelection != nil {
                                legInsertSelection = nil
                                pinnedLegDropPreview = nil
                            }
                            if isMapSearchExpanded {
                                withAnimation(.spring(response: 0.25, dampingFraction: 0.88)) {
                                    isMapSearchExpanded = false
                                }
                            }
                            if isLayersPanelExpanded {
                                withAnimation(.easeOut(duration: 0.16)) {
                                    isLayersPanelExpanded = false
                                    layersSubmenu = nil
                                }
                            }
                        },
                        onTapBlankMap: {
                            if inspectedHotspot != nil {
                                inspectedHotspot = nil
                            }
                            if mapHoldSelection != nil {
                                mapHoldSelection = nil
                            }
                            if legInsertSelection != nil {
                                legInsertSelection = nil
                                pinnedLegDropPreview = nil
                            }
                            if inspectedAirspace != nil {
                                inspectedAirspace = nil
                            }
                            if inspectedWaypoint != nil {
                                inspectedWaypoint = nil
                            }
                            selectedHoldAirspaceId = nil
                            keepAirspaceHighlightOnDismiss = false
                            if highlightedAirspace != nil {
                                highlightedAirspace = nil
                            }
                            if isMapSearchExpanded {
                                withAnimation(.spring(response: 0.25, dampingFraction: 0.88)) {
                                    isMapSearchExpanded = false
                                }
                            }
                            if isLayersPanelExpanded {
                                withAnimation(.easeOut(duration: 0.16)) {
                                    isLayersPanelExpanded = false
                                    layersSubmenu = nil
                                }
                            }
                        },
                        onMapLongPress: { loc, lat, lon, elev in
                            legInsertSelection = nil
                            pinnedLegDropPreview = nil
                            isMapSearchExpanded = false
                            let held = controller.makeHeldCoordinatePoint(
                                latitudeDeg: lat,
                                longitudeDeg: lon,
                                groundElevationMeters: elev
                            )
                            let nearby = controller.nearbyNavigationCandidates(
                                latitudeDeg: lat,
                                longitudeDeg: lon
                            )
                            let airspaces = controller.airspacesAtPoint(latitudeDeg: lat, longitudeDeg: lon)
                            let hazards = activeBriefingHazardsNear(latitudeDeg: lat, longitudeDeg: lon)
                            withAnimation(.easeOut(duration: 0.14)) {
                                isLayersPanelExpanded = false
                                layersSubmenu = nil
                                mapHoldSelection = MapHoldSelection(
                                    screenPoint: loc,
                                    latitudeDeg: lat,
                                    longitudeDeg: lon,
                                    groundElevationMeters: elev,
                                    heldPoint: held,
                                    candidates: nearby,
                                    airspaces: airspaces,
                                    activeHazards: hazards
                                )
                            }
                        },
                        pinnedLegDropPreview: pinnedLegDropPreview,
                        onRouteLegDragChanged: { hud in
                            routeLegDragHud = hud
                        },
                        onRouteLegDrop: { legIdx, loc, lat, lon, elev in
                            let wps = controller.flightPlanWaypoints
                            guard legIdx >= 0, legIdx + 1 < wps.count else { return }
                            let fromWp = wps[legIdx]
                            let toWp = wps[legIdx + 1]
                            let held = controller.makeHeldCoordinatePoint(
                                latitudeDeg: lat,
                                longitudeDeg: lon,
                                groundElevationMeters: elev
                            )
                            let nearby = controller.nearbyNavigationCandidates(
                                latitudeDeg: lat,
                                longitudeDeg: lon
                            )
                            mapHoldSelection = nil
                            withAnimation(.easeOut(duration: 0.14)) {
                                pinnedLegDropPreview = PadRubberBandPreview(
                                    legIndex: legIdx,
                                    fromWaypointId: fromWp.id,
                                    toWaypointId: toWp.id,
                                    routeRevision: controller.routeRevision,
                                    fromIdent: fromWp.ident,
                                    fromLatDeg: fromWp.latitudeDeg,
                                    fromLonDeg: fromWp.longitudeDeg,
                                    toIdent: toWp.ident,
                                    toLatDeg: toWp.latitudeDeg,
                                    toLonDeg: toWp.longitudeDeg,
                                    dragLatDeg: lat,
                                    dragLonDeg: lon,
                                    dragElevationM: elev,
                                    screenPoint: loc
                                )
                                legInsertSelection = LegInsertSelection(
                                    fromWaypointId: fromWp.id,
                                    toWaypointId: toWp.id,
                                    routeRevision: controller.routeRevision,
                                    fromIdent: fromWp.ident,
                                    toIdent: toWp.ident,
                                    screenPoint: loc,
                                    latitudeDeg: lat,
                                    longitudeDeg: lon,
                                    groundElevationMeters: elev,
                                    heldPoint: held,
                                    candidates: nearby
                                )
                            }
                        },
                        inspectedAirspaceOutlineGeoJson: highlightedAirspace?.outlineGeoJson,
                        onTapNavPoint: { pt in
                            inspectedHotspot = nil
                            inspectedAirspace = nil
                            selectedHoldAirspaceId = nil
                            keepAirspaceHighlightOnDismiss = false
                            highlightedAirspace = nil
                            mapHoldSelection = nil
                            legInsertSelection = nil
                            pinnedLegDropPreview = nil
                            withAnimation(.easeOut(duration: 0.14)) {
                                isLayersPanelExpanded = false
                                layersSubmenu = nil
                                inspectedWaypoint = pt
                            }
                        },
                        onTapHotspot: { icao, label, csText in
                            inspectedAirspace = nil
                            selectedHoldAirspaceId = nil
                            keepAirspaceHighlightOnDismiss = false
                            highlightedAirspace = nil
                            mapHoldSelection = nil
                            legInsertSelection = nil
                            pinnedLegDropPreview = nil
                            withAnimation(.easeOut(duration: 0.14)) {
                                isLayersPanelExpanded = false
                                layersSubmenu = nil
                                inspectedHotspot = (icao, label, csText)
                            }
                        },
                        onTapBriefingAirport: { airport in
                            inspectedAirspace = nil
                            selectedHoldAirspaceId = nil
                            keepAirspaceHighlightOnDismiss = false
                            highlightedAirspace = nil
                            openBriefingPanel(airport: airport)
                            // Select the badge's worst item: highlights it and animates the view
                            // there (SVS: turns the look; map: flies on the ground).
                            if let item = briefingBadgeItem(airport: airport) {
                                selectBriefingItem(item)
                            }
                        },
                        flyRequest: mapFlyRequest
                    )

                    if primaryMode == .map, let dragHud = routeLegDragHud {
                        routeLegDragHudPill(dragHud, viewportSize: fullGeo.size)
                            .allowsHitTesting(false)
                    }

                    if primaryMode == .map, let holdSel = mapHoldSelection {
                        PadMapHoldOverlay(
                            controller: controller,
                            selection: holdSel,
                            viewportSize: fullGeo.size,
                            onDismiss: {
                                withAnimation(.easeOut(duration: 0.14)) {
                                    mapHoldSelection = nil
                                    selectedHoldAirspaceId = nil
                                    if inspectedAirspace == nil && !keepAirspaceHighlightOnDismiss {
                                        highlightedAirspace = nil
                                    }
                                }
                            },
                            onInspectDetails: { pt in
                                inspectedWaypoint = pt
                            },
                            selectedAirspaceId: selectedHoldAirspaceId,
                            onSelectAirspace: { air in
                                selectedHoldAirspaceId = air?.id
                                keepAirspaceHighlightOnDismiss = false
                                highlightedAirspace = air
                            },
                            onInspectAirspace: { air in
                                selectedHoldAirspaceId = air.id
                                keepAirspaceHighlightOnDismiss = false
                                highlightedAirspace = air
                                mapHoldSelection = nil
                                inspectedAirspace = air
                            },
                            onFocus3D: { lat, lon in
                                followMode = .free
                                northLocked = false
                                mapFlyRequest = MapFlyRequest(
                                    id: (mapFlyRequest?.id ?? 0) &+ 1,
                                    latitude: lat,
                                    longitude: lon,
                                    zoom: 12.0,
                                    duration: 0.85,
                                    pitchDeg: 65.0,
                                    bearingDeg: orbit.bearingDeg
                                )
                            },
                            onBanner: { note in
                                showQuickBanner(note)
                            }
                        )
                    } else if primaryMode == .map, let legSel = legInsertSelection {
                        PadLegInsertOverlay(
                            controller: controller,
                            selection: legSel,
                            viewportSize: fullGeo.size,
                            onDismiss: {
                                withAnimation(.easeOut(duration: 0.14)) {
                                    legInsertSelection = nil
                                    pinnedLegDropPreview = nil
                                }
                            },
                            onInspectDetails: { pt in
                                inspectedWaypoint = pt
                            },
                            onBanner: { note in
                                showQuickBanner(note)
                            }
                        )
                    }

                    // Traffic & ownship symbology are drawn synchronously inside `MTKView` (`PadTrafficOverlayUIView`)
                    // on the exact Metal frame transaction so rapid tilt/2D-3D switching has zero temporal skew.

                    if isConformalHudVisible {
                        transparentConformalHudOverlay(fullScreenSize: fullGeo.size)
                            .allowsHitTesting(false)
                    }
                }
                .onAppear { viewportSizeBox.size = fullGeo.size }
                .onChange(of: fullGeo.size) { _, newSize in viewportSizeBox.size = newSize }
            }
            .ignoresSafeArea()

            // Right-side floating map circles (`Location`, `2D/3D`, `Compass`) or SVS perspective stack.
            // In `.compact`, these stack cleanly below Row 2 inside the unified top chrome so banners
            // never overlap the top-right Location button.
            if !layoutContext.isCompact {
                trailingMapOrSvsControls
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                    .padding(.top, layoutContext.topChromePadding + PadMetrics.buttonSize + 10)
                    .padding(.trailing, layoutContext.trailingChromePadding)
            }

            // Bottom-center: Collapsed EFB `FPL` & `Sokoly` GCS bar (+ optional briefing tour strip).
            // Vertical Profile now lives inside the Flight Plan sheet (`Route & NavLog | Profile`).
            VStack(spacing: 8) {
                if controller.isBriefingTourExpanded,
                   primaryMode == .map,
                   controller.primaryBody == .earth,
                   controller.activeBriefingTour != nil {
                    PadBriefingTourStrip(
                        controller: controller,
                        isAirborne: isOwnshipAirborne,
                        isMapMode: primaryMode == .map,
                        onFocusStop: { stop in
                            flyToBriefingTourStop(stop)
                        },
                        onOpenDetail: {
                            controller.isBriefingTourAutoPlaying = false
                            isBriefingStopDetailOpen = true
                        },
                        onOpenAssistant: {
                            controller.isBriefingTourAutoPlaying = false
                            isBriefingAssistantOpen = true
                        },
                        onOpenRawPanel: {
                            controller.isBriefingTourAutoPlaying = false
                            openBriefingPanel(airport: nil)
                        },
                        onCollapse: {
                            withAnimation(.easeOut(duration: 0.16)) {
                                controller.isBriefingTourExpanded = false
                            }
                        }
                    )
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                } else if let tour = controller.activeBriefingTour,
                          !tour.stops.isEmpty,
                          primaryMode == .map,
                          controller.primaryBody == .earth {
                    Button {
                        withAnimation(.easeOut(duration: 0.18)) {
                            controller.isBriefingTourExpanded = true
                        }
                        if let stop = controller.activeBriefingTourStop {
                            flyToBriefingTourStop(stop)
                        }
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: "point.topleft.down.curvedto.point.bottomright.up")
                                .font(.system(size: 11, weight: .bold))
                                .foregroundStyle(PadTheme.accent)
                            Text("Briefing Tour · \(controller.briefingTourStopIndex + 1)/\(tour.stops.count)")
                                .font(.system(size: 11, weight: .bold, design: .monospaced))
                                .foregroundStyle(.white)
                                .lineLimit(1)
                            Image(systemName: "chevron.up")
                                .font(.system(size: 10, weight: .bold))
                                .foregroundStyle(.secondary)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .padClearGlassCapsule()
                    }
                    .buttonStyle(.plain)
                }

                if shouldShowMissedApproachPill {
                    Button {
                        controller.activateMissedApproach()
                        showQuickBanner("Missed Approach Active")
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: "arrow.uturn.up")
                                .font(.system(size: 11, weight: .heavy))
                            Text("GA / Missed")
                                .font(.system(size: 11.5, weight: .heavy, design: .monospaced))
                                .lineLimit(1)
                        }
                        .foregroundStyle(PadTheme.background)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 7)
                        .background(PadTheme.caution, in: Capsule())
                        .shadow(color: PadTheme.caution.opacity(0.45), radius: 6)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Activate Missed Approach")
                }

                PadBottomFplGcsBar(
                    controller: controller,
                    primaryMode: $primaryMode,
                    orbit: $orbit,
                    isFplSheetPresented: $isFplSheetPresented,
                    isReceiverSheetPresented: $isReceiverSheetPresented,
                    onOpenBriefing: { openBriefingPanel(airport: nil) }
                )
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            .padding(.leading, layoutContext.leadingChromePadding)
            .padding(.trailing, layoutContext.bottomTrailingChromePadding)
            .padding(.bottom, layoutContext.bottomChromePadding)
            .opacity(isModalSheetPresented ? 0.0 : 1.0)
            .allowsHitTesting(!isModalSheetPresented)
            .animation(.easeOut(duration: 0.16), value: isModalSheetPresented)

            // Floating Briefing sidebar (non-compact); `.compact` uses a native `.sheet`.
            if isBriefingPanelOpen, !layoutContext.isCompact, let summary = briefingSummary, summary.state != .fetching {
                let statusBadges = controller.activeBriefing.map {
                    controller.briefingStatusBadges(for: $0.id.uuidString.lowercased())
                } ?? [:]
                PadBriefingPanel(
                    summary: summary,
                    filters: controller.briefingItemFilters,
                    filterCounts: briefingFilterCounts,
                    selectedItemId: controller.briefingSelectedItemId,
                    itemStatusBadges: statusBadges,
                    onToggleFilter: { controller.toggleBriefingItemFilter($0) },
                    onSoloFilter: { controller.soloBriefingItemFilter($0) },
                    focusGroupId: $briefingFocusGroupId,
                    onSelect: { item in selectBriefingItem(item) },
                    onOpenPdf: controller.activeBriefing?.pdfData == nil ? nil : { item in
                        briefingPdfRequest = BriefingPdfRequest(item: item)
                    },
                    isPdfLoading: controller.isFetchingBriefingPdf,
                    onClose: {
                        controller.selectBriefingItem(nil)
                        withAnimation(.easeOut(duration: 0.18)) { isBriefingPanelOpen = false }
                    },
                    isPresentedInSheet: false,
                    onRebrief: { rebriefCurrentRoute() },
                    onToggleMapOverlay: {
                        controller.setBriefingOverlayVisible(!controller.briefingOverlayVisible)
                    },
                    isMapOverlayVisible: controller.briefingOverlayVisible,
                    onStartTour: (controller.activeBriefingTour?.stops.isEmpty == false) ? {
                        startBriefingTourFromPanel()
                    } : nil,
                    onClearBriefing: {
                        controller.clearActiveBriefing()
                        withAnimation(.easeOut(duration: 0.18)) { isBriefingPanelOpen = false }
                        showQuickBanner("Briefing cleared")
                    }
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .padding(.top, layoutContext.topChromePadding + PadMetrics.buttonSize + 12)
                .padding(.bottom, layoutContext.bottomChromePadding + 74)
                .padding(.leading, layoutContext.leadingChromePadding)
                .padding(.trailing, layoutContext.trailingChromePadding)
                .transition(.move(edge: .leading).combined(with: .opacity))
            }

            // Floating Layers card (non-compact); `.compact` uses a native `.sheet`.
            if isLayersPanelExpanded && !layoutContext.isCompact {
                PadLayersPanelCard(
                    controller: controller,
                    layers: $layers,
                    activeSubmenu: $layersSubmenu,
                    effectiveZoom: effectiveZoom,
                    isPresentedInSheet: false,
                    onSelectPrimaryBody: selectPrimaryBodyFromLayers,
                    onOpenDownloads: {
                        isLayersPanelExpanded = false
                        layersSubmenu = nil
                        isDownloadsSheetPresented = true
                    },
                    onClose: {
                        isLayersPanelExpanded = false
                        layersSubmenu = nil
                    }
                )
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .padding(.top, layoutContext.topChromePadding + PadMetrics.buttonSize + 8)
                .padding(.leading, layoutContext.leadingChromePadding + layoutContext.topRowLeadingExtraPadding)
                .padding(.trailing, layoutContext.trailingChromePadding)
                .transition(.scale(scale: 0.92, anchor: .topLeading).combined(with: .opacity))
            }

            // Unified Top Chrome: Row 1 (`Layers` + `Search` + optional chip + `Map | SVS`)
            // and Row 2 (Briefing bar, pack invalidation, toasts, hotspot callout) cleanly stacked below Row 1.
            // In `.compact`, the trailing map/SVS controls flow directly beneath Row 2 so wide banners
            // never overlap the top-right Location circle.
            ZStack(alignment: .top) {
                VStack(spacing: 8) {
                    if hasTopSecondaryChrome {
                        topSecondaryChrome
                            .padding(.horizontal, layoutContext.isCompact ? 0 : (PadMetrics.buttonSize + 16))
                            .opacity((isMapSearchExpanded || (isLayersPanelExpanded && !layoutContext.isCompact)) ? 0.0 : 1.0)
                            .allowsHitTesting(!(isMapSearchExpanded || (isLayersPanelExpanded && !layoutContext.isCompact)))
                    }

                    if layoutContext.isCompact {
                        HStack {
                            Spacer(minLength: 0)
                            trailingMapOrSvsControls
                        }
                        .opacity(isMapSearchExpanded ? 0.0 : 1.0)
                        .allowsHitTesting(!isMapSearchExpanded)
                    }
                }
                .padding(.top, PadMetrics.buttonSize + 8)
                .padding(.leading, layoutContext.leadingChromePadding)
                .padding(.trailing, layoutContext.trailingChromePadding)

                topPrimaryRow
                    .padding(.leading, layoutContext.leadingChromePadding + layoutContext.topRowLeadingExtraPadding)
                    .padding(.trailing, layoutContext.trailingChromePadding)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .padding(.top, layoutContext.topChromePadding)
            .animation(.spring(response: 0.28, dampingFraction: 0.86), value: isMapSearchExpanded)
            .animation(.spring(response: 0.30, dampingFraction: 0.84), value: isLayersPanelExpanded)
        }
        .background {
            // Non-ignoring GeometryReader strictly for reading real reactive SwiftUI safeAreaInsets & window size.
            GeometryReader { safeProxy in
                Color.clear
                    .onAppear {
                        updateLayoutContext(safeSize: safeProxy.size, safeInsets: safeProxy.safeAreaInsets)
                    }
                    .onChange(of: safeProxy.size) { _, newSize in
                        updateLayoutContext(safeSize: newSize, safeInsets: safeProxy.safeAreaInsets)
                    }
                    .onChange(of: safeProxy.safeAreaInsets) { _, newInsets in
                        updateLayoutContext(safeSize: safeProxy.size, safeInsets: newInsets)
                    }
            }
        }
        .background {
            // Hardware keyboard shortcuts for route Undo / Redo (`Ctrl-Z` / `Cmd-Z` & `Ctrl-Shift-Z` / `Cmd-Shift-Z` / `Ctrl-Y`).
            Group {
                Button("") {
                    if controller.undoFlightPlanEdit() {
                        showQuickBanner("Undid route edit")
                    }
                }
                .keyboardShortcut("z", modifiers: .control)
                Button("") {
                    if controller.undoFlightPlanEdit() {
                        showQuickBanner("Undid route edit")
                    }
                }
                .keyboardShortcut("z", modifiers: .command)
                Button("") {
                    if controller.redoFlightPlanEdit() {
                        showQuickBanner("Redid route edit")
                    }
                }
                .keyboardShortcut("z", modifiers: [.control, .shift])
                Button("") {
                    if controller.redoFlightPlanEdit() {
                        showQuickBanner("Redid route edit")
                    }
                }
                .keyboardShortcut("z", modifiers: [.command, .shift])
                Button("") {
                    if controller.redoFlightPlanEdit() {
                        showQuickBanner("Redid route edit")
                    }
                }
                .keyboardShortcut("y", modifiers: .control)
                Button("") {
                    if primaryMode == .map {
                        withAnimation(.spring(response: 0.28, dampingFraction: 0.86)) {
                            isLayersPanelExpanded = false
                            isMapSearchExpanded.toggle()
                        }
                    }
                }
                .keyboardShortcut("k", modifiers: .command)
            }
            .frame(width: 0, height: 0)
            .opacity(0.0)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .overlay(alignment: .topLeading) {
            PadBriefingKeyboardResponderView(
                isActive: isBriefingTourKeyboardActive,
                onLeft: {
                    controller.isBriefingTourAutoPlaying = false
                    controller.advanceBriefingTour(delta: -1)
                    if let next = controller.activeBriefingTourStop {
                        flyToBriefingTourStop(next)
                    }
                },
                onRight: {
                    controller.isBriefingTourAutoPlaying = false
                    controller.advanceBriefingTour(delta: 1)
                    if let next = controller.activeBriefingTourStop {
                        flyToBriefingTourStop(next)
                    }
                },
                onUp: {
                    controller.isBriefingTourAutoPlaying = false
                    if (controller.activeBriefingTourStop?.itemIds.count ?? 0) > 1 {
                        controller.cycleBriefingSubItem(delta: -1)
                    }
                },
                onDown: {
                    controller.isBriefingTourAutoPlaying = false
                    if (controller.activeBriefingTourStop?.itemIds.count ?? 0) > 1 {
                        controller.cycleBriefingSubItem(delta: 1)
                    }
                },
                onReturn: {
                    controller.isBriefingTourAutoPlaying = false
                    isBriefingStopDetailOpen = true
                }
            )
            .frame(width: 1, height: 1)
            .opacity(0.001)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Coordinated Top Chrome (Row 1 + Row 2)

    @ViewBuilder
    private var topPrimaryRow: some View {
        let hideLayersForCompactSearch = layoutContext.isCompact && isMapSearchExpanded
        let hideModeSwitcherForSearch = isMapSearchExpanded
            && (layoutContext.isCompact || layoutContext.availableWidth < 720)
        let showChipsInPrimaryRow = layoutContext.tier == .regular && !isMapSearchExpanded

        HStack(alignment: .top, spacing: 8) {
            if !hideLayersForCompactSearch {
                PadLayersButton(
                    controller: controller,
                    layers: layers,
                    isExpanded: $isLayersPanelExpanded
                )
            }

            if primaryMode == .map {
                PadMapSearchBar(
                    controller: controller,
                    isExpanded: $isMapSearchExpanded,
                    viewportBbox: {
                        MaplibreMetalView.Coordinator.viewportBbox(
                            centerLatDeg: orbit.latitude,
                            centerLonDeg: orbit.longitude,
                            zoom: orbit.zoom,
                            pitchDeg: orbit.pitchDeg,
                            viewport: viewportSizeBox.size
                        )
                    },
                    onFocusPoint: { pt in
                        focusSearchNavigationPoint(pt)
                    },
                    onInspectAirspace: { air in
                        inspectSearchedAirspace(air)
                    },
                    onLoadRouteTokens: { tokens in
                        controller.setFlightPlanCodes(tokens)
                        showQuickBanner("Loaded route: \(tokens.joined(separator: " → "))")
                    },
                    onOpenAccount: {
                        NotificationCenter.default.post(name: .openBriefingCredentialPage, object: nil)
                    }
                )
            }

            if showChipsInPrimaryRow {
                if primaryMode == .map, let pinned = controller.pinnedMapPlate {
                    compactMapPlateChip(pinned)
                } else if primaryMode == .svs {
                    PadSvsStatusChips(
                        controller: controller,
                        isReceiverSheetPresented: $isReceiverSheetPresented,
                        onBanner: { showQuickBanner($0) }
                    )
                }
            }

            if !hideLayersForCompactSearch {
                Spacer(minLength: 4)
            }

            if !hideModeSwitcherForSearch {
                PadPrimaryModeSwitcher(
                    controller: controller,
                    primaryMode: $primaryMode,
                    svsLookOffset: $svsLookOffset,
                    northLocked: $northLocked,
                    orbit: $orbit,
                    liveOrientation: liveMapOrientation
                )
            }
        }
    }

    private var trailingMapOrSvsControls: some View {
        PadViewControlsCluster(
            controller: controller,
            primaryMode: $primaryMode,
            svsSubMode: $svsSubMode,
            svsLookOffset: $svsLookOffset,
            followMode: $followMode,
            preferredFollowOrientation: $preferredFollowOrientation,
            northLocked: $northLocked,
            orbit: $orbit,
            liveOrientation: liveMapOrientation,
            showHudOverlay: $showHudOverlay,
            layers: layers,
            effectiveZoom: effectiveZoom,
            includePrimaryModeSwitcher: false
        )
    }

    private var shouldShowBriefingResultBar: Bool {
        guard let summary = briefingSummary,
              controller.primaryBody == .earth,
              !controller.isBriefingBarDismissed,
              primaryMode != .svs,
              !isBriefingPanelOpen,
              !isMapSearchExpanded,
              !(isOwnshipAirborne && summary.state == .normal) else {
            return false
        }
        return true
    }

    private var shouldShowMissedApproachPill: Bool {
        guard isOwnshipAirborne else { return false }
        let wps = controller.flightPlanWaypoints
        let activeIdx = controller.flightPlanState.activeWaypointIndex
        let inMissed = wps.indices.contains(activeIdx) && wps[activeIdx].isMissedApproach
        guard !inMissed, wps.contains(where: { $0.isMissedApproach }) else { return false }
        if controller.flightPlanState.sequencingSuspended {
            return true
        }
        let primaryIndices = wps.indices.filter { !wps[$0].isMissedApproach }
        guard primaryIndices.count >= 2, let lastPrimaryIdx = primaryIndices.last else {
            return false
        }
        return activeIdx >= lastPrimaryIdx
    }

    private var hasTopSecondaryChrome: Bool {
        let hasNonRegularChip = layoutContext.tier != .regular
            && ((primaryMode == .map && controller.pinnedMapPlate != nil) || primaryMode == .svs)
        return hasNonRegularChip
            || controller.activeCockpitFplPrompt != nil
            || shouldShowBriefingResultBar
            || activePackInvalidationAlert != nil
            || bannerText != nil
            || inspectedHotspot != nil
    }

    @ViewBuilder
    private var topSecondaryChrome: some View {
        VStack(spacing: 6) {
            if layoutContext.tier != .regular {
                if primaryMode == .map, let pinned = controller.pinnedMapPlate {
                    compactMapPlateChip(pinned)
                } else if primaryMode == .svs {
                    PadSvsStatusChips(
                        controller: controller,
                        isReceiverSheetPresented: $isReceiverSheetPresented,
                        onBanner: { showQuickBanner($0) }
                    )
                }
            }
            if let prompt = controller.activeCockpitFplPrompt {
                cockpitFplPromptPill(prompt)
            }
            if shouldShowBriefingResultBar, let summary = briefingSummary {
                PadBriefingResultBar(
                    summary: summary,
                    isPdfLoading: controller.isFetchingBriefingPdf,
                    pdfError: controller.briefingPdfErrorMessage,
                    onRetryPdf: { controller.retryBriefingPdf() },
                    onOpen: { openBriefingPanel(airport: nil) },
                    onRebrief: { rebriefCurrentRoute() },
                    onToggleMapOverlay: {
                        controller.setBriefingOverlayVisible(!controller.briefingOverlayVisible)
                    },
                    isMapOverlayVisible: controller.briefingOverlayVisible,
                    onDismiss: {
                        withAnimation(.easeOut(duration: 0.16)) {
                            controller.isBriefingBarDismissed = true
                        }
                    }
                )
            }
            if let alert = activePackInvalidationAlert {
                packInvalidationPill(message: alert.message, isExpired: alert.isExpired)
            }
            if let banner = bannerText {
                statusToast(banner)
            }
            if let hs = inspectedHotspot {
                hotspotCalloutCard(icao: hs.icao, label: hs.label, csText: hs.csText)
            }
        }
        .frame(maxWidth: .infinity, alignment: .center)
    }

    private func updateLayoutContext(safeSize: CGSize, safeInsets: EdgeInsets) {
        let fullSize = CGSize(
            width: safeSize.width + safeInsets.leading + safeInsets.trailing,
            height: safeSize.height + safeInsets.top + safeInsets.bottom
        )
        guard fullSize.width > 0, fullSize.height > 0 else { return }
        let isWindowed = PadLayoutContext.detectWindowed(fullSize: fullSize)
        let next = PadLayoutContext(
            size: fullSize,
            safeAreaInsets: safeInsets,
            isWindowed: isWindowed
        ).quantized(step: 8)
        if next != layoutContext {
            layoutContext = next
        }
    }

    private func selectPrimaryBodyFromLayers(_ selectedBody: PrimaryCelestialBody) {
        controller.setPrimaryBody(selectedBody)
        primaryMode = .map
        followMode = .free
        northLocked = true
        layersSubmenu = nil
        switch selectedBody {
        case .earth:
            orbit = .wholeGlobeDefault
        case .moon:
            orbit = .lunarWholeGlobeDefault
        case .mars:
            orbit = .martianWholeGlobeDefault
        }
    }

    private var cockpitWithBriefingEvents: some View {
        coreCockpitBase
        .onChange(of: BriefingIntentCoordinator.shared.deliveryRevision) { _, _ in
            installPendingSiriBriefing()
        }
        .onReceive(Timer.publish(every: 60, on: .main, in: .common).autoconnect()) { now in
            if controller.activeBriefing != nil {
                briefingClock = now
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .openBriefingPanel)) { _ in
            openBriefingPanel(airport: nil)
        }
        .onReceive(NotificationCenter.default.publisher(for: .openBriefingPdfFirstItem)) { _ in
            let item = briefingSummary?.groups.first(where: { !$0.attention.isEmpty })?.attention.first
            if controller.activeBriefing?.pdfData != nil { briefingPdfRequest = BriefingPdfRequest(item: item) }
        }
        .onReceive(NotificationCenter.default.publisher(for: .selectFirstBriefingItem)) { _ in
            let listed = briefingSummary?.groups.first(where: { !$0.attention.isEmpty })?.attention ?? []
            // Prefer an item with a route passing, so a device check shows the passing segment too.
            if let item = listed.first(where: { $0.passing != nil }) ?? listed.first(where: { $0.hasLocation }) {
                selectBriefingItem(item)
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .openBriefingCredentialPage)) { _ in
            isAccountSheetPresented = true
        }
        .onReceive(NotificationCenter.default.publisher(for: .briefingSignInRequired)) { _ in
            if passkeyOnboardingPresentation == nil {
                isAccountSheetPresented = true
            }
        }
        .onAppear {
            // A briefing intent can launch the app before this view exists.
            installPendingSiriBriefing()
        }
        .task {
            controller.startFlightPlanBackgroundSyncIfNeeded()
            await attemptLaunchPasskeySignInIfNeeded()
        }
    }

    private var cockpitWithEvents: some View {
        cockpitWithBriefingEvents
        .onAppear {
            if let data = layers.toRustConfigJson(controller: controller) {
                controller.syncLayerConfigurationJson(data)
            }
            controller.setTfrOverlayVisible(layers.noticesTfrVisible)
            controller.setBriefingOverlayVisible(layers.briefingOverlayVisible)
        }
        .onChange(of: layers) { _, updated in
            if let data = updated.toRustConfigJson(controller: controller) {
                controller.syncLayerConfigurationJson(data)
            }
            if controller.tfrOverlayVisible != updated.noticesTfrVisible {
                controller.setTfrOverlayVisible(updated.noticesTfrVisible)
            }
            if controller.briefingOverlayVisible != updated.briefingOverlayVisible {
                controller.setBriefingOverlayVisible(updated.briefingOverlayVisible)
            }
        }
        .onChange(of: controller.tfrOverlayVisible) { _, visible in
            refreshGraphicTfrSelection()
            if layers.noticesTfrVisible != visible {
                layers.noticesTfrVisible = visible
            }
        }
        .onChange(of: controller.briefingOverlayVisible) { _, visible in
            if layers.briefingOverlayVisible != visible {
                layers.briefingOverlayVisible = visible
            }
        }
        .onChange(of: controller.briefingErrorMessage) { _, message in
            if let message, !message.isEmpty {
                showQuickBanner("Briefing failed · \(message)")
            }
        }
        .onChange(of: controller.lastAutoSyncedBannerGeneration) { _, _ in
            if let msg = controller.lastAutoSyncedBanner, !msg.isEmpty {
                showQuickBanner(msg)
            }
        }
        .onChange(of: isLayersPanelExpanded) { _, expanded in
            if expanded {
                if isMapSearchExpanded {
                    withAnimation(.spring(response: 0.25, dampingFraction: 0.88)) {
                        isMapSearchExpanded = false
                    }
                }
                if isBriefingPanelOpen {
                    withAnimation(.easeOut(duration: 0.16)) {
                        isBriefingPanelOpen = false
                    }
                }
            }
        }
        .onChange(of: isMapSearchExpanded) { _, expanded in
            if expanded && isLayersPanelExpanded {
                withAnimation(.easeOut(duration: 0.16)) {
                    isLayersPanelExpanded = false
                    layersSubmenu = nil
                }
            }
        }
        .onChange(of: controller.isBriefingTourExpanded) { _, expanded in
            if !expanded {
                controller.isBriefingTourAutoPlaying = false
            }
        }
        .onChange(of: controller.briefingTourStopIndex) { _, _ in
            guard controller.isBriefingTourExpanded,
                  let stop = controller.activeBriefingTourStop else { return }
            flyToBriefingTourStop(stop)
        }
        .onChange(of: isOwnshipAirborne) { _, airborne in
            if airborne {
                controller.isBriefingTourAutoPlaying = false
                controller.isBriefingTourSpeechEnabled = false
            }
        }
        .onChange(of: primaryMode) { _, mode in
            if mode != .map {
                controller.isBriefingTourAutoPlaying = false
                controller.isBriefingTourSpeechEnabled = false
            }
        }
    }

    @ViewBuilder
    private func withModalSheets<Content: View>(_ base: Content) -> some View {
        base
        .sheet(isPresented: compactLayersSheetBinding) {
            PadLayersPanelCard(
                controller: controller,
                layers: $layers,
                activeSubmenu: $layersSubmenu,
                effectiveZoom: effectiveZoom,
                isPresentedInSheet: true,
                onSelectPrimaryBody: selectPrimaryBodyFromLayers,
                onOpenDownloads: {
                    isLayersPanelExpanded = false
                    layersSubmenu = nil
                    isDownloadsSheetPresented = true
                },
                onClose: {
                    isLayersPanelExpanded = false
                    layersSubmenu = nil
                }
            )
            .presentationDetents([.medium, .large])
            .presentationDragIndicator(.visible)
            .presentationBackground(PadTheme.background.opacity(0.95))
            .preferredColorScheme(.dark)
        }
        .sheet(isPresented: compactBriefingSheetBinding) {
            if let summary = briefingSummary, summary.state != .fetching {
                let statusBadges = controller.activeBriefing.map {
                    controller.briefingStatusBadges(for: $0.id.uuidString.lowercased())
                } ?? [:]
                PadBriefingPanel(
                    summary: summary,
                    filters: controller.briefingItemFilters,
                    filterCounts: briefingFilterCounts,
                    selectedItemId: controller.briefingSelectedItemId,
                    itemStatusBadges: statusBadges,
                    onToggleFilter: { controller.toggleBriefingItemFilter($0) },
                    onSoloFilter: { controller.soloBriefingItemFilter($0) },
                    focusGroupId: $briefingFocusGroupId,
                    onSelect: { item in selectBriefingItem(item) },
                    onOpenPdf: controller.activeBriefing?.pdfData == nil ? nil : { item in
                        briefingPdfRequest = BriefingPdfRequest(item: item)
                    },
                    isPdfLoading: controller.isFetchingBriefingPdf,
                    onClose: {
                        controller.selectBriefingItem(nil)
                        isBriefingPanelOpen = false
                    },
                    isPresentedInSheet: true,
                    onRebrief: { rebriefCurrentRoute() },
                    onToggleMapOverlay: {
                        controller.setBriefingOverlayVisible(!controller.briefingOverlayVisible)
                    },
                    isMapOverlayVisible: controller.briefingOverlayVisible,
                    onStartTour: (controller.activeBriefingTour?.stops.isEmpty == false) ? {
                        startBriefingTourFromPanel()
                    } : nil,
                    onClearBriefing: {
                        controller.clearActiveBriefing()
                        isBriefingPanelOpen = false
                        showQuickBanner("Briefing cleared")
                    }
                )
                .presentationDetents([.medium, .large])
                .presentationDragIndicator(.visible)
                .presentationBackground(PadTheme.background.opacity(0.95))
                .preferredColorScheme(.dark)
            }
        }
        .sheet(isPresented: $isBriefingStopDetailOpen) {
            if let stop = controller.activeBriefingTourStop {
                PadBriefingStopDetailSheet(
                    controller: controller,
                    stop: stop,
                    initialItemId: controller.briefingSubSelectedItemId ?? controller.briefingSelectedItemId,
                    onFocusItemId: { itemId in
                        if let item = controller.activeBriefing?.attentionItems.first(where: { $0.id == itemId }) {
                            selectBriefingItem(item)
                        } else if let targetStop = controller.activeBriefingTour?.stops.first(where: { $0.itemIds.contains(itemId) }) {
                            flyToBriefingTourStop(targetStop)
                        }
                    },
                    onOpenPdf: controller.activeBriefing?.pdfData == nil ? nil : { item in
                        isBriefingStopDetailOpen = false
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) {
                            briefingPdfRequest = BriefingPdfRequest(item: item)
                        }
                    }
                )
                .presentationDetents([.medium, .large])
                .pageSheetSizingIfAvailable()
                .presentationDragIndicator(.visible)
            }
        }
        .sheet(isPresented: $isBriefingAssistantOpen) {
            PadBriefingAssistantSheet(
                controller: controller,
                onFocusItemId: { itemId in
                    if let item = controller.activeBriefing?.attentionItems.first(where: { $0.id == itemId }) {
                        selectBriefingItem(item)
                    } else if let stop = controller.activeBriefingTour?.stops.first(where: { $0.itemIds.contains(itemId) }) {
                        flyToBriefingTourStop(stop)
                    }
                }
            )
            .presentationDetents([.medium, .large])
            .pageSheetSizingIfAvailable()
            .presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $isFplSheetPresented, onDismiss: {
            fplInitialTab = .route
        }, content: fplSheetContent)
        .onChange(of: mapHoldSelection?.id) { oldId, newId in
            guard oldId != newId else { return }
            if newId == nil {
                selectedHoldAirspaceId = nil
                if inspectedAirspace == nil && !keepAirspaceHighlightOnDismiss {
                    highlightedAirspace = nil
                }
            } else {
                selectedHoldAirspaceId = nil
                keepAirspaceHighlightOnDismiss = false
                highlightedAirspace = nil
            }
        }
        .sheet(item: $inspectedAirspace, onDismiss: handleInspectedAirspaceDismiss, content: inspectedAirspaceSheetContent)
        .sheet(item: $inspectedWaypoint) { wpPoint in
            PadWaypointDetailsSheet(
                controller: controller,
                point: wpPoint,
                primaryMode: $primaryMode,
                orbit: $orbit,
                onInspectPlate: { req in
                    presentedPlateRequest = req
                },
                onPinnedPlateToMap: { pinned in
                    applyPinnedPlateSelection(pinned)
                },
                onBanner: { note in
                    showQuickBanner(note)
                }
            )
            .padInteractiveFplSheetPresentation()
            .pageSheetSizingIfAvailable()
        }
        .sheet(isPresented: $isReceiverSheetPresented) {
            PadReceiverAndDatumSheet(controller: controller)
                .presentationDetents([.medium, .large])
                .pageSheetSizingIfAvailable()
                .presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $isDownloadsSheetPresented) {
            PadDataDownloadsSheet(
                controller: controller,
                mapCenterLatitude: orbit.latitude,
                mapCenterLongitude: orbit.longitude
            )
            .presentationDetents([.large])
            .pageSheetSizingIfAvailable()
            .presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $isAccountSheetPresented) {
            PadBriefingCredentialSheet(controller: controller)
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
        }
        .background(
            Color.clear
                .sheet(item: $passkeyOnboardingPresentation) { pres in
                    PadPasskeyOnboardingSheet(
                        settings: pres.settings,
                        relyingPartyId: pres.relyingPartyId,
                        oidc: pres.oidc,
                        initialErrorMessage: pres.initialErrorMessage,
                        onSignedIn: {
                            controller.reloadUserFilingStore()
                        }
                    )
                    .presentationDetents([.large])
                    .presentationDragIndicator(.visible)
                }
        )
        .fullScreenCover(item: $briefingPdfRequest) { req in
            if let data = controller.activeBriefing?.pdfData {
                PadBriefingPdfViewer(pdfData: data, item: req.item) { briefingPdfRequest = nil }
            }
        }
        .fullScreenCover(item: $presentedPlateRequest) { req in
            PadProcedurePlateViewerSheet(
                controller: controller,
                request: req,
                onPinnedToMap: { pinned in
                    applyPinnedPlateSelection(pinned)
                }
            )
        }
        .alert(
            pendingVfrClosePrompt?.isSarOverdue == true ? "Close Overdue VFR Flight Plan?" : "Close VFR Flight Plan?",
            isPresented: Binding(
                get: { pendingVfrClosePrompt != nil },
                set: { presented in
                    if !presented { pendingVfrClosePrompt = nil }
                }
            ),
            presenting: pendingVfrClosePrompt
        ) { req in
            Button(req.suggestedAirport.map { "Close at \($0)" } ?? "Close VFR Plan", role: .destructive) {
                let prompt = req.prompt
                pendingVfrClosePrompt = nil
                Task { @MainActor in
                    await closeVfrPlan(planId: req.planId, suggestedAirport: req.suggestedAirport, prompt: prompt)
                }
            }
            Button("Open ICAO Form") {
                pendingVfrClosePrompt = nil
                openIcaoForm(planId: req.planId)
            }
            Button("Cancel", role: .cancel) {
                pendingVfrClosePrompt = nil
            }
        } message: { req in
            if let apt = req.suggestedAirport {
                Text("Report arrival for \(req.routeTitle) at \(apt) with Flight Service?")
            } else {
                Text("Close active VFR flight plan \(req.routeTitle) with Flight Service?")
            }
        }
    }

    // MARK: - Search Focus, Airspace Highlight & Route Leg Drag HUD

    @ViewBuilder
    private func fplSheetContent() -> some View {
        PadFplAndGcsSheet(
            controller: controller,
            primaryMode: $primaryMode,
            orbit: $orbit,
            initialDraftQuery: fplInitialQuery,
            initialTab: fplInitialTab,
            onBriefingLoaded: { bundle in
                showBriefingOnMap(bundle)
            },
            onInspectPlate: { req in
                isFplSheetPresented = false
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) {
                    presentedPlateRequest = req
                }
            },
            onPinnedPlateToMap: { pinned in
                applyPinnedPlateSelection(pinned)
            },
            onInspectWaypointDetails: { pt in
                inspectedWaypoint = pt
            },
            onFocusProfileFix: { fix, fixes in
                focusOrbitOnProfileFix(fix, fixes: fixes)
            }
        )
        .padInteractiveFplSheetPresentation()
        .pageSheetSizingIfAvailable()
    }

    private func refreshGraphicTfrSelection() {
        if let held = mapHoldSelection {
            mapHoldSelection?.airspaces = controller.airspacesAtPoint(
                latitudeDeg: held.latitudeDeg, longitudeDeg: held.longitudeDeg
            )
        }
        guard let selected = highlightedAirspace, selected.classCode == "TFR" else { return }
        let hits = mapHoldSelection?.airspaces ?? controller.airspacesAtPoint(
            latitudeDeg: selected.centerLat, longitudeDeg: selected.centerLon
        )
        let fresh = hits.first { $0.airspaceKey == selected.airspaceKey }
        highlightedAirspace = fresh
        if selectedHoldAirspaceId != nil { selectedHoldAirspaceId = fresh?.id }
        if inspectedAirspace?.classCode == "TFR" { inspectedAirspace = fresh }
        if fresh == nil { keepAirspaceHighlightOnDismiss = false }
    }

    private func handleInspectedAirspaceDismiss() {
        if !keepAirspaceHighlightOnDismiss {
            highlightedAirspace = nil
        }
        keepAirspaceHighlightOnDismiss = false
    }

    @ViewBuilder
    private func inspectedAirspaceSheetContent(_ air: InspectedAirspace) -> some View {
        PadAirspaceDetailSheet(
            airspace: air,
            onFocusOnMap: { focusedAir in
                keepAirspaceHighlightOnDismiss = true
                highlightedAirspace = focusedAir
                followMode = .free
                mapFlyRequest = MapFlyRequest(
                    id: (mapFlyRequest?.id ?? 0) &+ 1,
                    latitude: focusedAir.centerLat,
                    longitude: focusedAir.centerLon,
                    zoom: 9.8,
                    duration: 0.75,
                    pitchDeg: 0.0,
                    bearingDeg: orbit.bearingDeg
                )
            }
        )
        .padInteractiveFplSheetPresentation()
        .pageSheetSizingIfAvailable()
    }

    private func focusSearchNavigationPoint(_ pt: NavigationPoint) {
        followMode = .free
        northLocked = false
        let zoom = pt.kind == .airport ? 12.2 : (pt.kind == .coordinate ? 11.4 : 10.6)
        mapFlyRequest = MapFlyRequest(
            id: (mapFlyRequest?.id ?? 0) &+ 1,
            latitude: pt.latitudeDeg,
            longitude: pt.longitudeDeg,
            zoom: zoom,
            duration: 0.75,
            pitchDeg: 0.0,
            bearingDeg: orbit.bearingDeg
        )
        if pt.kind == .coordinate {
            let liveSize = viewportSizeBox.size
            let screenCenter = CGPoint(x: max(liveSize.width * 0.5, 240), y: max(liveSize.height * 0.5, 240))
            let nearby = controller.nearbyNavigationCandidates(latitudeDeg: pt.latitudeDeg, longitudeDeg: pt.longitudeDeg)
            let airspaces = controller.airspacesAtPoint(latitudeDeg: pt.latitudeDeg, longitudeDeg: pt.longitudeDeg)
            let hazards = activeBriefingHazardsNear(latitudeDeg: pt.latitudeDeg, longitudeDeg: pt.longitudeDeg)
            withAnimation(.easeOut(duration: 0.14)) {
                mapHoldSelection = MapHoldSelection(
                    screenPoint: screenCenter,
                    latitudeDeg: pt.latitudeDeg,
                    longitudeDeg: pt.longitudeDeg,
                    groundElevationMeters: pt.elevationDatumM,
                    heldPoint: pt,
                    candidates: nearby,
                    airspaces: airspaces,
                    activeHazards: hazards
                )
            }
        } else {
            inspectedWaypoint = pt
        }
    }

    private func inspectSearchedAirspace(_ air: InspectedAirspace) {
        followMode = .free
        keepAirspaceHighlightOnDismiss = false
        highlightedAirspace = air
        mapFlyRequest = MapFlyRequest(
            id: (mapFlyRequest?.id ?? 0) &+ 1,
            latitude: air.centerLat,
            longitude: air.centerLon,
            zoom: 9.8,
            duration: 0.75,
            pitchDeg: 0.0,
            bearingDeg: orbit.bearingDeg
        )
        inspectedAirspace = air
    }

    private func activeBriefingHazardsNear(latitudeDeg: Double, longitudeDeg: Double) -> [BriefingAttentionItem] {
        guard let items = controller.activeBriefing?.attentionItems else { return [] }
        let radiusM = max(controller.bodyParameters.renderRadiusMeters, 1_000.0)
        return items.filter { item in
            guard let iLat = item.latitudeDeg, let iLon = item.longitudeDeg else { return false }
            let distNm = RouteLegMetrics.between(
                lat1Deg: latitudeDeg, lon1Deg: longitudeDeg,
                lat2Deg: iLat, lon2Deg: iLon,
                radiusMeters: radiusM
            ).distanceNauticalMiles
            return distNm <= 20.0
        }
    }

    private func routeLegDragHudPill(_ hud: RouteLegDragHudState, viewportSize: CGSize) -> some View {
        let clampedX = min(max(hud.screenPoint.x, 110), max(viewportSize.width - 110, 110))
        let clampedY = max(hud.screenPoint.y - 54, 72)
        let deltaPrefix = hud.deltaNm >= 0 ? "+" : ""
        return VStack(spacing: 2) {
            HStack(spacing: 6) {
                Text("\(hud.fromIdent) → \(hud.toIdent)")
                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
                Text(String(format: "%@%.1f NM", deltaPrefix, hud.deltaNm))
                    .font(.system(size: 12, weight: .heavy, design: .monospaced))
                    .foregroundStyle(PadFplPalette.plannedRoute)
            }
            if let airTitle = hud.piercedAirspaceTitle {
                HStack(spacing: 4) {
                    Image(systemName: "bolt.shield.fill")
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(Color.orange)
                    Text(hud.piercedAirspaceAltSummary.map { "\(airTitle) (\($0))" } ?? airTitle)
                        .font(.system(size: 10, weight: .semibold, design: .monospaced))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 7)
        .padClearGlassCapsule(interactive: false)
        .position(x: clampedX, y: clampedY)
    }

    // MARK: - Vertical Profile Focus Navigation

    private func focusOrbitOnProfileFix(
        _ fix: VerticalProfileFixPoint,
        fixes: [VerticalProfileFixPoint]
    ) {
        followMode = .free
        northLocked = false
        var bearing = orbit.bearingDeg
        if let idx = fixes.firstIndex(where: { $0.id == fix.id }) {
            let nextIdx = idx + 1 < fixes.count ? idx + 1 : max(idx - 1, 0)
            if nextIdx != idx {
                let from = idx + 1 < fixes.count ? fix : fixes[nextIdx]
                let to = idx + 1 < fixes.count ? fixes[nextIdx] : fix
                bearing = RouteLegMetrics.between(
                    lat1Deg: from.latitudeDeg,
                    lon1Deg: from.longitudeDeg,
                    lat2Deg: to.latitudeDeg,
                    lon2Deg: to.longitudeDeg,
                    radiusMeters: controller.bodyParameters.renderRadiusMeters
                ).initialBearingTrueDeg
            }
        }
        withAnimation(.easeInOut(duration: 0.25)) {
            orbit = OrbitCameraState(
                latitude: fix.latitudeDeg,
                longitude: fix.longitudeDeg,
                zoom: 12.2,
                pitchDeg: 68.0,
                bearingDeg: bearing
            )
        }
    }

    // MARK: - Pure Transparent Dead-Center Conformal HUD Overlay (`IndicateAppleDisplay`)

    private func transparentConformalHudOverlay(fullScreenSize: CGSize) -> some View {
        let insetX = max(fullScreenSize.width * 0.05, 16.0)
        let insetY = max(fullScreenSize.height * 0.10, 24.0)
        let hudHeight = max(fullScreenSize.height - insetY * 2.0, 1.0)
        let sceneVFovRad = 62.0 * .pi / 180.0
        let hudVFovRad = 2.0 * atan(
            tan(sceneVFovRad * 0.5) * Double(hudHeight / max(fullScreenSize.height, 1.0))
        )

        return TransparentHudOverlay(display: controller.hudDisplay)
            .opacity(hudGlanceFadeOpacity)
            .onChange(of: isSvsGlanceHudActive) { _, _ in
                hudGlanceFadeOpacity = 0.22
                withAnimation(.easeOut(duration: 0.18)) {
                    hudGlanceFadeOpacity = 1.0
                }
            }
            .frame(
                width: max(fullScreenSize.width - insetX * 2.0, 1.0),
                height: hudHeight
            )
            .position(x: fullScreenSize.width * 0.5, y: fullScreenSize.height * 0.5)
            .onAppear {
                controller.setHudFieldOfView(radians: Float(hudVFovRad))
            }
            .onChange(of: hudVFovRad) { _, updated in
                controller.setHudFieldOfView(radians: Float(updated))
            }
    }

    private func packInvalidationPill(message: String, isExpired: Bool) -> some View {
        let tint: Color = isExpired ? PadTheme.warning : PadTheme.caution
        return HStack(spacing: 8) {
            Image(systemName: isExpired ? "xmark.octagon.fill" : "arrow.down.circle.fill")
                .foregroundStyle(tint)
            Text(message)
                .font(.system(size: 11, weight: .heavy, design: .monospaced))
                .foregroundStyle(tint)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
            Button {
                isDownloadsSheetPresented = true
            } label: {
                Text("Downloads")
                    .foregroundStyle(isExpired ? PadTheme.value : PadTheme.background)
                    .lineLimit(1)
            }
            .buttonStyle(.borderedProminent)
            .tint(tint)
            .controlSize(.mini)
            .font(.system(size: 10, weight: .bold, design: .monospaced))
            .fixedSize()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 7)
        .cockpitFloatingCapsule(borderTint: tint.opacity(0.75))
        .frame(maxWidth: max(240, layoutContext.availableWidth - 28))
    }

    private func compactMapPlateChip(_ pinned: PinnedMapPlate) -> some View {
        let titleMaxW: CGFloat = layoutContext.isCompact
            ? max(110, layoutContext.availableWidth - 130)
            : 196
        return HStack(spacing: 7) {
            Button {
                isPlateOptionsPopoverPresented.toggle()
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: "doc.richtext.fill")
                        .font(.system(size: 11.5, weight: .semibold))
                        .foregroundStyle(PadTheme.commanded)
                    Text("\(pinned.descriptor.airportIdent) · \(pinned.descriptor.title)")
                        .font(.system(size: 11, weight: .bold, design: .monospaced))
                        .foregroundStyle(PadTheme.value)
                        .lineLimit(1)
                        .frame(maxWidth: titleMaxW)
                    Image(systemName: "chevron.down")
                        .font(.system(size: 9, weight: .bold))
                        .foregroundStyle(PadTheme.label)
                }
                .padding(.vertical, 2)
            }
            .buttonStyle(.plain)
            .popover(isPresented: $isPlateOptionsPopoverPresented, arrowEdge: .top) {
                mapPlatePopoverContent(pinned)
                    .presentationCompactAdaptation(.popover)
            }

            Rectangle()
                .fill(PadTheme.separator)
                .frame(width: 1, height: 14)

            Button {
                isPlateOptionsPopoverPresented = false
                controller.clearPinnedMapPlate()
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 10.5, weight: .bold))
                    .foregroundStyle(PadTheme.label)
                    .frame(width: 20, height: 22)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Hide Plate")
        }
        .frame(height: PadMetrics.buttonSize)
        .padding(.horizontal, 11)
        .cockpitFloatingCapsule(borderTint: PadTheme.commanded.opacity(0.55))
    }

    private func mapPlatePopoverContent(_ pinned: PinnedMapPlate) -> some View {
        let pct = Int((controller.pinnedPlateOpacity * 100.0).rounded())
        let siblingPlates = controller.availablePlates(forAirport: pinned.descriptor.airportIdent)
            .filter(\.supportsMapOverlay)

        return VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Plate Transparency")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(PadTheme.label)
                Spacer()
                Text("\(pct)%")
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                    .foregroundStyle(PadTheme.value)
            }

            Slider(
                value: Binding(
                    get: { controller.pinnedPlateOpacity },
                    set: { controller.pinnedPlateOpacity = $0 }
                ),
                in: 0.25...1.0
            )
            .tint(PadTheme.commanded)

            Toggle(
                "Invert Plate Colors",
                isOn: Binding(
                    get: { controller.pinnedPlateInverted },
                    set: { controller.pinnedPlateInverted = $0 }
                )
            )
            .font(.system(size: 11.5, weight: .medium))
            .foregroundStyle(PadTheme.value)
            .tint(PadTheme.commanded)
            .controlSize(.small)

            HStack(spacing: 8) {
                Button {
                    isPlateOptionsPopoverPresented = false
                    presentedPlateRequest = PresentedPlateRequest(
                        descriptor: pinned.descriptor,
                        procedure: pinned.procedure,
                        runwayTransitionIdent: pinned.runwayTransitionIdent,
                        enrouteOrFeederTransitionIdent: pinned.enrouteOrFeederTransitionIdent
                    )
                } label: {
                    Label("View Fullscreen", systemImage: "arrow.up.left.and.arrow.down.right")
                        .font(.system(size: 11, weight: .bold))
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .tint(PadTheme.commanded)
                .controlSize(.small)

                Button {
                    isPlateOptionsPopoverPresented = false
                    controller.clearPinnedMapPlate()
                } label: {
                    Text("Hide Plate")
                        .font(.system(size: 11, weight: .bold))
                }
                .buttonStyle(.bordered)
                .tint(PadTheme.label)
                .controlSize(.small)
            }

            if siblingPlates.count > 1 {
                Divider().overlay(PadTheme.separator)

                Text("\(pinned.descriptor.airportIdent) Plates on Map")
                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                    .foregroundStyle(PadTheme.label)

                ScrollView {
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(siblingPlates) { cand in
                            let isCurrent = (cand.id == pinned.descriptor.id)
                            Button {
                                if let nextPinned = controller.pinPlateToMap(cand) {
                                    applyPinnedPlateSelection(nextPinned)
                                } else {
                                    isPlateOptionsPopoverPresented = false
                                    showQuickBanner(controller.lastPlatePinError ?? "Unable to georeference \(cand.airportIdent) \(cand.title)")
                                }
                            } label: {
                                HStack(spacing: 6) {
                                    Image(systemName: isCurrent ? "checkmark.circle.fill" : "circle")
                                        .font(.system(size: 11))
                                        .foregroundStyle(isCurrent ? PadTheme.commanded : PadTheme.label)
                                    Text(cand.title)
                                        .font(.system(size: 11, weight: isCurrent ? .bold : .medium, design: .monospaced))
                                        .foregroundStyle(isCurrent ? PadTheme.commanded : PadTheme.value)
                                        .lineLimit(1)
                                    Spacer(minLength: 0)
                                }
                                .padding(.vertical, 4)
                                .padding(.horizontal, 6)
                                .background(isCurrent ? PadTheme.commanded.opacity(0.14) : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .frame(maxHeight: 150)
            }
        }
        .padding(12)
        .frame(width: 280)
        .background(PadTheme.surface)
        .preferredColorScheme(.dark)
    }

    private func applyPinnedPlateSelection(_ pinned: PinnedMapPlate) {
        isPlateOptionsPopoverPresented = false
        inspectedWaypoint = nil
        presentedPlateRequest = nil
        isFplSheetPresented = false
        followMode = .free
        primaryMode = .map
        orbit = OrbitCameraState(
            latitude: pinned.centerLatitudeDeg,
            longitude: pinned.centerLongitudeDeg,
            zoom: pinned.descriptor.kind == .airportDiagram ? 13.8 : 10.6,
            pitchDeg: 0.0,
            bearingDeg: 0.0
        )
        showQuickBanner("Pinned \(pinned.descriptor.airportIdent) · \(pinned.descriptor.title)")
    }

    /// Puts a briefing delivered by Siri / Shortcuts on the map and flies to its first located item
    /// (design-briefing-map §4.5).
    private func installPendingSiriBriefing() {
        guard let bundle = BriefingIntentCoordinator.shared.consumePendingBundle() else { return }
        controller.applyExternalBriefing(bundle)
        showBriefingOnMap(bundle)
    }

    /// Announces a briefing that is already installed on the controller and, on ground + Map mode,
    /// smoothly 3D-flies to the first guided tour stop and opens the bottom tour strip.
    private func showBriefingOnMap(_ bundle: LeidosBriefingBundle) {
        let located = bundle.attentionItems.filter { $0.hasLocation }
        showQuickBanner("Briefing on map · \(bundle.attentionItems.count) items")
        // design-briefing-map §6.3 / §5.3: never pull the pilot out of the view they are using.
        // In SVS the briefing only updates the overlay; in flight the map keeps following ownship.
        guard controller.primaryBody == .earth,
              primaryMode == .map,
              !isOwnshipAirborne else {
            return
        }
        if let firstStop = controller.activeBriefingTour?.stops.first {
            controller.isBriefingTourExpanded = true
            flyToBriefingTourStop(firstStop)
            return
        }
        guard let first = located.first,
              let lat = first.latitudeDeg,
              let lon = first.longitudeDeg else { return }
        followMode = .free
        mapFlyRequest = MapFlyRequest(
            id: (mapFlyRequest?.id ?? 0) &+ 1,
            latitude: lat,
            longitude: lon,
            zoom: 8.8,
            duration: 1.0,
            pitchDeg: 32.0,
            bearingDeg: 0.0
        )
    }

    /// Smoothly frames `stop` on Map (bounds + North-Up for weather/TFR/UAS overviews, or 3D runway close-up).
    private func flyToBriefingTourStop(_ stop: BriefingTourStop) {
        if primaryMode == .svs {
            if let firstId = stop.itemIds.first,
               let item = controller.activeBriefing?.attentionItems.first(where: { $0.id == firstId }) {
                turnSvsView(toward: item)
            }
            return
        }
        guard controller.primaryBody == .earth,
              primaryMode == .map,
              !isOwnshipAirborne else {
            return
        }

        let lat: Double
        let lon: Double
        let boundsZoom: Double?
        if let b = stop.focusBounds, b.count == 4 {
            let minLat = b[0]
            let minLon = b[1]
            let maxLat = b[2]
            let maxLon = b[3]
            lat = 0.5 * (minLat + maxLat)
            lon = 0.5 * (minLon + maxLon)
            let latSpan = max(maxLat - minLat, 0.04)
            let lonSpan = max(maxLon - minLon, 0.04) * max(cos(lat * .pi / 180.0), 0.25)
            let spanDeg = max(latSpan, lonSpan)
            boundsZoom = max(min(log2(150.0 / spanDeg), 12.2), 5.6)
        } else if let sLat = stop.focusLatitudeDeg, let sLon = stop.focusLongitudeDeg {
            lat = sLat
            lon = sLon
            boundsZoom = nil
        } else {
            return
        }

        followMode = .free
        let bearing = stop.forceNorthUp ? 0.0 : (stop.preferredBearingDeg ?? 0.0)
        let (zoom, pitch): (Double, Double) = switch stop.cameraPreset {
        case .runwayDetail:
            (14.5, stop.forceNorthUp ? 0.0 : 52.0)
        case .corridor3D:
            (boundsZoom ?? 10.5, stop.forceNorthUp ? 0.0 : 42.0)
        case .airspaceOverview:
            (boundsZoom ?? max(min(10.8 - log2(max(stop.focusRadiusNm ?? 5.0, 1.5)), 11.2), 7.2), 0.0)
        case .weatherWide:
            (boundsZoom ?? 7.4, 0.0)
        }
        mapFlyRequest = MapFlyRequest(
            id: (mapFlyRequest?.id ?? 0) &+ 1,
            latitude: lat,
            longitude: lon,
            zoom: zoom,
            duration: 0.95,
            pitchDeg: pitch,
            bearingDeg: bearing
        )
    }

    /// Result-bar / panel model for the active briefing; nil when there is nothing to show.
    private var briefingSummary: BriefingSummary? {
        if controller.isFetchingBriefing { return .fetching() }
        if let bundle = controller.activeBriefing {
            let ends: (String, String)? = if let first = controller.flightPlanWaypoints.first,
                                             let last = controller.flightPlanWaypoints.last,
                                             controller.flightPlanWaypoints.count >= 2 {
                (first.ident, last.ident)
            } else {
                nil
            }
            // `briefingClock` ticks once a minute so the stale state appears without other changes.
            return BriefingSummary(
                bundle: bundle, now: max(briefingClock, Date()), currentRoute: ends,
                itemFilters: controller.briefingItemFilters
            )
        }
        if let error = controller.briefingErrorMessage { return .failed(error) }
        return nil
    }

    /// Items per filter chip, over the whole briefing (info items included, like the panel).
    private var briefingFilterCounts: [BriefingItemFilter: Int] {
        var counts: [BriefingItemFilter: Int] = [:]
        for item in controller.activeBriefing?.attentionItems ?? [] {
            counts[BriefingItemFilter.of(item), default: 0] += 1
        }
        return counts
    }

    private func openBriefingPanel(airport: String?) {
        if let airport, let bundle = controller.activeBriefing {
            briefingFocusGroupId = BriefingSummary(bundle: bundle, now: Date(), currentRoute: nil).groupId(forAirport: airport)
        }
        withAnimation(.easeOut(duration: 0.18)) {
            isLayersPanelExpanded = false
            layersSubmenu = nil
            isBriefingPanelOpen = true
        }
    }

    private func rebriefCurrentRoute() {
        Task { @MainActor in
            if let bundle = await controller.requestCurrentRouteBriefing() {
                showBriefingOnMap(bundle)
            }
        }
    }

    private func startBriefingTourFromPanel() {
        guard let firstStop = controller.activeBriefingTour?.stops.first else { return }
        withAnimation(.easeOut(duration: 0.18)) {
            isBriefingPanelOpen = false
            controller.isBriefingTourExpanded = true
        }
        controller.selectBriefingTourStop(index: 0)
        flyToBriefingTourStop(firstStop)
    }

    @ViewBuilder
    private func cockpitFplPromptPill(_ prompt: CockpitFplPhasePrompt) -> some View {
        let style = cockpitPromptStyle(for: prompt)
        HStack(spacing: 8) {
            Image(systemName: style.icon)
                .font(.system(size: 12, weight: .bold))
                .foregroundStyle(style.tint)
                .fixedSize()
            Text(style.title)
                .font(.system(size: 11, weight: .heavy, design: .monospaced))
                .foregroundStyle(style.isHighAlert ? Color.white : style.tint)
                .lineLimit(1)
                .fixedSize()
            if !style.detail.isEmpty {
                Text(style.detail)
                    .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                    .foregroundStyle(style.isHighAlert ? Color.white.opacity(0.92) : PadTheme.value)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            Button {
                handleCockpitPromptAction(prompt)
            } label: {
                Text(style.actionTitle)
                    .font(.system(size: 10.5, weight: .heavy, design: .monospaced))
                    .foregroundStyle(style.isHighAlert ? Color.red : PadTheme.background)
                    .lineLimit(1)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 4)
                    .background(style.isHighAlert ? Color.white : style.tint, in: Capsule())
                    .fixedSize()
            }
            .buttonStyle(.plain)
            Button {
                withAnimation(.easeOut(duration: 0.14)) {
                    controller.dismissCockpitFplPrompt(prompt)
                }
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(style.isHighAlert ? Color.white.opacity(0.85) : PadTheme.label)
                    .frame(width: 20, height: 20)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Dismiss prompt")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6.5)
        .background {
            if style.isHighAlert {
                Capsule()
                    .fill(Color.red.opacity(0.94))
                    .overlay(Capsule().strokeBorder(Color.white.opacity(0.35), lineWidth: 1))
                    .shadow(color: Color.red.opacity(0.45), radius: 8)
            } else {
                Color.clear
            }
        }
        .modifier(OptionalFloatingCapsuleModifier(enabled: !style.isHighAlert, borderTint: style.tint.opacity(0.85)))
        .frame(maxWidth: max(240, layoutContext.availableWidth - 28))
    }

    private func cockpitPromptStyle(for prompt: CockpitFplPhasePrompt) -> (
        icon: String,
        title: String,
        detail: String,
        actionTitle: String,
        tint: Color,
        isHighAlert: Bool
    ) {
        switch prompt {
        case let .sarOverdue(_, routeTitle, suggestedAirport):
            let apt = suggestedAirport.map { " · \($0)" } ?? ""
            return (
                "exclamationmark.triangle.fill",
                "SAR ACTIVE — VFR OVERDUE",
                "\(routeTitle)\(apt)",
                "Close",
                PadTheme.warning,
                true
            )
        case let .activateVfrOnTakeoff(_, routeTitle):
            return (
                "airplane.departure",
                "VFR PROPOSED",
                routeTitle,
                "Activate VFR",
                PadTheme.active,
                false
            )
        case let .closeVfrOnLanding(_, routeTitle, suggestedAirport):
            let apt = suggestedAirport.map { " · \($0)" } ?? ""
            return (
                "airplane.arrival",
                "VFR OPEN",
                "\(routeTitle)\(apt)",
                "Close VFR",
                PadTheme.caution,
                false
            )
        case let .atcAmendmentReceived(_, label, diffSummary):
            let detail = diffSummary.isEmpty ? label : diffSummary.joined(separator: " · ")
            return (
                "arrow.triangle.branch",
                "ATC AMEND",
                detail,
                "Review",
                PadTheme.caution,
                false
            )
        case let .unfiledLocalChanges(_, canAmendRemotely, diffSummary):
            let detail = diffSummary.isEmpty ? "Local route edits" : diffSummary.joined(separator: " · ")
            return (
                "pencil.and.outline",
                "MODIFIED",
                detail,
                canAmendRemotely ? "Amend FSS" : "Review",
                PadTheme.caution,
                false
            )
        case let .sendRouteToPanel(routeSummary):
            return (
                "antenna.radiowaves.left.and.right",
                "Panel Sync",
                routeSummary,
                "Send",
                PadTheme.commanded,
                false
            )
        }
    }

    private func handleCockpitPromptAction(_ prompt: CockpitFplPhasePrompt) {
        switch prompt {
        case let .sarOverdue(planId, routeTitle, suggestedAirport):
            pendingVfrClosePrompt = PendingVfrClosePrompt(
                planId: planId,
                routeTitle: routeTitle,
                suggestedAirport: suggestedAirport,
                isSarOverdue: true,
                prompt: prompt
            )
        case let .activateVfrOnTakeoff(planId, _):
            Task { @MainActor in
                await activateVfrPlan(planId: planId, prompt: prompt)
            }
        case let .closeVfrOnLanding(planId, routeTitle, suggestedAirport):
            pendingVfrClosePrompt = PendingVfrClosePrompt(
                planId: planId,
                routeTitle: routeTitle,
                suggestedAirport: suggestedAirport,
                isSarOverdue: false,
                prompt: prompt
            )
        case let .atcAmendmentReceived(planId, _, _):
            openStandbyReview(planId: planId)
        case let .unfiledLocalChanges(planId, _, _):
            openIcaoForm(planId: planId)
        case let .sendRouteToPanel(routeSummary):
            _ = controller.sendPlanToPanel()
            showQuickBanner("Sent \(routeSummary) to panel")
            controller.dismissCockpitFplPrompt(prompt)
        }
    }

    private func findFlightPlanRecord(id planId: String) -> FlightPlanRecord? {
        controller.flightPlanRecords.first(where: { $0.id == planId })
            ?? (controller.activeFlightPlanRecord?.id == planId ? controller.activeFlightPlanRecord : nil)
    }

    private func openIcaoForm(planId: String) {
        if let rec = findFlightPlanRecord(id: planId) {
            controller.activateFlightPlanRecord(rec)
        }
        fplInitialTab = .icaoForm
        isFplSheetPresented = true
    }

    private func openStandbyReview(planId: String) {
        if let rec = findFlightPlanRecord(id: planId) {
            controller.activateFlightPlanRecord(rec)
        }
        controller.activeFplEditingSlot = .standby
        controller.showStandbyOnMap = true
        fplInitialTab = .route
        isFplSheetPresented = true
    }

    private func activateVfrPlan(planId: String, prompt: CockpitFplPhasePrompt) async {
        guard let rec = findFlightPlanRecord(id: planId) else {
            openIcaoForm(planId: planId)
            return
        }
        do {
            let nowUnix = Int64(Date().timeIntervalSince1970)
            _ = try await controller.applyFlightPlanLifecycle(
                record: rec,
                action: .activate(departureUtcUnix: nowUnix),
                nowUnix: nowUnix
            )
            controller.dismissCockpitFplPrompt(prompt)
            showQuickBanner("VFR flight plan activated")
        } catch {
            openIcaoForm(planId: planId)
        }
    }

    private func closeVfrPlan(
        planId: String,
        suggestedAirport: String?,
        prompt: CockpitFplPhasePrompt
    ) async {
        guard let rec = findFlightPlanRecord(id: planId) else {
            openIcaoForm(planId: planId)
            return
        }
        do {
            let nowUnix = Int64(Date().timeIntervalSince1970)
            _ = try await controller.applyFlightPlanLifecycle(
                record: rec,
                action: .close(arrivalLocation: suggestedAirport),
                nowUnix: nowUnix
            )
            controller.dismissCockpitFplPrompt(prompt)
            let suffix = suggestedAirport.map { " at \($0)" } ?? ""
            showQuickBanner("VFR flight plan closed\(suffix)")
        } catch {
            openIcaoForm(planId: planId)
        }
    }

    /// §5.3: highlight the item on the map; on the ground also fly there (a smooth camera flight),
    /// in flight never move the map away from ownship.
    private func selectBriefingItem(_ item: BriefingAttentionItem) {
        controller.selectBriefingItem(item.id)
        if primaryMode == .svs {
            turnSvsView(toward: item)
            return
        }
        guard primaryMode == .map, !isOwnshipAirborne,
              let lat = item.latitudeDeg, let lon = item.longitudeDeg else { return }
        followMode = .free
        let zoom = item.geometry?.closedPolygonRingLonLat() != nil ? max(min(orbit.zoom, 10.5), 9.0) : max(orbit.zoom, 10.5)
        mapFlyRequest = MapFlyRequest(id: (mapFlyRequest?.id ?? 0) &+ 1, latitude: lat, longitude: lon, zoom: zoom)
    }

    /// The item an airport badge stands for (its worst NOTAM).
    private func briefingBadgeItem(airport: String) -> BriefingAttentionItem? {
        guard let bundle = controller.activeBriefing else { return nil }
        let key = BriefingGeoJsonBuilder.airportKey(airport)
        let badge = BriefingGeoJsonBuilder.airportBadges(
            items: bundle.attentionItems,
            visibleGroups: controller.briefingVisibleCategories,
            itemFilters: controller.briefingItemFilters
        ).first { BriefingGeoJsonBuilder.airportKey($0.airport) == key }
        return badge.flatMap { b in bundle.attentionItems.first { $0.id == b.itemId } }
    }

    /// SVS never switches to the 2D map (§6.3): turn the view toward the item instead. The camera
    /// spring animates the turn. In flight this only turns the pilot's look, the aircraft view stays.
    private func turnSvsView(toward item: BriefingAttentionItem) {
        guard let vp = controller.svsViewpoint,
              let lat = item.latitudeDeg, let lon = item.longitudeDeg else { return }
        let p1 = vp.latitudeDeg * .pi / 180, p2 = lat * .pi / 180
        let dl = (lon - vp.longitudeDeg) * .pi / 180
        let bearing = atan2(sin(dl) * cos(p2), cos(p1) * sin(p2) - sin(p1) * cos(p2) * cos(dl)) * 180 / .pi
        var yaw = bearing - vp.headingDeg
        yaw = (yaw + 540).truncatingRemainder(dividingBy: 360) - 180
        let distM = max(hypot((lat - vp.latitudeDeg) * 111_320, (lon - vp.longitudeDeg) * 111_320 * cos(p1)), 50)
        // Look down toward the item from a few hundred metres up; never more than 30° down.
        let pitch = -min(atan2(300, distM) * 180 / .pi, 30)
        svsLookOffset.look(yawDeg: yaw, pitchDeg: pitch)
    }

    /// Ownship is flying (valid GNSS ground vector above taxi speed). In flight a briefing must not
    /// take the map away from ownship (design-briefing-map §5.3).
    private var isOwnshipAirborne: Bool {
        controller.isOwnshipAirborne
    }

    private func showQuickBanner(_ message: String) {
        bannerText = message
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 4_500_000_000)
            if bannerText == message {
                bannerText = nil
            }
        }
    }

    @ViewBuilder
    private func hotspotCalloutCard(icao: String, label: String, csText: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("\(icao.isEmpty ? "APT" : icao) · \(label)")
                    .font(.system(size: 13, weight: .bold))
                    .foregroundStyle(Color.orange)
                Spacer()
                Button {
                    inspectedHotspot = nil
                } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.secondary)
                }
            }
            Text(csText.isEmpty ? "FAA Surface Hot Spot" : csText)
                .font(.system(size: 12))
                .foregroundStyle(.primary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(12)
        .frame(maxWidth: min(420, max(240, layoutContext.availableWidth - 28)))
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 12))
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(Color.orange.opacity(0.65), lineWidth: 1.2))
        .shadow(radius: 8)
    }

    private func statusToast(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "waveform.path.ecg")
                .foregroundStyle(PadTheme.active)
            Text(message)
                .font(.caption.monospaced().weight(.semibold))
                .foregroundStyle(PadTheme.value)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
            Button {
                bannerText = nil
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .foregroundStyle(PadTheme.label)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .cockpitFloatingCapsule()
        .frame(maxWidth: max(240, layoutContext.availableWidth - 28))
    }

    private func attemptLaunchPasskeySignInIfNeeded() async {
        guard !hasCheckedLaunchSignIn else { return }
        hasCheckedLaunchSignIn = true
        let store = BriefingSettingsStore()
        guard let settings = store.oidcSettings() else { return }
        await OidcSignOutService().retryPendingRevocation(for: settings)
        try? await Task.sleep(for: .milliseconds(350))
        guard !isModalSheetPresented, let oidc = store.oidcSession else { return }
        let relyingPartyId = store.oidcRelyingPartyId()
        let outcome = await launchAuthCoordinator.attemptLaunchSignIn(
            settings: settings,
            relyingPartyId: relyingPartyId,
            into: oidc
        )
        guard !isModalSheetPresented else { return }
        switch outcome {
        case .signedIn:
            controller.reloadUserFilingStore()
        case let .showSignInScreen(initialError, _):
            passkeyOnboardingPresentation = PasskeyOnboardingPresentation(
                settings: settings,
                relyingPartyId: relyingPartyId,
                oidc: oidc,
                initialErrorMessage: initialError
            )
        }
    }
}

/// Non-reactive box for live full-screen canvas dimensions read on demand by search bbox / focus
/// without invalidating `PadCockpitView.body` on every pixel during interactive window resize.
private final class PadViewportSizeBox {
    var size: CGSize = CGSize(width: 1194, height: 834)
}

private struct OptionalFloatingCapsuleModifier: ViewModifier {
    let enabled: Bool
    let borderTint: Color

    func body(content: Content) -> some View {
        if enabled {
            content.cockpitFloatingCapsule(borderTint: borderTint)
        } else {
            content
        }
    }
}

private struct PendingVfrClosePrompt: Identifiable {
    let id = UUID()
    let planId: String
    let routeTitle: String
    let suggestedAirport: String?
    let isSarOverdue: Bool
    let prompt: CockpitFplPhasePrompt
}

private struct PasskeyOnboardingPresentation: Identifiable {
    let id = UUID()
    let settings: OidcSettings
    let relyingPartyId: String?
    let oidc: OidcSession
    let initialErrorMessage: String?
}

private extension View {
    @ViewBuilder
    func pageSheetSizingIfAvailable() -> some View {
        if #available(iOS 18.0, *) {
            self.presentationSizing(.page)
        } else {
            self
        }
    }
}

/// Which item the briefing PDF viewer should open at (nil = start).
struct BriefingPdfRequest: Identifiable {
    let id = UUID()
    let item: BriefingAttentionItem?
}

/// Isolated SVS sensor & viewpoint chips so `panelStatus` and `svsViewpoint` updates never
/// invalidate root `PadCockpitView.body`.
private struct PadSvsStatusChips: View {
    let controller: FlightDeckController
    @Binding var isReceiverSheetPresented: Bool
    let onBanner: (String) -> Void

    var body: some View {
        // The viewpoint chip goes under the sensor chip: next to it, the centered
        // data-pack banner covers it.
        VStack(alignment: .leading, spacing: 6) {
            compactSvsSensorChip
            if let label = controller.svsViewpoint?.fallbackLabel {
                svsViewpointChip(label)
            }
        }
    }

    private var compactSvsSensorChip: some View {
        let st = controller.panelStatus
        let isImuOrLive = st.imuActive
            || controller.sourceMode == .connextLiveTcp
            || controller.sourceMode == .gdl90LiveUdp
            || controller.attitudeFusionMode != .autoPanelThenImu

        return HStack(spacing: 7) {
            Button {
                isReceiverSheetPresented = true
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: st.imuActive ? "gyroscope" : "dot.radiowaves.left.and.right")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(isImuOrLive ? PadTheme.active : PadTheme.commanded)
                    Text(st.svsSensorBadgeText)
                        .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                        .foregroundStyle(PadTheme.value)
                        .lineLimit(1)
                }
                .padding(.vertical, 2)
            }
            .buttonStyle(.plain)

            if isImuOrLive {
                Rectangle()
                    .fill(PadTheme.separator)
                    .frame(width: 1, height: 14)

                Button {
                    if controller.cageAttitudeZero() {
                        onBanner("Caged 0° Pitch & Roll · \(controller.panelStatus.svsSensorBadgeText)")
                    }
                } label: {
                    Text("Cage 0°")
                        .font(.system(size: 10, weight: .heavy, design: .monospaced))
                        .foregroundStyle(PadTheme.commanded)
                        .lineLimit(1)
                        .fixedSize(horizontal: true, vertical: false)
                }
                .buttonStyle(.plain)
            }
        }
        .frame(height: PadMetrics.buttonSize)
        .padding(.horizontal, 11)
        .cockpitFloatingCapsule(borderTint: (isImuOrLive ? PadTheme.active : PadTheme.separator).opacity(0.55))
    }

    /// Without a GNSS fix the SVS still renders (from the last position or the map center);
    /// this says so, so a pilot never mistakes it for the aircraft's view.
    private func svsViewpointChip(_ label: String) -> some View {
        HStack(spacing: 5) {
            Image(systemName: "location.slash")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(PadTheme.caution)
            Text(label)
                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                .foregroundStyle(PadTheme.value)
                .lineLimit(1)
        }
        .frame(height: PadMetrics.buttonSize)
        .padding(.horizontal, 11)
        .cockpitFloatingCapsule(borderTint: PadTheme.caution.opacity(0.55))
        .accessibilityElement(children: .combine)
    }
}
