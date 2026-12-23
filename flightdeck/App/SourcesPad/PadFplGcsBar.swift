import SwiftUI
import FlightDeckKit

/// Bottom EFB Flight Plan & `Sokoly` GCS command bar (matching `Pilotage` iPadOS placement
/// and `Sokoly-App` control-lease + `AvionicsColorSystem` human-factors semantics), hidden automatically
/// when a modal planner sheet is open.
struct PadBottomFplGcsBar: View {
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var orbit: OrbitCameraState
    @Binding var isFplSheetPresented: Bool
    @Binding var isReceiverSheetPresented: Bool
    var onOpenBriefing: (() -> Void)? = nil

    @Environment(\.padLayoutContext) private var layoutContext

    private static let standbyAmber = Color(red: 0.96, green: 0.69, blue: 0.25)

    private var showBriefedDockPill: Bool {
        controller.activeBriefing != nil && !controller.isPreviewingTrack && controller.primaryBody == .earth
    }

    var body: some View {
        PadGlassContainer(spacing: layoutContext.isCompact ? 6 : 10) {
            VStack(spacing: layoutContext.isCompact ? 6 : 8) {
                if controller.isPreviewingTrack {
                    kmlScrubberStrip
                }
                mainDockRow
            }
        }
        .frame(maxWidth: 1080)
    }

    // MARK: - Main Bottom Bar Row (Receiver Link | Route Progression & Metrics | Live Telemetry)

    @ViewBuilder
    private var mainDockRow: some View {
        let own = controller.latestFrame?.ownship
        let summary = controller.compactFlightPlanSummary(from: own)
        let datumTag = controller.celestialBody.altitudeDatumTag
        let gsText = own?.groundSpeedKt.map { String(format: "%.0f KT", $0) } ?? "---"
        let altText: String = {
            guard let altM = own?.altitudeMslM else { return "----" }
            if controller.primaryBody == .earth {
                return String(format: "%.0f FT", altM * 3.28084)
            } else {
                return String(format: "%.0f M", altM)
            }
        }()
        let trkText = (own?.groundTrackTrueDeg ?? own?.trueHeadingDeg)
            .map { String(format: "%03.0f°", $0) } ?? "---°"

        if layoutContext.isCompact {
            VStack(spacing: 6) {
                HStack(spacing: 6) {
                    receiverLinkButton(compact: true)
                    if showBriefedDockPill {
                        briefedDockButton
                    }
                    Spacer(minLength: 6)
                    compactTelemetryPill(gsText: gsText, altText: altText, trkText: trkText)
                }

                Button {
                    isFplSheetPresented = true
                } label: {
                    minimizedFplStripContent(summary: summary)
                        .frame(maxWidth: .infinity)
                        .padding(.horizontal, 4)
                        .padding(.vertical, 1)
                }
                .padGlassPillButtonStyle()
                .accessibilityLabel("Open Flight Plan Drawer")
            }
        } else {
            let isMedium = layoutContext.tier == .medium
            HStack(spacing: isMedium ? 8 : 10) {
                receiverLinkButton(compact: isMedium)

                Button {
                    isFplSheetPresented = true
                } label: {
                    minimizedFplStripContent(summary: summary)
                        .frame(maxWidth: .infinity)
                        .padding(.horizontal, 4)
                        .padding(.vertical, 1)
                }
                .padGlassPillButtonStyle()
                .accessibilityLabel("Open Flight Plan Drawer")

                if showBriefedDockPill {
                    briefedDockButton
                }

                HStack(spacing: isMedium ? 9 : 12) {
                    telemetryItem(label: "GS", value: gsText)
                    telemetryItem(label: isMedium ? "ALT" : "ALT (\(datumTag))", value: altText)
                    telemetryItem(label: "TRK", value: trkText)
                }
                .fixedSize(horizontal: true, vertical: false)
                .padding(.horizontal, isMedium ? 10 : 14)
                .padding(.vertical, 7)
                .padLiquidGlassCapsule(interactive: false)
            }
        }
    }

    private var briefedDockButton: some View {
        Button {
            onOpenBriefing?()
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "doc.text.fill")
                    .font(.system(size: 9.5, weight: .bold))
                Text("BRIEFED")
                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                    .lineLimit(1)
            }
            .foregroundStyle(PadTheme.accent)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
        }
        .padGlassPillButtonStyle()
        .fixedSize(horizontal: true, vertical: false)
        .accessibilityLabel("Open Active Weather Briefing")
    }

    private func receiverLinkButton(compact: Bool) -> some View {
        Button {
            isReceiverSheetPresented = true
        } label: {
            HStack(spacing: compact ? 4 : 5) {
                Circle()
                    .fill(linkStatusColor)
                    .frame(width: 7, height: 7)
                if !compact {
                    Image(systemName: linkStatusSymbol)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                }
                Text(compact ? compactLinkStatusLabel : linkStatusLabel)
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
            }
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, compact ? 2 : 4)
            .padding(.vertical, 2)
        }
        .padGlassPillButtonStyle()
        .fixedSize(horizontal: true, vertical: false)
        .accessibilityLabel("Avionics Receiver and Sensor Link")
    }

    private func compactTelemetryPill(gsText: String, altText: String, trkText: String) -> some View {
        Text("\(gsText) · \(altText) · \(trkText)")
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .monospacedDigit()
            .foregroundStyle(.primary)
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .padLiquidGlassCapsule(interactive: false)
    }

    @ViewBuilder
    private func minimizedFplStripContent(summary: CompactFlightPlanSummary) -> some View {
        HStack(spacing: layoutContext.isCompact ? 6 : 8) {
            if controller.isPreviewingTrack, !controller.kmlPlayback.route.isEmpty {
                Text(controller.kmlPlayback.route)
                    .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
            } else if summary.hasRoute, let current = summary.currentIdent {
                ViewThatFits(in: .horizontal) {
                    waypointChainFull(summary: summary, current: current)
                    waypointChainCompact(summary: summary, current: current)
                    activeWaypointPill(current: current, showLeadingArrow: true)
                }
            } else {
                HStack(spacing: 5) {
                    Image(systemName: "point.bottomleft.forward.to.arrow.triangle.scurvepath.fill")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(PadFplPalette.plannedRoute)
                    Text("Plan Route")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .fixedSize(horizontal: true, vertical: false)
                }
            }

            Spacer(minLength: 4)

            if summary.hasRoute {
                ViewThatFits(in: .horizontal) {
                    fplMetricsAll(summary: summary)
                    fplMetricsCore(summary: summary)
                    EmptyView()
                }
            }

            if let sqk = summary.squawkCode, !sqk.isEmpty {
                dockStatusPill("SQK \(sqk)", tint: PadFplPalette.plannedRoute)
            }

            if summary.sequencingSuspended {
                dockStatusPill("SUSP", tint: Self.standbyAmber)
            }

            if controller.primaryBody == .earth, controller.activeFlightPlanRecord?.standby != nil {
                if summary.standbyIsAtcAmendment {
                    dockStatusPill("ATC AMEND", tint: Self.standbyAmber)
                } else {
                    dockStatusPill("STBY", tint: Color.cyan)
                }
            }

            if summary.hasUnfiledLocalChanges {
                dockStatusPill("MODIFIED", tint: Self.standbyAmber)
            }

            if let badge = compactFplStatusBadge(summary: summary) {
                Text(badge.label)
                    .font(.system(size: 9, weight: .heavy, design: .monospaced))
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(badge.tint.opacity(0.20), in: Capsule())
                    .overlay(Capsule().strokeBorder(badge.tint.opacity(0.55), lineWidth: 0.8))
                    .foregroundStyle(badge.tint)
            }

            Image(systemName: "chevron.up")
                .font(.system(size: 9.5, weight: .bold))
                .foregroundStyle(.secondary)
                .fixedSize()
        }
    }

    private func dockStatusPill(_ text: String, tint: Color) -> some View {
        Text(text)
            .font(.system(size: 9, weight: .heavy, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .background(tint.opacity(0.20), in: Capsule())
            .overlay(Capsule().strokeBorder(tint.opacity(0.55), lineWidth: 0.8))
            .foregroundStyle(tint)
    }

    private func activeWaypointPill(current: String, showLeadingArrow: Bool) -> some View {
        HStack(spacing: 3) {
            if showLeadingArrow {
                Text("▸")
                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                    .lineLimit(1)
            }
            Text(current)
                .font(.system(size: 12, weight: .heavy, design: .monospaced))
                .lineLimit(1)
        }
        .fixedSize(horizontal: true, vertical: false)
        .padding(.horizontal, 8)
        .padding(.vertical, 2.5)
        .background(Color(.sRGB, red: 0.72, green: 0.12, blue: 0.74, opacity: 1.0), in: Capsule())
        .overlay(Capsule().strokeBorder(PadFplPalette.activeLeg, lineWidth: 1))
        .foregroundStyle(.white)
    }

    private func runwayBadgePill(_ rwy: String) -> some View {
        Text("RW\(rwy)")
            .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .background(PadTheme.control, in: Capsule())
            .overlay(Capsule().strokeBorder(PadFplPalette.plannedRoute.opacity(0.65), lineWidth: 0.8))
            .foregroundStyle(PadFplPalette.plannedRoute)
    }

    private func waypointChainFull(summary: CompactFlightPlanSummary, current: String) -> some View {
        HStack(spacing: 5) {
            if let orig = summary.originIdent {
                Text(orig)
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(summary.hasSequencedGapAfterOrigin ? .secondary : .primary)
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
                Text(summary.hasSequencedGapAfterOrigin ? "⋯" : "▸")
                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                    .foregroundStyle(summary.hasSequencedGapAfterOrigin ? Color.secondary : PadFplPalette.activeLeg)
                    .fixedSize()
            }

            activeWaypointPill(
                current: current,
                showLeadingArrow: summary.originIdent == nil || summary.hasSequencedGapAfterOrigin
            )

            if let next = summary.nextIdent {
                Text("→")
                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .fixedSize()
                Text(next)
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(PadTheme.value)
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
            }

            if let dest = summary.destinationIdent {
                Text("⋯")
                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .fixedSize()
                Text(dest)
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(PadTheme.value)
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
            }

            if let rwy = summary.runwayBadge {
                runwayBadgePill(rwy)
            }
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private func waypointChainCompact(summary: CompactFlightPlanSummary, current: String) -> some View {
        HStack(spacing: 5) {
            activeWaypointPill(current: current, showLeadingArrow: true)

            if let dest = summary.destinationIdent ?? summary.nextIdent {
                Text(summary.destinationIdent != nil && summary.nextIdent != nil ? "⋯" : "→")
                    .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .fixedSize()
                Text(dest)
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(PadTheme.value)
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
            }

            if let rwy = summary.runwayBadge {
                runwayBadgePill(rwy)
            }
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private func fplDistanceString(summary: CompactFlightPlanSummary) -> String? {
        guard let legNm = summary.legDistanceNm else { return nil }
        if summary.hasRemainingLegsBeyondCurrent, let remNm = summary.remainingDistanceNm {
            return "\(Self.formatCompactNm(legNm))/\(Self.formatCompactNm(remNm)) NM"
        }
        return "\(Self.formatCompactNm(legNm)) NM"
    }

    private static let utcEtaFormatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm'Z'"
        f.timeZone = TimeZone(secondsFromGMT: 0)
        return f
    }()

    private func fplMetricsAll(summary: CompactFlightPlanSummary) -> some View {
        HStack(spacing: 9) {
            if let brgMag = summary.bearingMagDeg {
                fplMiniMetric(
                    label: summary.usesLiveGroundSpeed ? "BRG M" : "CRS M",
                    value: String(format: "%03.0f°M", brgMag),
                    tint: PadFplPalette.activeLeg
                )
            } else if let brg = summary.bearingTrueDeg {
                fplMiniMetric(
                    label: summary.usesLiveGroundSpeed ? "BRG T" : "CRS T",
                    value: String(format: "%03.0f°T", brg),
                    tint: PadFplPalette.activeLeg
                )
            }
            if let xtk = summary.xtkNm, abs(xtk) > 0.1 {
                let side = xtk < 0 ? "L" : "R"
                fplMiniMetric(
                    label: "XTK",
                    value: String(format: "%@ %.1f", side, abs(xtk)),
                    tint: abs(xtk) > 1.0 ? Self.standbyAmber : .primary
                )
            }
            if let distStr = fplDistanceString(summary: summary) {
                fplMiniMetric(label: "DIST", value: distStr, tint: .primary)
            }
            if let legEte = summary.legEteFormatted {
                fplMiniMetric(label: "ETE", value: legEte, tint: .primary)
            } else if let ete = summary.eteFormatted {
                fplMiniMetric(label: "ETE", value: ete, tint: .primary)
            }
            if let eta = summary.etaUtcDate {
                fplMiniMetric(label: "ETA", value: Self.utcEtaFormatter.string(from: eta), tint: .primary)
            } else if let fuel = summary.fuelRequiredGal {
                let fuelStr = fuel < 10.0
                    ? String(format: "%.1fG", fuel)
                    : String(format: "%.0fG", fuel)
                fplMiniMetric(label: "FUEL", value: fuelStr, tint: .primary)
            }
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private func fplMetricsCore(summary: CompactFlightPlanSummary) -> some View {
        HStack(spacing: 8) {
            if let distStr = fplDistanceString(summary: summary) {
                fplMiniMetric(label: "DIST", value: distStr, tint: .primary)
            }
            if let ete = summary.eteFormatted {
                fplMiniMetric(label: "ETE", value: ete, tint: .primary)
            }
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private func fplMiniMetric(label: String, value: String, tint: Color) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(label)
                .font(.system(size: 7.5, weight: .bold, design: .monospaced))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
            Text(value)
                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                .foregroundStyle(tint)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private static func formatCompactNm(_ nm: Double) -> String {
        if nm < 10.0 {
            return String(format: "%.1f", nm)
        }
        return String(format: "%.0f", nm)
    }

    // MARK: - Integrated KML / GPX Preview Scrubber Row

    private static let kmlSpeedOptions: [Float] = [1, 2, 5, 10, 20]

    private var kmlScrubberStrip: some View {
        let kml = controller.kmlPlayback
        let isRegular = layoutContext.tier == .regular
        let isCompact = layoutContext.isCompact
        return HStack(spacing: isCompact ? 6 : 10) {
            if !isCompact {
                Text("PREVIEW")
                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(PadFplPalette.plannedRoute.opacity(0.18), in: Capsule())
                    .foregroundStyle(PadFplPalette.plannedRoute)
            }

            Button {
                controller.setKmlPlayback(
                    paused: !kml.paused,
                    speedMultiplier: max(kml.speedMultiplier, 0.5)
                )
            } label: {
                Image(systemName: kml.paused ? "play.fill" : "pause.fill")
                    .font(.caption.bold())
                    .frame(width: 26, height: 22)
            }
            .buttonStyle(.borderedProminent)
            .tint(kml.paused ? PadFplPalette.confirmed : PadFplPalette.plannedRoute)
            .controlSize(.mini)

            Slider(
                value: Binding(
                    get: { kml.progressFraction },
                    set: { frac in controller.seekKml(fraction: frac) }
                ),
                in: 0.0...1.0
            )
            .tint(PadFplPalette.plannedRoute)

            Text("\(formatDuration(kml.elapsedSeconds))/\(formatDuration(kml.durationSeconds))")
                .font(.system(size: isCompact ? 10 : 10.5, weight: .medium, design: .monospaced))
                .monospacedDigit()
                .foregroundStyle(.primary)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)

            if isRegular {
                ForEach(Self.kmlSpeedOptions, id: \.self) { spd in
                    let selected = abs(kml.speedMultiplier - spd) < 0.1
                    Button("\(Int(spd))×") {
                        controller.setKmlPlayback(paused: kml.paused, speedMultiplier: spd)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                    .tint(selected ? PadFplPalette.plannedRoute : .secondary)
                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                    .fixedSize()
                }
            } else {
                Menu {
                    ForEach(Self.kmlSpeedOptions, id: \.self) { spd in
                        Button {
                            controller.setKmlPlayback(paused: kml.paused, speedMultiplier: spd)
                        } label: {
                            let selected = abs(kml.speedMultiplier - spd) < 0.1
                            Label("\(Int(spd))×", systemImage: selected ? "checkmark" : "gauge.medium")
                        }
                    }
                } label: {
                    Text("\(Int(max(kml.speedMultiplier, 1).rounded()))×")
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .lineLimit(1)
                        .fixedSize(horizontal: true, vertical: false)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 4)
                        .background(PadFplPalette.plannedRoute.opacity(0.20), in: Capsule())
                        .foregroundStyle(PadFplPalette.plannedRoute)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Playback Speed")
            }

            Button {
                controller.closeKmlPreview()
                primaryMode = .map
                orbit = .wholeGlobeDefault
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Close Track Preview")
        }
        .padding(.horizontal, isCompact ? 10 : 14)
        .padding(.vertical, isCompact ? 6 : 8)
        .padLiquidGlassCapsule(interactive: true)
    }

    private var linkStatusColor: Color {
        if controller.isPreviewingTrack { return PadFplPalette.plannedRoute }
        if controller.isGarminAccessoryConnected || controller.isConnextConnected || controller.isGdl90Listening || controller.internetAdsbEnabled {
            return PadFplPalette.confirmed
        }
        let st = controller.panelStatus
        if (st.panelTracks + st.hardwareAdsbTracks + st.internetAdsbTracks) > 0 {
            return PadFplPalette.confirmed
        }
        switch controller.gcsState.receiverFamily {
        case .wifiGdl90, .usbAdsBStub, .sokolyGcsTcp: return PadFplPalette.caution
        }
    }

    private var linkStatusSymbol: String {
        if controller.isGarminAccessoryConnected || controller.panelStatus.panelTracks > 0 {
            return "antenna.radiowaves.left.and.right.circle.fill"
        }
        if controller.internetAdsbEnabled || controller.panelStatus.internetAdsbTracks > 0 {
            return "network"
        }
        return controller.gcsState.receiverFamily.symbolName
    }

    private var compactLinkStatusLabel: String {
        let st = controller.panelStatus
        let primaryTag: String? = if controller.isGarminAccessoryConnected || controller.isConnextConnected || st.panelTracks > 0 {
            "PNL"
        } else if controller.isGdl90Listening || st.hardwareAdsbTracks > 0 {
            "GDL"
        } else if controller.internetAdsbEnabled || st.internetAdsbTracks > 0 {
            "NET"
        } else {
            nil
        }
        if let primaryTag {
            let shownCount = max(st.totalTracks - st.omittedOwnshipTracks, 0)
            let countBadge = (st.visibleTracks > 0 && st.visibleTracks < shownCount)
                ? "\(st.visibleTracks)/\(shownCount)"
                : "\(shownCount)"
            return "\(primaryTag) \(countBadge)"
        }
        return controller.gcsState.receiverFamily.badgeLabel
    }

    private var linkStatusLabel: String {
        let st = controller.panelStatus
        var activeTags: [String] = []
        if controller.isGarminAccessoryConnected || controller.isConnextConnected || st.panelTracks > 0 {
            activeTags.append("PNL")
        }
        if controller.isGdl90Listening || st.hardwareAdsbTracks > 0 {
            activeTags.append("GDL")
        }
        if controller.internetAdsbEnabled || st.internetAdsbTracks > 0 {
            activeTags.append("NET")
        }
        if !activeTags.isEmpty {
            let shownCount = max(st.totalTracks - st.omittedOwnshipTracks, 0)
            let countBadge = (st.visibleTracks > 0 && st.visibleTracks < shownCount)
                ? "\(st.visibleTracks)/\(shownCount)"
                : "\(shownCount)"
            return "\(activeTags.joined(separator: "+")) · \(countBadge)"
        }
        return controller.gcsState.receiverFamily.badgeLabel
    }

    private func compactFplStatusBadge(summary: CompactFlightPlanSummary) -> (label: String, tint: Color)? {
        if controller.isPreviewingTrack {
            return ("REPLAY", PadFplPalette.plannedRoute)
        }
        guard summary.hasRoute, controller.primaryBody == .earth else { return nil }
        if let active = controller.activeMatchingFlightPlanRecord() {
            switch active.filing {
            case let .filed(meta):
                switch meta.status {
                case .overdue: return ("SAR ACTIVE", PadFplPalette.destructive)
                case .active: return ("ACTIVE", PadFplPalette.confirmed)
                case .proposed: return ("FILED", PadFplPalette.plannedRoute)
                case .closed, .cancelled: break
                }
            case .draft:
                break
            }
        }
        if !showBriefedDockPill && controller.activeBriefing != nil {
            return ("BRIEFED", PadTheme.accent)
        }
        return nil
    }

    private func telemetryItem(label: String, value: String) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(label)
                .font(.system(size: 8.5, weight: .semibold, design: .monospaced))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
            Text(value)
                .font(.system(size: 12, weight: .bold, design: .monospaced))
                .monospacedDigit()
                .foregroundStyle(.primary)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
        }
        .fixedSize(horizontal: true, vertical: false)
    }

    private func formatDuration(_ sec: Double) -> String {
        let total = max(Int(sec.rounded()), 0)
        return String(format: "%02d:%02d", total / 60, total % 60)
    }
}

enum PadFplSheetTab: String, CaseIterable, Identifiable {
    case route = "Route & NavLog"
    case icaoForm = "ICAO Form"
    case profile = "Profile"
    var id: String { rawValue }
}

/// Interactive EFB Flight Plan bubble editor + Typed NavLog + Embedded Vertical Profile + Destination 3D Runway + Lifecycle sheet.
struct PadFplAndGcsSheet: View {
    @Bindable var controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    @Binding var orbit: OrbitCameraState
    var initialDraftQuery: String = ""
    var initialTab: PadFplSheetTab = .route
    var onBriefingLoaded: (LeidosBriefingBundle) -> Void = { _ in }
    var onInspectPlate: (PresentedPlateRequest) -> Void = { _ in }
    var onPinnedPlateToMap: ((PinnedMapPlate) -> Void)? = nil
    var onInspectWaypointDetails: ((NavigationPoint) -> Void)? = nil
    var onFocusProfileFix: ((VerticalProfileFixPoint, [VerticalProfileFixPoint]) -> Void)? = nil
    @Environment(\.dismiss) private var dismiss
    @Environment(\.padLayoutContext) private var layoutContext
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @State private var selectedTab: PadFplSheetTab = .route

    private var isCompactSheet: Bool {
        layoutContext.isCompact || horizontalSizeClass == .compact
    }
    @State private var profileSlice: CorridorProfileSlice = CorridorProfileSlice()
    @State private var editedNavLogWaypointItem: EditedRouteWaypointItem?
    @State private var focusedProcedureAirport: String?
    @State private var inlineDetailsWaypoint: NavigationPoint?
    @State private var isPilotSheetPresented = false
    @State private var isVehicleSheetPresented = false
    @State private var isPlanListSheetPresented = false
    @State private var isAccountSheetPresented = false
    @State private var slotNotice: String?
    @State private var isCorridorsExpanded = false
    @State private var pendingBookmark: NavigationBookmark?
    @State private var isBookmarkActionPresented = false
    @State private var pendingAddAltSlot: PlanSlotId?
    @State private var addAltDraft = ""
    @State private var isAddAltAlertPresented = false
    @State private var isCruiseAltPopoverPresented = false
    @State private var isCruiseKtasPopoverPresented = false
    @State private var isCruiseFlowPopoverPresented = false
    @State private var cruiseNumericDraft = ""
    @State private var isHoldPopoverPresented = false
    @State private var holdInboundDraft = ""
    @State private var holdLegNmDraft = "4.0"
    @State private var holdRightTurns = true
    @State private var holdIsMagnetic = true

    private static let standbyAmber = Color(red: 0.96, green: 0.69, blue: 0.25)
    private static let alternateBlue = Color(red: 0.49, green: 0.77, blue: 0.98)

    private var editingSlot: PlanSlotId {
        controller.primaryBody == .earth ? controller.activeFplEditingSlot : .active
    }

    private var fplSheetHeader: some View {
        VStack(alignment: .leading, spacing: 10) {
            Picker("Flight Plan View", selection: $selectedTab) {
                ForEach(PadFplSheetTab.allCases) { tab in
                    Text(tab.rawValue).tag(tab)
                }
            }
            .pickerStyle(.segmented)

            if controller.primaryBody == .earth {
                unifiedSlotBar
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 12)
        .padding(.bottom, selectedTab == .icaoForm ? 8 : 4)
    }

    @ViewBuilder
    private var fplSheetMainContent: some View {
        if selectedTab == .icaoForm {
            PadIcaoFlightPlanFormContent(
                controller: controller,
                recordOverride: nil,
                onNotice: { slotNotice = $0 },
                showSlotBar: false,
                onBriefingLoaded: { bundle in
                    onBriefingLoaded(bundle)
                    dismiss()
                }
            )
        } else {
            ScrollViewReader { scrollProxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        if selectedTab == .profile {
                            embeddedProfileSection
                        } else {
                            routeAndNavLogTabBody(scrollProxy: scrollProxy)
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 12)
                }
            }
        }
    }

    @ViewBuilder
    private func routeAndNavLogTabBody(scrollProxy: ScrollViewProxy) -> some View {
        PadRouteFlowEditor(
            controller: controller,
            primaryMode: $primaryMode,
            orbit: $orbit,
            initialDraftQuery: initialDraftQuery,
            onInspectPlate: onInspectPlate,
            onPinnedPlateToMap: { pinned in
                focusCameraOnPinnedPlate(pinned)
                dismiss()
            },
            onInspectWaypointDetails: { pt in
                inlineDetailsWaypoint = pt
            },
            onFocusAirportProcedures: { airportCode in
                focusedProcedureAirport = airportCode
                withAnimation(.easeInOut(duration: 0.22)) {
                    scrollProxy.scrollTo("proceduresPickerAnchor", anchor: .top)
                }
            }
        )

        if controller.primaryBody == .earth {
            flightLifecycleAndAircraftStrip
            cruisePerformanceStrip
            if editingSlot == .active {
                PadProcedurePickerCard(
                    controller: controller,
                    focusedAirportCode: $focusedProcedureAirport,
                    onInspectPlate: onInspectPlate,
                    onPinnedPlateToMap: { pinned in
                        focusCameraOnPinnedPlate(pinned)
                        dismiss()
                    }
                )
                .id("proceduresPickerAnchor")
            }
        }

        if !controller.waypoints(for: editingSlot).isEmpty || !controller.flightPlanWaypoints.isEmpty {
            routeNavLogSection
        }

        if controller.primaryBody == .earth {
            destinationRunwaySection
        }

        corridorBookmarksSection
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                fplSheetHeader
                fplSheetMainContent
            }
            .onAppear {
                selectedTab = initialTab
                if controller.primaryBody == .earth && initialTab == .icaoForm {
                    _ = try? controller.ensureActiveFlightPlanRecord()
                }
                profileSlice = controller.corridorProfileSlice(cruiseAltitudeFt: controller.plannedCruiseAltitudeFt)
            }
            .onChange(of: selectedTab) { _, tab in
                if tab == .icaoForm && controller.primaryBody == .earth {
                    _ = try? controller.ensureActiveFlightPlanRecord()
                }
                if tab == .profile {
                    profileSlice = controller.corridorProfileSlice(cruiseAltitudeFt: controller.plannedCruiseAltitudeFt)
                }
            }
            .onChange(of: controller.plannedCruiseAltitudeFt) { _, alt in
                if selectedTab == .profile {
                    profileSlice = controller.corridorProfileSlice(cruiseAltitudeFt: alt)
                }
            }
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button {
                        isPlanListSheetPresented = true
                    } label: {
                        Label("Saved Plans", systemImage: "list.bullet.rectangle")
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .sheet(isPresented: $isPilotSheetPresented) {
                PadPilotProfileSheet(controller: controller)
                    .presentationDetents([.large])
                    .presentationDragIndicator(.visible)
            }
            .sheet(isPresented: $isVehicleSheetPresented) {
                PadVehicleEditorSheet(controller: controller)
                    .presentationDetents([.large])
                    .presentationDragIndicator(.visible)
            }
            .sheet(isPresented: $isPlanListSheetPresented) {
                PadFlightPlanListSheet(controller: controller) { rec in
                    controller.activateFlightPlanRecord(rec)
                    isPlanListSheetPresented = false
                    selectedTab = .route
                }
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
            }
            .alert(
                "Add \(pendingAddAltSlot == .alternate2 ? "Alternate 2" : "Alternate 1")",
                isPresented: $isAddAltAlertPresented
            ) {
                TextField("ICAO (e.g. KBDL)", text: $addAltDraft)
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled()
                Button("Add") {
                    let code = addAltDraft.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
                    guard !code.isEmpty, let slot = pendingAddAltSlot else { return }
                    if slot == .alternate2 {
                        _ = controller.applyFormAction(.setAlternate2(code))
                    } else {
                        _ = controller.applyFormAction(.setAlternate1(code))
                    }
                    controller.activeFplEditingSlot = slot
                    slotNotice = "Added \(slot.displayName): \(code)"
                    addAltDraft = ""
                    pendingAddAltSlot = nil
                }
                Button("Cancel", role: .cancel) {
                    addAltDraft = ""
                    pendingAddAltSlot = nil
                }
            } message: {
                Text("Enter an airport identifier for \(pendingAddAltSlot == .alternate2 ? "Alternate 2" : "Alternate 1").")
            }
            .confirmationDialog(
                pendingBookmark.map { "Load \($0.title)?" } ?? "Load Route?",
                isPresented: $isBookmarkActionPresented,
                titleVisibility: .visible
            ) {
                if let bm = pendingBookmark {
                    Button("Stage in Standby") {
                        let dep = bm.routeCodes.first
                        let dest = bm.routeCodes.count >= 2 ? bm.routeCodes.last : nil
                        let mid = bm.routeCodes.count > 2 ? bm.routeCodes.dropFirst().dropLast().joined(separator: " ") : "DCT"
                        controller.stageStandbyRoute(
                            departure: dep,
                            routeRaw: mid,
                            destination: dest,
                            source: .pilotDraft,
                            label: bm.title,
                            note: bm.subtitle
                        )
                        controller.activeFplEditingSlot = .standby
                        slotNotice = "Staged \(bm.title) in Standby slot."
                        pendingBookmark = nil
                    }
                    Button("Replace Active", role: .destructive) {
                        applyCorridorBookmarkToActive(bm)
                        pendingBookmark = nil
                    }
                    Button("Cancel", role: .cancel) {
                        pendingBookmark = nil
                    }
                }
            } message: {
                Text("An active route already exists. Stage this corridor in Standby to keep the active route intact, or replace it.")
            }
            .sheet(isPresented: $isAccountSheetPresented) {
                PadBriefingCredentialSheet(controller: controller)
                    .presentationDetents([.large])
                    .presentationDragIndicator(.visible)
            }
            .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
                controller.reloadUserFilingStore()
            }
            .sheet(item: $editedNavLogWaypointItem) { item in
                PadWaypointRouteEditSheet(controller: controller, waypointId: item.waypointId)
                    .presentationDetents([.medium, .large])
                    .presentationDragIndicator(.visible)
            }
            .navigationDestination(item: $inlineDetailsWaypoint) { wpPoint in
                PadWaypointDetailsSheet(
                    controller: controller,
                    point: wpPoint,
                    primaryMode: $primaryMode,
                    orbit: $orbit,
                    onInspectPlate: onInspectPlate,
                    onPinnedPlateToMap: { pinned in
                        focusCameraOnPinnedPlate(pinned)
                        dismiss()
                    },
                    onBanner: { _ in },
                    embeddedInParentStack: true
                )
            }
        }
    }

    // MARK: - Unified Slot Bar (Active | Standby | Alt 1 | Alt 2)

    private var unifiedSlotBar: some View {
        let record = controller.authoritativePlanRecord
        let hasStandby = record?.standby != nil
        let hasAlt1 = record?.plan.alternate1 != nil || record?.alternate1Route != nil
        let hasAlt2 = record?.plan.alternate2 != nil || record?.alternate2Route != nil

        return VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    slotBarButton(.active, title: "Active", tint: PadFplPalette.activeLeg)
                    if hasStandby || editingSlot == .standby {
                        slotBarButton(.standby, title: "Standby", tint: Self.standbyAmber)
                    }
                    if hasAlt1 {
                        slotBarButton(.alternate1, title: "Alt 1", tint: Self.alternateBlue)
                    }
                    if hasAlt2 {
                        slotBarButton(.alternate2, title: "Alt 2", tint: Self.alternateBlue)
                    }

                    if !hasStandby {
                        Menu {
                            Button {
                                controller.duplicateActiveToStandby(label: "Standby Route")
                                controller.activeFplEditingSlot = .standby
                                slotNotice = "Duplicated Active into Standby slot."
                            } label: {
                                Label("Duplicate Active → Standby", systemImage: "doc.on.doc")
                            }
                            Button {
                                let clip = (UIPasteboard.general.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                                guard !clip.isEmpty else {
                                    slotNotice = "Clipboard is empty — copy an ATC amended route first."
                                    return
                                }
                                let activeDep = record?.plan.departure?.icaoString
                                let activeDest = record?.plan.destination?.icaoString
                                let parsed = FplBridge.parseAtcAmendment(
                                    raw: clip,
                                    activeDeparture: activeDep,
                                    activeDestination: activeDest
                                )
                                controller.stageStandbyRoute(
                                    departure: parsed?.departure ?? activeDep,
                                    routeRaw: parsed?.routeRaw ?? clip,
                                    destination: parsed?.destination ?? activeDest,
                                    cruisingLevel: parsed?.cruisingLevel,
                                    source: .atcAmendment,
                                    label: "ATC Amended Route",
                                    note: "Pasted from clipboard"
                                )
                                controller.activeFplEditingSlot = .standby
                                if let lvl = parsed?.cruisingLevel?.icaoString {
                                    slotNotice = "Staged ATC amendment in Standby (\(lvl))."
                                } else {
                                    slotNotice = "Staged ATC amendment in Standby slot."
                                }
                            } label: {
                                Label("Paste ATC Amendment → Standby", systemImage: "doc.on.clipboard")
                            }
                        } label: {
                            Label("+ Standby", systemImage: "arrow.triangle.branch")
                                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                .padding(.horizontal, 9)
                                .padding(.vertical, 5)
                                .background(Self.standbyAmber.opacity(0.16), in: Capsule())
                                .overlay(Capsule().strokeBorder(Self.standbyAmber.opacity(0.45), lineWidth: 1))
                                .foregroundStyle(Self.standbyAmber)
                        }
                    }

                    if !hasAlt1 || !hasAlt2 {
                        Menu {
                            if !hasAlt1 {
                                Button {
                                    pendingAddAltSlot = .alternate1
                                    addAltDraft = ""
                                    isAddAltAlertPresented = true
                                } label: {
                                    Label("Add Alternate 1…", systemImage: "1.circle")
                                }
                            }
                            if !hasAlt2 {
                                Button {
                                    pendingAddAltSlot = .alternate2
                                    addAltDraft = ""
                                    isAddAltAlertPresented = true
                                } label: {
                                    Label("Add Alternate 2…", systemImage: "2.circle")
                                }
                            }
                        } label: {
                            Label("+ Alt", systemImage: "arrow.uturn.right.circle")
                                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                                .padding(.horizontal, 9)
                                .padding(.vertical, 5)
                                .background(Self.alternateBlue.opacity(0.16), in: Capsule())
                                .overlay(Capsule().strokeBorder(Self.alternateBlue.opacity(0.45), lineWidth: 1))
                                .foregroundStyle(Self.alternateBlue)
                        }
                    }

                    Spacer(minLength: 4)

                    if hasStandby {
                        Button {
                            controller.showStandbyOnMap.toggle()
                        } label: {
                            Label("Standby", systemImage: controller.showStandbyOnMap ? "eye.fill" : "eye.slash")
                                .font(.system(size: 10, weight: .bold))
                                .padding(.horizontal, 7)
                                .padding(.vertical, 4)
                                .background(
                                    controller.showStandbyOnMap ? Self.standbyAmber.opacity(0.20) : PadFplPalette.surfaceWell,
                                    in: Capsule()
                                )
                                .foregroundStyle(controller.showStandbyOnMap ? Self.standbyAmber : .secondary)
                        }
                        .buttonStyle(.plain)
                    }

                    if hasAlt1 || hasAlt2 {
                        Button {
                            controller.showAlternatesOnMap.toggle()
                        } label: {
                            Label("Alternates", systemImage: controller.showAlternatesOnMap ? "eye.fill" : "eye.slash")
                                .font(.system(size: 10, weight: .bold))
                                .padding(.horizontal, 7)
                                .padding(.vertical, 4)
                                .background(
                                    controller.showAlternatesOnMap ? Self.alternateBlue.opacity(0.20) : PadFplPalette.surfaceWell,
                                    in: Capsule()
                                )
                                .foregroundStyle(controller.showAlternatesOnMap ? Self.alternateBlue : .secondary)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            if let standby = record?.standby {
                standbyActionStrip(record: record, standby: standby)
            } else if editingSlot == .alternate1 || editingSlot == .alternate2 {
                alternateSlotSummaryStrip(slot: editingSlot)
            }

            if let slotNotice, !slotNotice.isEmpty {
                HStack(spacing: 5) {
                    Image(systemName: "info.circle.fill")
                        .font(.caption2)
                        .foregroundStyle(Self.standbyAmber)
                    Text(slotNotice)
                        .font(.system(size: 10, weight: .semibold, design: .monospaced))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                    Spacer()
                    Button {
                        self.slotNotice = nil
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 9, weight: .bold))
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .padSheetSectionSurface(cornerRadius: 14)
    }

    private func slotBarButton(_ slot: PlanSlotId, title: String, tint: Color) -> some View {
        let selected = editingSlot == slot
        return Button {
            controller.activeFplEditingSlot = slot
        } label: {
            Text(title)
                .font(.system(size: 11, weight: .bold, design: .monospaced))
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(selected ? tint.opacity(0.24) : PadFplPalette.surfaceWell, in: Capsule())
                .overlay(Capsule().strokeBorder(selected ? tint : Color.clear, lineWidth: 1.2))
                .foregroundStyle(selected ? tint : .secondary)
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func standbyActionStrip(record: FlightPlanRecord?, standby: StandbyPlanSlot) -> some View {
        let isAtc = standby.source == .atcAmendment
        let badgeTint: Color = isAtc ? Self.standbyAmber : Color.cyan
        let activeCompiled = controller.compiledRoute(for: .active)
        let standbyCompiled = controller.compiledRoute(for: .standby)
        let activeNm = activeCompiled?.totalDistanceNm ?? controller.totalFlightPlanDistanceNm
        let standbyNm = standbyCompiled?.totalDistanceNm ?? 0.0
        let deltaNm = standbyNm - activeNm
        let activeEte = activeCompiled?.estimatedEteMinutes ?? Int((activeNm / max(controller.plannedCruiseKtas, 30.0) * 60.0).rounded())
        let standbyEte = standbyCompiled?.estimatedEteMinutes ?? Int((standbyNm / max(controller.plannedCruiseKtas, 30.0) * 60.0).rounded())
        let deltaEte = standbyEte - activeEte
        let activeFuel = activeCompiled?.estimatedFuelGal ?? (Double(activeEte) / 60.0 * controller.plannedFuelFlowGph)
        let standbyFuel = standbyCompiled?.estimatedFuelGal ?? (Double(standbyEte) / 60.0 * controller.plannedFuelFlowGph)
        let deltaFuel = standbyFuel - activeFuel
        let deltaSummary = String(format: "Δ %+.1f NM · %+dm · %+.1fG", deltaNm, deltaEte, deltaFuel)

        let diffLines: [String] = {
            if let rec = record,
               let st = try? FplBridge.planFormInit(record: rec, authGate: controller.authSessionGate),
               !st.standbyDiffSummary.isEmpty {
                return st.standbyDiffSummary
            }
            return []
        }()
        let unresolved = controller.standbyUnresolvedTokens

        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Text(isAtc ? "ATC AMEND" : "STANDBY")
                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2.5)
                    .background(badgeTint.opacity(0.20), in: Capsule())
                    .foregroundStyle(badgeTint)

                Text(standby.label.isEmpty ? "Standby Route" : standby.label)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.primary)
                    .lineLimit(1)

                Spacer(minLength: 4)

                Button("Activate") {
                    controller.promoteStandbyToActive()
                    slotNotice = "Promoted Standby to Active route."
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.mini)
                .tint(Self.standbyAmber)
                .font(.system(size: 10, weight: .bold))

                Button("Swap") {
                    controller.swapActiveAndStandby()
                    slotNotice = "Swapped Active and Standby routes."
                }
                .buttonStyle(.bordered)
                .controlSize(.mini)
                .font(.system(size: 10, weight: .semibold))

                Button("Discard", role: .destructive) {
                    controller.discardStandby()
                    slotNotice = "Discarded Standby route."
                }
                .buttonStyle(.bordered)
                .controlSize(.mini)
                .font(.system(size: 10, weight: .semibold))
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    Text(deltaSummary)
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .foregroundStyle(.primary)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2.5)
                        .background(badgeTint.opacity(0.14), in: RoundedRectangle(cornerRadius: 6, style: .continuous))

                    ForEach(diffLines, id: \.self) { line in
                        Text(line)
                            .font(.system(size: 10, weight: .medium, design: .monospaced))
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2.5)
                            .background(PadFplPalette.surfaceWell, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    }

                    ForEach(unresolved, id: \.self) { token in
                        HStack(spacing: 3) {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .font(.system(size: 8.5))
                            Text(token)
                                .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                        }
                        .foregroundStyle(PadFplPalette.destructive)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2.5)
                        .background(PadFplPalette.destructive.opacity(0.16), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 6, style: .continuous)
                                .strokeBorder(PadFplPalette.destructive.opacity(0.45), lineWidth: 0.8)
                        )
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func alternateSlotSummaryStrip(slot: PlanSlotId) -> some View {
        let compiled = controller.compiledRoute(for: slot)
        let distStr = compiled.map { String(format: "%.1f NM", $0.totalDistanceNm) } ?? "—"
        let eteStr: String = {
            guard let mins = compiled?.estimatedEteMinutes else { return "—" }
            return String(format: "%02d:%02d", mins / 60, mins % 60)
        }()
        let fuelStr = compiled?.estimatedFuelGal.map { String(format: "%.1f gal", $0) } ?? "—"

        HStack(spacing: 8) {
            Text(slot.displayName.uppercased())
                .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                .padding(.horizontal, 6)
                .padding(.vertical, 2.5)
                .background(Self.alternateBlue.opacity(0.20), in: Capsule())
                .foregroundStyle(Self.alternateBlue)

            Text("\(distStr) · ETE \(eteStr) · Fuel \(fuelStr)")
                .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                .foregroundStyle(.secondary)
                .lineLimit(1)

            Spacer(minLength: 4)

            Button {
                controller.divertToAlternate(slot)
                controller.activeFplEditingSlot = .standby
                slotNotice = "Staged diversion to \(slot.displayName) in Standby."
            } label: {
                Label("Divert → Standby", systemImage: "arrow.uturn.right")
                    .font(.system(size: 10, weight: .bold))
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.mini)
            .tint(Self.alternateBlue)
        }
    }

    @ViewBuilder
    private var embeddedProfileSection: some View {
        VStack(alignment: .leading, spacing: 14) {
            cruisePerformanceStrip

            if let profileSnap = controller.buildVerticalProfileSnapshot(ownship: controller.latestFrame?.ownship, slot: editingSlot) {
                PadVerticalProfileStrip(
                    controller: controller,
                    snapshot: profileSnap,
                    onFocusFix: { fix in
                        onFocusProfileFix?(fix, profileSnap.fixes)
                        dismiss()
                    }
                )
            } else {
                VStack(alignment: .leading, spacing: 6) {
                    Label("No Active Route Corridor", systemImage: "chart.xyaxis.line")
                        .font(.subheadline.weight(.bold))
                        .foregroundStyle(PadFplPalette.plannedRoute)
                    Text("Add at least two waypoints in Route & NavLog (or preview an instrument procedure) to display terrain elevation, hazards, and vertical corridor profile.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .padding(14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padSheetSectionSurface(cornerRadius: 16)
            }

            // Future-ready vertical Profile corridor slices backed by `flightdeck_core::profile::ProfileSlice`.
            VStack(alignment: .leading, spacing: 10) {
                Text("CORRIDOR LAYERS")
                    .font(.system(size: 10, weight: .heavy, design: .monospaced))
                    .foregroundStyle(.secondary)

                let layerColumns = Array(
                    repeating: GridItem(.flexible(), spacing: 8),
                    count: isCompactSheet ? 2 : 4
                )
                LazyVGrid(columns: layerColumns, spacing: 8) {
                    profileLayerChip(
                        title: "Terrain",
                        detail: controller.verticalProfileTerrainSamples.isEmpty ? "DEM Idle" : "\(controller.verticalProfileTerrainSamples.count) pts",
                        active: !controller.verticalProfileTerrainSamples.isEmpty
                    )
                    profileLayerChip(
                        title: "Weather",
                        detail: profileSlice.hazards.isEmpty ? "No Advisories" : "\(profileSlice.hazards.count) Hazard(s)",
                        active: !profileSlice.hazards.isEmpty
                    )
                    profileLayerChip(
                        title: "Airspace",
                        detail: profileSlice.airspaces.isEmpty ? "Slice Ready" : "\(profileSlice.airspaces.count) Vol",
                        active: !profileSlice.airspaces.isEmpty
                    )
                    profileLayerChip(
                        title: "Winds & Fuel Opt",
                        detail: profileSlice.windGrid.isEmpty ? "Aloft Hook" : "\(profileSlice.windGrid.count) Lvls",
                        active: !profileSlice.windGrid.isEmpty
                    )
                }

                if !profileSlice.hazards.isEmpty {
                    ForEach(profileSlice.hazards) { hz in
                        HStack(spacing: 8) {
                            Text(hz.kind.uppercased())
                                .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                .padding(.horizontal, 6)
                                .padding(.vertical, 2)
                                .background(Color.orange.opacity(0.20), in: Capsule())
                                .foregroundStyle(Color.orange)
                            Text(hz.summary)
                                .font(.system(size: 11.5, weight: .semibold))
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                            Spacer()
                            Text(String(format: "%.0f–%.0f NM", hz.startNm, hz.endNm))
                                .font(.system(size: 10.5, design: .monospaced))
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            }
            .padding(14)
            .padSheetSectionSurface(cornerRadius: 16)
        }
    }

    private func profileLayerChip(title: String, detail: String, active: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(.system(size: 10.5, weight: .bold))
                .foregroundStyle(active ? PadFplPalette.plannedRoute : .primary)
            Text(detail)
                .font(.system(size: 9.5, design: .monospaced))
                .foregroundStyle(.secondary)
                .lineLimit(1)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            active ? PadFplPalette.plannedRoute.opacity(0.14) : PadFplPalette.surfaceWell,
            in: RoundedRectangle(cornerRadius: 10, style: .continuous)
        )
    }

    private var cruiseAltitudeBinding: Binding<Int> {
        Binding(
            get: { controller.plannedCruiseAltitudeFt },
            set: { newVal in
                guard newVal != controller.plannedCruiseAltitudeFt else { return }
                controller.plannedCruiseAltitudeFt = newVal
                controller.syncCruisePerformanceToActiveRecord()
            }
        )
    }

    private var cruiseKtasBinding: Binding<Double> {
        Binding(
            get: { controller.plannedCruiseKtas },
            set: { newVal in
                guard newVal != controller.plannedCruiseKtas else { return }
                controller.plannedCruiseKtas = newVal
                controller.syncCruisePerformanceToActiveRecord()
            }
        )
    }

    private func hemisphericRuleCandidates() -> (label: String, altitudes: [Int]) {
        let rules = controller.authoritativePlanRecord?.plan.flightRules ?? .vfr
        let wps = controller.flightPlanWaypoints
        let isEastbound: Bool = {
            guard wps.count >= 2 else { return true }
            let leg = RouteLegMetrics.between(
                lat1Deg: wps[0].latitudeDeg,
                lon1Deg: wps[0].longitudeDeg,
                lat2Deg: wps[1].latitudeDeg,
                lon2Deg: wps[1].longitudeDeg,
                radiusMeters: controller.bodyParameters.renderRadiusMeters
            )
            let magVar = FlightPlanRustBridge.approxMagneticVariationDeg(latDeg: wps[0].latitudeDeg, lonDeg: wps[0].longitudeDeg)
            var mag = (leg.initialBearingTrueDeg - magVar).truncatingRemainder(dividingBy: 360.0)
            if mag < 0 { mag += 360.0 }
            return mag < 180.0
        }()
        switch (rules, isEastbound) {
        case (.vfr, true):
            return ("VFR E (Odd+500)", [3_500, 5_500, 7_500, 9_500, 11_500, 13_500, 15_500, 17_500])
        case (.vfr, false):
            return ("VFR W (Even+500)", [4_500, 6_500, 8_500, 10_500, 12_500, 14_500, 16_500])
        case (.ifr, true):
            return ("IFR E (Odd)", [3_000, 5_000, 7_000, 9_000, 11_000, 13_000, 15_000, 17_000, 19_000, 21_000, 23_000, 25_000])
        case (.ifr, false):
            return ("IFR W (Even)", [4_000, 6_000, 8_000, 10_000, 12_000, 14_000, 16_000, 18_000, 20_000, 22_000, 24_000, 26_000])
        }
    }

    private static func formatCruiseAlt(_ ft: Int) -> String {
        ft >= 18_000 && ft % 100 == 0 ? "FL\(ft / 100)" : "\(ft) FT"
    }

    private var cruisePerformanceStrip: some View {
        let altDisplay = Self.formatCruiseAlt(controller.plannedCruiseAltitudeFt)

        return ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                Label("Cruise Plan", systemImage: "gauge.with.dots.needle.33percent")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .fixedSize()

                Spacer(minLength: 8)

                cruiseAltitudeStepper(altDisplay: altDisplay)
                cruiseKtasStepper
                cruiseFuelFlowStepper
            }

            VStack(alignment: .leading, spacing: 8) {
                Label("Cruise Plan", systemImage: "gauge.with.dots.needle.33percent")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(.secondary)

                HStack {
                    cruiseAltitudeStepper(altDisplay: altDisplay)
                    Spacer()
                }
                HStack {
                    cruiseKtasStepper
                    Spacer()
                    cruiseFuelFlowStepper
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .padSheetSectionSurface(cornerRadius: 16)
    }

    private func cruiseAltitudeStepper(altDisplay: String) -> some View {
        let hemi = hemisphericRuleCandidates()
        return HStack(spacing: 4) {
            Text("ALT")
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .foregroundStyle(.secondary)
                .fixedSize()
            Button {
                let next = max(500, controller.plannedCruiseAltitudeFt - 500)
                cruiseAltitudeBinding.wrappedValue = next
            } label: {
                Image(systemName: "minus")
                    .font(.system(size: 9.5, weight: .bold))
                    .frame(width: 22, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)

            Button {
                cruiseNumericDraft = "\(controller.plannedCruiseAltitudeFt)"
                isCruiseAltPopoverPresented = true
            } label: {
                Text(altDisplay)
                    .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(PadFplPalette.plannedRoute)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .background(PadFplPalette.surfaceWell, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            }
            .buttonStyle(.plain)
            .popover(isPresented: $isCruiseAltPopoverPresented, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Cruise Altitude (FT MSL)")
                        .font(.caption.monospaced().bold())
                    HStack(spacing: 8) {
                        TextField("5500", text: $cruiseNumericDraft)
                            .keyboardType(.numberPad)
                            .textFieldStyle(.roundedBorder)
                            .font(.system(size: 13, weight: .bold, design: .monospaced))
                            .frame(width: 110)
                        Button("Apply") {
                            if let val = Int(cruiseNumericDraft.trimmingCharacters(in: .whitespacesAndNewlines)) {
                                cruiseAltitudeBinding.wrappedValue = min(max(val, 500), 45_000)
                            }
                            isCruiseAltPopoverPresented = false
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.small)
                    }
                    Text(hemi.label)
                        .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                        .foregroundStyle(.secondary)
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 68), spacing: 6)], spacing: 6) {
                        ForEach(hemi.altitudes, id: \.self) { alt in
                            Button(Self.formatCruiseAlt(alt)) {
                                cruiseAltitudeBinding.wrappedValue = alt
                                isCruiseAltPopoverPresented = false
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.mini)
                            .tint(controller.plannedCruiseAltitudeFt == alt ? PadFplPalette.plannedRoute : .secondary)
                            .font(.system(size: 10, weight: .bold, design: .monospaced))
                        }
                    }
                }
                .padding(14)
                .frame(minWidth: 260)
                .presentationCompactAdaptation(.popover)
            }

            Button {
                let next = min(45_000, controller.plannedCruiseAltitudeFt + 500)
                cruiseAltitudeBinding.wrappedValue = next
            } label: {
                Image(systemName: "plus")
                    .font(.system(size: 9.5, weight: .bold))
                    .frame(width: 22, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)
        }
    }

    private var cruiseKtasStepper: some View {
        HStack(spacing: 4) {
            Text("KTAS")
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .foregroundStyle(.secondary)
                .fixedSize()
            Button {
                cruiseKtasBinding.wrappedValue = max(45, controller.plannedCruiseKtas - 5)
            } label: {
                Image(systemName: "minus")
                    .font(.system(size: 9.5, weight: .bold))
                    .frame(width: 22, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)

            Button {
                cruiseNumericDraft = String(format: "%.0f", controller.plannedCruiseKtas)
                isCruiseKtasPopoverPresented = true
            } label: {
                Text(String(format: "%.0f KT", controller.plannedCruiseKtas))
                    .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.primary)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .background(PadFplPalette.surfaceWell, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            }
            .buttonStyle(.plain)
            .popover(isPresented: $isCruiseKtasPopoverPresented, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Cruise True Airspeed (KTAS)")
                        .font(.caption.monospaced().bold())
                    HStack(spacing: 8) {
                        TextField("115", text: $cruiseNumericDraft)
                            .keyboardType(.decimalPad)
                            .textFieldStyle(.roundedBorder)
                            .font(.system(size: 13, weight: .bold, design: .monospaced))
                            .frame(width: 100)
                        Button("Apply") {
                            if let val = Double(cruiseNumericDraft.trimmingCharacters(in: .whitespacesAndNewlines)), val.isFinite {
                                cruiseKtasBinding.wrappedValue = min(max(val, 45), 480)
                            }
                            isCruiseKtasPopoverPresented = false
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.small)
                    }
                }
                .padding(14)
                .presentationCompactAdaptation(.popover)
            }

            Button {
                cruiseKtasBinding.wrappedValue = min(480, controller.plannedCruiseKtas + 5)
            } label: {
                Image(systemName: "plus")
                    .font(.system(size: 9.5, weight: .bold))
                    .frame(width: 22, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)
        }
    }

    private var cruiseFuelFlowStepper: some View {
        HStack(spacing: 4) {
            Text("FLOW")
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .foregroundStyle(.secondary)
                .fixedSize()
            Button {
                controller.plannedFuelFlowGph = max(2.0, controller.plannedFuelFlowGph - 0.5)
            } label: {
                Image(systemName: "minus")
                    .font(.system(size: 9.5, weight: .bold))
                    .frame(width: 22, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)

            Button {
                cruiseNumericDraft = String(format: "%.1f", controller.plannedFuelFlowGph)
                isCruiseFlowPopoverPresented = true
            } label: {
                Text(String(format: "%.1f GPH", controller.plannedFuelFlowGph))
                    .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(.primary)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .background(PadFplPalette.surfaceWell, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            }
            .buttonStyle(.plain)
            .popover(isPresented: $isCruiseFlowPopoverPresented, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Fuel Flow (GPH)")
                        .font(.caption.monospaced().bold())
                    HStack(spacing: 8) {
                        TextField("9.5", text: $cruiseNumericDraft)
                            .keyboardType(.decimalPad)
                            .textFieldStyle(.roundedBorder)
                            .font(.system(size: 13, weight: .bold, design: .monospaced))
                            .frame(width: 100)
                        Button("Apply") {
                            if let val = Double(cruiseNumericDraft.trimmingCharacters(in: .whitespacesAndNewlines)), val.isFinite {
                                controller.plannedFuelFlowGph = min(max(val, 2.0), 180.0)
                            }
                            isCruiseFlowPopoverPresented = false
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.small)
                    }
                }
                .padding(14)
                .presentationCompactAdaptation(.popover)
            }

            Button {
                controller.plannedFuelFlowGph = min(180.0, controller.plannedFuelFlowGph + 0.5)
            } label: {
                Image(systemName: "plus")
                    .font(.system(size: 9.5, weight: .bold))
                    .frame(width: 22, height: 22)
            }
            .buttonStyle(.bordered)
            .controlSize(.mini)
        }
    }

    private func focusCameraOnPinnedPlate(_ pinned: PinnedMapPlate) {
        if let onPinnedPlateToMap {
            onPinnedPlateToMap(pinned)
            return
        }
        orbit = OrbitCameraState(
            latitude: pinned.centerLatitudeDeg,
            longitude: pinned.centerLongitudeDeg,
            zoom: pinned.descriptor.kind == .airportDiagram ? 13.8 : 10.6,
            pitchDeg: 0.0,
            bearingDeg: 0.0
        )
        primaryMode = .map
    }

    // MARK: - Typed Waypoint NavLog Leg Table

    private struct PadNavLogRow: Identifiable {
        let id: UUID
        let index: Int
        let waypoint: FlightPlanWaypoint
        let isActive: Bool
        let isPast: Bool
        let leg: RouteLegMetrics?
        let magCourseDeg: Double?
        let legEteMinutes: Double
        let cumEteMinutes: Double
        let etaUtc: Date
        let legFuelGal: Double
        let isTocLeg: Bool
        let isTodLeg: Bool
    }

    private static let navLogUtcEtaFormatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm'Z'"
        f.timeZone = TimeZone(secondsFromGMT: 0)
        return f
    }()

    private static func formatNavLogMinutes(_ minutes: Double) -> String {
        let totalMins = max(Int(minutes.rounded()), 0)
        if totalMins >= 60 {
            return String(format: "%d:%02d", totalMins / 60, totalMins % 60)
        }
        return "\(totalMins)m"
    }

    private static func icaoDefinitionBadge(for wp: FlightPlanWaypoint) -> String? {
        guard let def = wp.icaoDefinition, !def.isEmpty else { return nil }
        if def.contains("/") || def.contains("*") {
            return "XRAD"
        }
        if def.count >= 8 && def.suffix(6).allSatisfy({ $0.isASCII && $0.isNumber }) {
            return "FRD"
        }
        return nil
    }

    @ViewBuilder
    private var inFlightTacticalStrip: some View {
        let isSuspended = controller.flightPlanState.sequencingSuspended
        let activeHold = controller.flightPlanState.activeHold
        let offsetNm = controller.flightPlanState.parallelOffsetNm
        let hasMissed = controller.flightPlanWaypoints.contains(where: { $0.isMissedApproach })
        let activeWp = controller.flightPlanState.activeWaypoint

        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                Button {
                    controller.setSequencingSuspended(!isSuspended)
                } label: {
                    Label(isSuspended ? "SUSP" : "OBS/Susp", systemImage: isSuspended ? "pause.circle.fill" : "pause.circle")
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                }
                .buttonStyle(.bordered)
                .tint(isSuspended ? Self.standbyAmber : .secondary)
                .controlSize(.mini)

                Button {
                    if let hold = activeHold {
                        let magVar = FlightPlanRustBridge.approxMagneticVariationDeg(latDeg: hold.latitudeDeg, lonDeg: hold.longitudeDeg)
                        var disp = holdIsMagnetic ? (hold.inboundCourseTrueDeg - magVar) : hold.inboundCourseTrueDeg
                        disp = disp.truncatingRemainder(dividingBy: 360.0)
                        if disp < 0 { disp += 360.0 }
                        holdInboundDraft = String(format: "%03.0f", disp.rounded())
                        holdLegNmDraft = String(format: "%.1f", hold.legLengthNm)
                        holdRightTurns = hold.rightTurns
                    } else if let wp = activeWp {
                        let idx = controller.activeWaypointIndex
                        let wps = controller.flightPlanWaypoints
                        let courseTrue: Double = {
                            if idx > 0 && idx < wps.count {
                                return RouteLegMetrics.between(
                                    lat1Deg: wps[idx - 1].latitudeDeg,
                                    lon1Deg: wps[idx - 1].longitudeDeg,
                                    lat2Deg: wp.latitudeDeg,
                                    lon2Deg: wp.longitudeDeg,
                                    radiusMeters: controller.bodyParameters.renderRadiusMeters
                                ).initialBearingTrueDeg
                            }
                            return 0.0
                        }()
                        let magVar = FlightPlanRustBridge.approxMagneticVariationDeg(latDeg: wp.latitudeDeg, lonDeg: wp.longitudeDeg)
                        var disp = holdIsMagnetic ? (courseTrue - magVar) : courseTrue
                        disp = disp.truncatingRemainder(dividingBy: 360.0)
                        if disp < 0 { disp += 360.0 }
                        holdInboundDraft = String(format: "%03.0f", disp.rounded())
                        holdLegNmDraft = "4.0"
                        holdRightTurns = true
                    }
                    isHoldPopoverPresented = true
                } label: {
                    Label(
                        activeHold.map { "Hold \($0.fixIdent)" } ?? "Hold",
                        systemImage: "arrow.triangle.2.circlepath"
                    )
                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                }
                .buttonStyle(.bordered)
                .tint(activeHold != nil ? PadFplPalette.activeLeg : .secondary)
                .controlSize(.mini)
                .popover(isPresented: $isHoldPopoverPresented, arrowEdge: .bottom) {
                    holdPatternPopover(activeWp: activeWp, existingHold: activeHold)
                }

                HStack(spacing: 3) {
                    Button {
                        controller.setParallelOffset(nm: max(-20.0, offsetNm - 0.5))
                    } label: {
                        Image(systemName: "chevron.left")
                            .font(.system(size: 9, weight: .bold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)

                    let offsetLabel: String = {
                        if abs(offsetNm) < 0.05 { return "OFST 0" }
                        return String(format: "OFST %@%.1f", offsetNm < 0 ? "L" : "R", abs(offsetNm))
                    }()
                    Button(offsetLabel) {
                        controller.setParallelOffset(nm: 0.0)
                    }
                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                    .foregroundStyle(abs(offsetNm) >= 0.05 ? PadFplPalette.plannedRoute : .secondary)
                    .buttonStyle(.plain)
                    .padding(.horizontal, 4)

                    Button {
                        controller.setParallelOffset(nm: min(20.0, offsetNm + 0.5))
                    } label: {
                        Image(systemName: "chevron.right")
                            .font(.system(size: 9, weight: .bold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                }
                .padding(.horizontal, 4)
                .padding(.vertical, 2)
                .background(PadFplPalette.surfaceWell, in: Capsule())

                if hasMissed {
                    Button {
                        controller.activateMissedApproach()
                        slotNotice = "Activated Missed Approach."
                    } label: {
                        Label("Activate Missed (GA)", systemImage: "arrow.up.right.circle.fill")
                            .font(.system(size: 10, weight: .heavy, design: .monospaced))
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(Self.standbyAmber)
                    .controlSize(.mini)
                }
            }
        }
    }

    private func holdPatternPopover(activeWp: FlightPlanWaypoint?, existingHold: ActiveHoldPattern?) -> some View {
        let fix = activeWp
        let fixIdent = fix?.ident ?? existingHold?.fixIdent ?? "—"
        return VStack(alignment: .leading, spacing: 10) {
            Text("Hold at \(fixIdent)")
                .font(.caption.monospaced().bold())

            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("INBOUND")
                        .font(.system(size: 9, weight: .bold, design: .monospaced))
                        .foregroundStyle(.secondary)
                    TextField("090", text: $holdInboundDraft)
                        .keyboardType(.numberPad)
                        .textFieldStyle(.roundedBorder)
                        .font(.system(size: 12, weight: .bold, design: .monospaced))
                        .frame(width: 76)
                }
                Picker("Ref", selection: $holdIsMagnetic) {
                    Text("°M").tag(true)
                    Text("°T").tag(false)
                }
                .pickerStyle(.segmented)
                .frame(width: 82)
                VStack(alignment: .leading, spacing: 2) {
                    Text("LEG NM")
                        .font(.system(size: 9, weight: .bold, design: .monospaced))
                        .foregroundStyle(.secondary)
                    TextField("4.0", text: $holdLegNmDraft)
                        .keyboardType(.decimalPad)
                        .textFieldStyle(.roundedBorder)
                        .font(.system(size: 12, weight: .bold, design: .monospaced))
                        .frame(width: 68)
                }
            }

            Picker("Turns", selection: $holdRightTurns) {
                Text("Left Turns").tag(false)
                Text("Right Turns (Std)").tag(true)
            }
            .pickerStyle(.segmented)

            HStack {
                if existingHold != nil {
                    Button("Clear Hold", role: .destructive) {
                        controller.setHoldPattern(nil)
                        isHoldPopoverPresented = false
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                } else {
                    Button("Cancel") {
                        isHoldPopoverPresented = false
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
                Spacer()
                Button("Set Hold") {
                    guard let targetFix = fix else {
                        isHoldPopoverPresented = false
                        return
                    }
                    let rawInb = Double(holdInboundDraft.trimmingCharacters(in: .whitespacesAndNewlines)) ?? 0.0
                    let magVar = FlightPlanRustBridge.approxMagneticVariationDeg(
                        latDeg: targetFix.latitudeDeg,
                        lonDeg: targetFix.longitudeDeg
                    )
                    var inboundTrue = holdIsMagnetic ? (rawInb + magVar) : rawInb
                    inboundTrue = inboundTrue.truncatingRemainder(dividingBy: 360.0)
                    if inboundTrue < 0 { inboundTrue += 360.0 }
                    let legNm = max(1.0, min(20.0, Double(holdLegNmDraft.trimmingCharacters(in: .whitespacesAndNewlines)) ?? 4.0))
                    controller.setHoldPattern(
                        ActiveHoldPattern(
                            fixId: targetFix.id.uuidString,
                            fixIdent: targetFix.ident,
                            latitudeDeg: targetFix.latitudeDeg,
                            longitudeDeg: targetFix.longitudeDeg,
                            inboundCourseTrueDeg: inboundTrue,
                            legLengthNm: legNm,
                            rightTurns: holdRightTurns
                        )
                    )
                    isHoldPopoverPresented = false
                }
                .buttonStyle(.borderedProminent)
                .tint(PadFplPalette.activeLeg)
                .controlSize(.small)
                .disabled(fix == nil)
            }
        }
        .padding(14)
        .frame(minWidth: 270)
        .presentationCompactAdaptation(.popover)
    }

    private var routeNavLogSection: some View {
        let bodyR = controller.bodyParameters.renderRadiusMeters
        let isActiveSlot = (editingSlot == .active)
        let waypoints = isActiveSlot ? controller.flightPlanWaypoints : controller.waypoints(for: editingSlot)
        let activeIdx = isActiveSlot ? controller.activeWaypointIndex : -1
        let clampedActiveIdx = (isActiveSlot && waypoints.count >= 2)
            ? min(max(activeIdx, 1), waypoints.count - 1)
            : 0
        let ktas = max(controller.plannedCruiseKtas, 30.0)
        let fuelFlow = max(controller.plannedFuelFlowGph, 0.0)
        let baseDepartureDate: Date = {
            if let depUnix = controller.authoritativePlanRecord?.plan.departureSchedule.departureUtcUnix {
                let d = Date(timeIntervalSince1970: TimeInterval(depUnix))
                if d > Date() { return d }
            }
            return Date()
        }()

        // Precompute cumulative distances for 3:1 TOC / TOD markers.
        var cumDists: [Double] = []
        var runningNm = 0.0
        var legs: [RouteLegMetrics?] = []
        for idx in waypoints.indices {
            if idx > 0 {
                let leg = RouteLegMetrics.between(
                    lat1Deg: waypoints[idx - 1].latitudeDeg,
                    lon1Deg: waypoints[idx - 1].longitudeDeg,
                    lat2Deg: waypoints[idx].latitudeDeg,
                    lon2Deg: waypoints[idx].longitudeDeg,
                    radiusMeters: bodyR
                )
                runningNm += leg.distanceNauticalMiles
                legs.append(leg)
            } else {
                legs.append(nil)
            }
            cumDists.append(runningNm)
        }
        let totalNm = runningNm
        let depElevFt = (waypoints.first?.altitudeDatumM ?? 0.0) * 3.28084
        let destElevFt = (waypoints.last(where: { $0.kind == .airport })?.altitudeDatumM ?? waypoints.last?.altitudeDatumM ?? 0.0) * 3.28084
        let cruiseFt = Double(controller.plannedCruiseAltitudeFt)
        let tocNm: Double? = {
            guard controller.primaryBody == .earth, totalNm > 4.0, cruiseFt > depElevFt + 500.0 else { return nil }
            let d = (cruiseFt - depElevFt) / 1000.0 * 2.0
            return d > 0.5 && d < totalNm * 0.75 ? d : nil
        }()
        let todNm: Double? = {
            guard controller.primaryBody == .earth, totalNm > 4.0, cruiseFt > destElevFt + 1500.0 else { return nil }
            let distBeforeDest = (cruiseFt - (destElevFt + 1000.0)) / 1000.0 * 3.0
            let atNm = totalNm - distBeforeDest
            if let tocNm, atNm <= tocNm { return nil }
            return distBeforeDest > 0.5 && atNm > 0.5 && atNm < totalNm ? atNm : nil
        }()

        var cumMinutes = 0.0
        var rows: [PadNavLogRow] = []
        for (idx, wp) in waypoints.enumerated() {
            let leg = legs[idx]
            let prevCumNm = idx > 0 ? cumDists[idx - 1] : 0.0
            let curCumNm = cumDists[idx]
            let legEteMin = leg.map { ($0.distanceNauticalMiles / ktas) * 60.0 } ?? 0.0
            cumMinutes += legEteMin
            let magCourse: Double? = leg.map { l in
                let magVar = FlightPlanRustBridge.approxMagneticVariationDeg(
                    latDeg: waypoints[idx - 1].latitudeDeg,
                    lonDeg: waypoints[idx - 1].longitudeDeg
                )
                var m = (l.initialBearingTrueDeg - magVar).truncatingRemainder(dividingBy: 360.0)
                if m < 0 { m += 360.0 }
                return m
            }
            let isToc = idx > 0 && tocNm.map { $0 > prevCumNm && $0 <= curCumNm } == true
            let isTod = idx > 0 && todNm.map { $0 > prevCumNm && $0 <= curCumNm } == true
            rows.append(
                PadNavLogRow(
                    id: wp.id,
                    index: idx,
                    waypoint: wp,
                    isActive: isActiveSlot && idx == activeIdx,
                    isPast: isActiveSlot && waypoints.count >= 2 && idx + 1 < clampedActiveIdx && idx != activeIdx,
                    leg: leg,
                    magCourseDeg: magCourse,
                    legEteMinutes: legEteMin,
                    cumEteMinutes: cumMinutes,
                    etaUtc: baseDepartureDate.addingTimeInterval(cumMinutes * 60.0),
                    legFuelGal: (legEteMin / 60.0) * fuelFlow,
                    isTocLeg: isToc,
                    isTodLeg: isTod
                )
            )
        }

        let loadedProcedures = isActiveSlot ? [
            controller.activeDepartureProcedure,
            controller.activeArrivalProcedure,
            controller.activeApproachProcedure,
        ].compactMap { $0 } : []

        let slotTint: Color = switch editingSlot {
        case .standby: Self.standbyAmber
        case .alternate1, .alternate2: Self.alternateBlue
        case .active: PadFplPalette.activeLeg
        }

        return VStack(alignment: .leading, spacing: 6) {
            if isActiveSlot && controller.activePlanHasUnfiledLocalChanges {
                let diffs = controller.activePlanFiledDiffSummary
                HStack(spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(Self.standbyAmber)
                    VStack(alignment: .leading, spacing: 1) {
                        Text("UNFILED LOCAL CHANGES")
                            .font(.system(size: 10, weight: .heavy, design: .monospaced))
                            .foregroundStyle(Self.standbyAmber)
                        Text(diffs.isEmpty ? "Route differs from filed flight plan." : diffs.joined(separator: " · "))
                            .font(.system(size: 9.5, design: .monospaced))
                            .foregroundStyle(.secondary)
                            .lineLimit(2)
                    }
                    Spacer(minLength: 4)
                    Button("Amend →") {
                        selectedTab = .icaoForm
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(Self.standbyAmber)
                    .controlSize(.mini)
                    .font(.system(size: 9.5, weight: .bold))
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(Self.standbyAmber.opacity(0.14), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .strokeBorder(Self.standbyAmber.opacity(0.45), lineWidth: 0.9)
                )
            }

            if !isActiveSlot {
                HStack(spacing: 6) {
                    Image(systemName: editingSlot == .standby ? "arrow.triangle.branch" : "arrow.uturn.right.circle")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(slotTint)
                    Text("\(editingSlot.displayName.uppercased()) NAVLOG PREVIEW — Active route unchanged")
                        .font(.system(size: 10, weight: .heavy, design: .monospaced))
                        .foregroundStyle(slotTint)
                    Spacer()
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(slotTint.opacity(0.14), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }

            if isActiveSlot && controller.primaryBody == .earth && !waypoints.isEmpty {
                inFlightTacticalStrip
            }

            HStack {
                Text("WAYPOINT NAVLOG (°M · DIST · ETE / ETA · FUEL)")
                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                    .foregroundStyle(.secondary)
                Spacer()
                if isActiveSlot {
                    Text("Tap ALT/TURN to edit")
                        .font(.system(size: 9.5, weight: .medium))
                        .foregroundStyle(.tertiary)
                }
            }

            if !loadedProcedures.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(loadedProcedures) { proc in
                            HStack(spacing: 4) {
                                Text(proc.summaryLabel)
                                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                    .foregroundStyle(PadFplPalette.plannedRoute)
                                Button {
                                    controller.clearLoadedProcedure(kind: proc.kind)
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .font(.system(size: 10))
                                        .foregroundStyle(.secondary)
                                }
                                .buttonStyle(.plain)
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3.5)
                            .background(PadFplPalette.plannedRoute.opacity(0.14), in: Capsule())
                        }
                    }
                }
            }

            ForEach(rows) { row in
                let idx = row.index
                let wp = row.waypoint
                let isActive = row.isActive
                let isPast = row.isPast
                let leg = row.leg
                let wpSemanticColor: Color = (wp.kind == .airport) ? PadFplPalette.plannedRoute : PadFplPalette.waypoint
                let identColor: Color = isActive
                    ? PadFplPalette.activeLeg
                    : (isPast ? .secondary : .primary)
                let badgeFg: Color = isActive
                    ? PadFplPalette.activeLeg
                    : (isPast ? .secondary : wpSemanticColor)
                let altLabel = wp.effectiveAltitudeDisplayTag
                let turnLabel = wp.turnBadgeText
                let hasPilotEdit = wp.altitudeConstraint.isAssigned || wp.turnType != .flyBy || wp.turnDirection != .auto
                let primaryIdent = wp.icaoDefinition ?? wp.ident
                let defBadge = Self.icaoDefinitionBadge(for: wp)
                let coordSubtitle: String? = wp.icaoDefinition != nil
                    ? String(format: "%.4f°, %.4f°", wp.latitudeDeg, wp.longitudeDeg)
                    : nil

                Group {
                    if isCompactSheet {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 6) {
                                Text(isActive ? "▸\(String(format: "%02d", idx + 1))" : String(format: "%02d", idx + 1))
                                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                                    .foregroundStyle(isActive ? PadFplPalette.activeLeg : .secondary)
                                    .frame(width: 24, alignment: .trailing)

                                if wp.kind == .airport {
                                    Image(systemName: "airplane.circle.fill")
                                        .font(.system(size: 14, weight: .semibold))
                                        .foregroundStyle(isActive ? PadFplPalette.activeLeg : (isPast ? Color.secondary : PadFplPalette.plannedRoute))
                                        .frame(width: 22)
                                } else {
                                    Text(defBadge ?? wp.kind.badge)
                                        .font(.system(size: 9, weight: .heavy, design: .monospaced))
                                        .lineLimit(1)
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 2.5)
                                        .background(badgeFg.opacity(0.14), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                                        .foregroundStyle(badgeFg)
                                        .fixedSize()
                                }

                                VStack(alignment: .leading, spacing: 1) {
                                    Text(primaryIdent)
                                        .font(.system(size: 13, weight: .bold, design: .monospaced))
                                        .foregroundStyle(identColor)
                                        .lineLimit(1)
                                    if let coordSubtitle {
                                        Text(coordSubtitle)
                                            .font(.system(size: 9, design: .monospaced))
                                            .foregroundStyle(.secondary)
                                    }
                                }

                                Spacer(minLength: 4)

                                if let leg {
                                    VStack(alignment: .trailing, spacing: 1) {
                                        let crsStr = row.magCourseDeg.map { String(format: "%03.0f°M", $0) }
                                            ?? String(format: "%03.0f°T", leg.initialBearingTrueDeg)
                                        Text("\(crsStr) · \(String(format: "%.1f NM", leg.distanceNauticalMiles))")
                                            .font(.system(size: 10, weight: .semibold, design: .monospaced))
                                            .foregroundStyle(isActive ? PadFplPalette.activeLeg : (isPast ? .secondary : .primary))
                                        Text("\(Self.formatNavLogMinutes(row.legEteMinutes))/\(Self.formatNavLogMinutes(row.cumEteMinutes)) · \(Self.navLogUtcEtaFormatter.string(from: row.etaUtc)) · \(String(format: "%.1fG", row.legFuelGal))")
                                            .font(.system(size: 8.5, weight: .medium, design: .monospaced))
                                            .foregroundStyle(.secondary)
                                    }
                                    .lineLimit(1)
                                    .fixedSize()
                                } else {
                                    Text("ORIGIN")
                                        .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                        .foregroundStyle(.secondary)
                                        .fixedSize()
                                }

                                if isActiveSlot {
                                    Button(isActive ? "ACTIVE" : "DTO") {
                                        controller.activateDirectTo(waypointId: wp.id)
                                    }
                                    .buttonStyle(.bordered)
                                    .controlSize(.mini)
                                    .tint(isActive ? PadFplPalette.activeLeg : PadFplPalette.plannedRoute)
                                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                    .fixedSize()
                                }
                            }

                            HStack(spacing: 6) {
                                if row.isTocLeg {
                                    Text("TOC")
                                        .font(.system(size: 8.5, weight: .heavy, design: .monospaced))
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 1.5)
                                        .background(PadFplPalette.confirmed.opacity(0.18), in: Capsule())
                                        .foregroundStyle(PadFplPalette.confirmed)
                                }
                                if row.isTodLeg {
                                    Text("TOD")
                                        .font(.system(size: 8.5, weight: .heavy, design: .monospaced))
                                        .padding(.horizontal, 5)
                                        .padding(.vertical, 1.5)
                                        .background(Self.standbyAmber.opacity(0.20), in: Capsule())
                                        .foregroundStyle(Self.standbyAmber)
                                }
                                if !wp.airwayOrProcedureTag.isEmpty {
                                    Text(wp.airwayOrProcedureTag)
                                        .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                        .lineLimit(1)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(PadFplPalette.surfaceWell, in: Capsule())
                                        .foregroundStyle(.secondary)
                                }

                                if let mod = wp.routeModifier, !mod.isEmpty {
                                    Text(mod)
                                        .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                        .lineLimit(1)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Color.cyan.opacity(0.16), in: Capsule())
                                        .foregroundStyle(Color.cyan)
                                }

                                if let slc = wp.speedLevelChange, !slc.isEmpty {
                                    Text(slc)
                                        .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                        .lineLimit(1)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Self.standbyAmber.opacity(0.18), in: Capsule())
                                        .foregroundStyle(Self.standbyAmber)
                                }

                                if isActiveSlot {
                                    Button {
                                        editedNavLogWaypointItem = EditedRouteWaypointItem(waypointId: wp.id)
                                    } label: {
                                        HStack(spacing: 4) {
                                            if !altLabel.isEmpty {
                                                Text(altLabel)
                                            }
                                            if !turnLabel.isEmpty {
                                                Text(turnLabel)
                                                    .foregroundStyle(PadFplPalette.activeLeg)
                                            }
                                            if altLabel.isEmpty && turnLabel.isEmpty {
                                                Text("+ ALT/TURN")
                                            }
                                        }
                                        .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                        .lineLimit(1)
                                        .padding(.horizontal, 7)
                                        .padding(.vertical, 2.5)
                                        .background(
                                            hasPilotEdit ? PadFplPalette.confirmed.opacity(0.16) : PadFplPalette.surfaceWell,
                                            in: Capsule()
                                        )
                                        .foregroundStyle(
                                            hasPilotEdit
                                                ? PadFplPalette.confirmed
                                                : (altLabel.isEmpty && turnLabel.isEmpty ? .secondary : .primary)
                                        )
                                    }
                                    .buttonStyle(.plain)
                                }

                                Spacer(minLength: 0)
                            }
                            .padding(.leading, 30)
                        }
                    } else {
                        HStack(spacing: 8) {
                            Text(isActive ? "▸\(String(format: "%02d", idx + 1))" : String(format: "%02d", idx + 1))
                                .font(.system(size: 10, weight: .bold, design: .monospaced))
                                .foregroundStyle(isActive ? PadFplPalette.activeLeg : .secondary)
                                .frame(width: 26, alignment: .trailing)

                            if wp.kind == .airport {
                                Image(systemName: "airplane.circle.fill")
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(isActive ? PadFplPalette.activeLeg : (isPast ? Color.secondary : PadFplPalette.plannedRoute))
                                    .frame(width: 52)
                            } else {
                                Text(defBadge ?? wp.kind.badge)
                                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                    .lineLimit(1)
                                    .frame(width: 52)
                                    .padding(.vertical, 3)
                                    .background(badgeFg.opacity(0.14), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                                    .foregroundStyle(badgeFg)
                            }

                            VStack(alignment: .leading, spacing: 1) {
                                Text(primaryIdent)
                                    .font(.system(size: 13, weight: .bold, design: .monospaced))
                                    .foregroundStyle(identColor)
                                    .lineLimit(1)
                                if let coordSubtitle {
                                    Text(coordSubtitle)
                                        .font(.system(size: 9, design: .monospaced))
                                        .foregroundStyle(.secondary)
                                }
                            }
                            .frame(minWidth: 54, alignment: .leading)

                            if !wp.airwayOrProcedureTag.isEmpty {
                                Text(wp.airwayOrProcedureTag)
                                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                    .lineLimit(1)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(PadFplPalette.surfaceWell, in: Capsule())
                                    .foregroundStyle(.secondary)
                            }

                            if let mod = wp.routeModifier, !mod.isEmpty {
                                Text(mod)
                                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                    .lineLimit(1)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(Color.cyan.opacity(0.16), in: Capsule())
                                    .foregroundStyle(Color.cyan)
                            }

                            if let slc = wp.speedLevelChange, !slc.isEmpty {
                                Text(slc)
                                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                                    .lineLimit(1)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(Self.standbyAmber.opacity(0.18), in: Capsule())
                                    .foregroundStyle(Self.standbyAmber)
                            }

                            if isActiveSlot {
                                Button {
                                    editedNavLogWaypointItem = EditedRouteWaypointItem(waypointId: wp.id)
                                } label: {
                                    HStack(spacing: 4) {
                                        if !altLabel.isEmpty {
                                            Text(altLabel)
                                        }
                                        if !turnLabel.isEmpty {
                                            Text(turnLabel)
                                                .foregroundStyle(PadFplPalette.activeLeg)
                                        }
                                        if altLabel.isEmpty && turnLabel.isEmpty {
                                            Text("+ ALT/TURN")
                                        }
                                    }
                                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                    .lineLimit(1)
                                    .padding(.horizontal, 7)
                                    .padding(.vertical, 2.5)
                                    .background(
                                        hasPilotEdit ? PadFplPalette.confirmed.opacity(0.16) : PadFplPalette.surfaceWell,
                                        in: Capsule()
                                    )
                                    .foregroundStyle(
                                        hasPilotEdit
                                            ? PadFplPalette.confirmed
                                            : (altLabel.isEmpty && turnLabel.isEmpty ? .secondary : .primary)
                                    )
                                }
                                .buttonStyle(.plain)
                            }

                            if row.isTocLeg {
                                Text("TOC")
                                    .font(.system(size: 8.5, weight: .heavy, design: .monospaced))
                                    .padding(.horizontal, 5)
                                    .padding(.vertical, 1.5)
                                    .background(PadFplPalette.confirmed.opacity(0.18), in: Capsule())
                                    .foregroundStyle(PadFplPalette.confirmed)
                            }
                            if row.isTodLeg {
                                Text("TOD")
                                    .font(.system(size: 8.5, weight: .heavy, design: .monospaced))
                                    .padding(.horizontal, 5)
                                    .padding(.vertical, 1.5)
                                    .background(Self.standbyAmber.opacity(0.20), in: Capsule())
                                    .foregroundStyle(Self.standbyAmber)
                            }

                            Spacer(minLength: 4)

                            if let leg {
                                VStack(alignment: .trailing, spacing: 1) {
                                    let crsStr = row.magCourseDeg.map { String(format: "%03.0f°M", $0) }
                                        ?? String(format: "%03.0f°T", leg.initialBearingTrueDeg)
                                    Text("\(crsStr) · \(String(format: "%.1f NM", leg.distanceNauticalMiles))")
                                        .font(.system(size: 10.5, weight: .semibold, design: .monospaced))
                                        .foregroundStyle(isActive ? PadFplPalette.activeLeg : (isPast ? .secondary : .primary))
                                    Text("\(Self.formatNavLogMinutes(row.legEteMinutes))/\(Self.formatNavLogMinutes(row.cumEteMinutes)) · \(Self.navLogUtcEtaFormatter.string(from: row.etaUtc)) · \(String(format: "%.1fG", row.legFuelGal))")
                                        .font(.system(size: 9, weight: .medium, design: .monospaced))
                                        .foregroundStyle(.secondary)
                                }
                                .lineLimit(1)
                                .fixedSize()
                            } else {
                                Text("ORIGIN")
                                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                    .foregroundStyle(.secondary)
                                    .fixedSize()
                            }

                            if isActiveSlot {
                                Button(isActive ? "ACTIVE" : "DTO") {
                                    controller.activateDirectTo(waypointId: wp.id)
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.mini)
                                .tint(isActive ? PadFplPalette.activeLeg : PadFplPalette.plannedRoute)
                                .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                .fixedSize()
                            }
                        }
                    }
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(
                    isActive
                        ? Color(.sRGB, red: 0.28, green: 0.08, blue: 0.30, opacity: 0.72)
                        : PadTheme.control.opacity(0.55),
                    in: RoundedRectangle(cornerRadius: 11, style: .continuous)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 11, style: .continuous)
                        .strokeBorder(isActive ? PadFplPalette.activeLeg.opacity(0.75) : .clear, lineWidth: 1)
                )
            }
        }
        .padding(12)
        .padSheetSectionSurface(cornerRadius: 16)
    }

    @ViewBuilder
    private var destinationRunwaySection: some View {
        if let dest = controller.destinationAirportWaypoint, !dest.runways.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("Arrival Runway (\(dest.ident))")
                        .font(.caption.weight(.bold))
                        .foregroundStyle(.secondary)
                    Spacer()
                    Button {
                        orbit = OrbitCameraState(
                            latitude: dest.latitudeDeg,
                            longitude: dest.longitudeDeg,
                            zoom: 13.6,
                            pitchDeg: 66.0,
                            bearingDeg: orbit.bearingDeg
                        )
                        primaryMode = .map
                        dismiss()
                    } label: {
                        Label("Inspect 3D Threshold", systemImage: "view.3d")
                            .font(.caption.weight(.semibold))
                    }
                    .buttonStyle(.bordered)
                    .tint(PadFplPalette.plannedRoute)
                    .controlSize(.small)
                }

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(dest.runways, id: \.self) { rwy in
                            let selected = (controller.destinationRunway == rwy)
                            Button("RWY \(rwy)") {
                                controller.selectDestinationRunway(rwy)
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                            .tint(selected ? PadFplPalette.plannedRoute : .secondary)
                            .font(.caption.monospaced().bold())
                        }
                    }
                }
            }
            .padding(12)
            .padSheetSectionSurface(cornerRadius: 16)
        }
    }

    private func applyCorridorBookmarkToActive(_ bm: NavigationBookmark) {
        if !bm.routeCodes.isEmpty {
            controller.setFlightPlanCodes(bm.routeCodes)
        }
        if bm.id == "kjac_ils_z_19" {
            let approaches = controller.availableCifpProcedures(forAirport: "KJAC", kind: .approach)
            if let ilsz = approaches.first(where: {
                $0.procedureIdent == "I19-Z" || $0.procedureIdent == "I19Z" || $0.humanTitle.contains("ILS Z")
            }) {
                let via = ilsz.enrouteOrFeederTransitions.first(where: { $0.ident == "MOSSS" })?.ident
                    ?? ilsz.enrouteOrFeederTransitions.first(where: { $0.ident == "TOCUD" })?.ident
                    ?? ilsz.enrouteOrFeederTransitions.first?.ident
                _ = controller.applyCifpProcedure(
                    ilsz,
                    enrouteOrFeederTransitionIdent: via,
                    includeMissedApproach: true
                )
                if let plateDesc = controller.resolvePlateDescriptor(for: ilsz) {
                    _ = controller.pinPlateToMap(
                        plateDesc,
                        procedure: ilsz,
                        enrouteOrFeederTransitionIdent: via
                    )
                } else {
                    controller.clearPinnedMapPlate()
                }
            }
        }
        orbit = bm.state
        primaryMode = .map
    }

    private var corridorBookmarksSection: some View {
        let bookmarks = NavigationBookmark.forPrimaryBody(controller.primaryBody)
        return DisclosureGroup(isExpanded: $isCorridorsExpanded) {
            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                ForEach(bookmarks) { bm in
                    Button {
                        if !controller.flightPlanWaypoints.isEmpty && !bm.routeCodes.isEmpty {
                            pendingBookmark = bm
                            isBookmarkActionPresented = true
                        } else {
                            applyCorridorBookmarkToActive(bm)
                        }
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(bm.title)
                                .font(.caption.monospaced().bold())
                                .foregroundStyle(.primary)
                                .lineLimit(1)
                            Text(bm.subtitle)
                                .font(.system(size: 9.5))
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(10)
                        .background(PadFplPalette.surfaceWell, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.top, 8)
        } label: {
            Text("OPERATIONAL CORRIDORS & MULTI-TYPE ROUTES")
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .foregroundStyle(.secondary)
        }
        .padding(12)
        .padSheetSectionSurface(cornerRadius: 16)
    }

    @ViewBuilder
    private var flightLifecycleAndAircraftStrip: some View {
        let vehicle = controller.selectedUserVehicle
        let hasRoute = controller.flightPlanWaypoints.count >= 2
        let matchingRecord = controller.activeMatchingFlightPlanRecord()
        let pic = controller.pilotProfile.contact
        let picIncomplete = pic.fullName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || pic.phone.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty

        let statusBadge: (label: String, tint: Color) = {
            if let rec = matchingRecord, case let .filed(meta) = rec.filing {
                switch meta.status {
                case .overdue: return ("SAR ACTIVE", PadFplPalette.destructive)
                case .active: return ("ACTIVE", PadFplPalette.confirmed)
                case .proposed: return ("FILED", PadFplPalette.plannedRoute)
                case .closed: return ("CLOSED", .secondary)
                case .cancelled: return ("CANCELLED", .secondary)
                }
            }
            if controller.activeBriefing != nil {
                return ("BRIEFED", PadTheme.accent)
            }
            return ("DRAFT", .secondary)
        }()

        let etdPillText: String = {
            guard let depUnix = controller.authoritativePlanRecord?.plan.departureSchedule.departureUtcUnix else {
                return "ETD --"
            }
            let d = Date(timeIntervalSince1970: TimeInterval(depUnix))
            return "ETD \(Self.navLogUtcEtaFormatter.string(from: d))"
        }()

        let aircraftAndBadge = HStack(spacing: 8) {
            Menu {
                ForEach(controller.userVehicles) { v in
                    Button {
                        if let uuid = UUID(uuidString: v.id) {
                            controller.selectAircraft(id: uuid)
                        }
                    } label: {
                        Label(
                            "\(v.identity.registration) · \(v.identity.aircraftType.displayCode)",
                            systemImage: v.id == vehicle.id ? "checkmark" : "airplane"
                        )
                    }
                }
                Divider()
                Button {
                    isVehicleSheetPresented = true
                } label: {
                    Label("Manage Aircraft…", systemImage: "slider.horizontal.3")
                }
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: "airplane")
                        .font(.system(size: 11, weight: .semibold))
                    Text("\(vehicle.identity.registration) · \(vehicle.identity.aircraftType.displayCode)")
                        .font(.system(size: 11.5, weight: .bold, design: .monospaced))
                        .lineLimit(1)
                    Image(systemName: "chevron.down")
                        .font(.system(size: 9, weight: .bold))
                        .foregroundStyle(.secondary)
                }
                .fixedSize()
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(PadFplPalette.surfaceWell, in: Capsule())
            }
            .buttonStyle(.plain)

            if hasRoute {
                Text(statusBadge.label)
                    .font(.system(size: 9.5, weight: .heavy, design: .monospaced))
                    .lineLimit(1)
                    .fixedSize()
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background(statusBadge.tint.opacity(0.18), in: Capsule())
                    .foregroundStyle(statusBadge.tint)
            }

            Button {
                selectedTab = .icaoForm
            } label: {
                HStack(spacing: 3) {
                    Image(systemName: "clock")
                        .font(.system(size: 9, weight: .semibold))
                    Text(etdPillText)
                        .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                        .lineLimit(1)
                }
                .fixedSize()
                .padding(.horizontal, 8)
                .padding(.vertical, 4)
                .background(PadFplPalette.surfaceWell, in: Capsule())
                .foregroundStyle(.secondary)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Edit Estimated Time of Departure in ICAO Form")
        }

        let routeActionButtons = HStack(spacing: 6) {
            Button {
                if BriefingSettingsStore().needsSignIn {
                    isAccountSheetPresented = true
                    return
                }
                Task { @MainActor in
                    if let bundle = await controller.requestCurrentRouteBriefing() {
                        onBriefingLoaded(bundle)
                        dismiss()
                    }
                }
            } label: {
                HStack(spacing: 4) {
                    if controller.isFetchingBriefing {
                        ProgressView().controlSize(.mini)
                    } else {
                        Image(systemName: controller.activeBriefing == nil ? "doc.text" : "doc.text.fill")
                            .font(.system(size: 11, weight: .semibold))
                    }
                    Text(controller.activeBriefing == nil ? "Brief" : "Re-brief")
                        .font(.caption.bold())
                        .lineLimit(1)
                }
                .fixedSize()
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .disabled(controller.isFetchingBriefing)

            if controller.activeBriefing != nil {
                Menu {
                    Button {
                        controller.setBriefingOverlayVisible(!controller.briefingOverlayVisible)
                    } label: {
                        Label(
                            controller.briefingOverlayVisible ? "Hide Briefing on Map" : "Show Briefing on Map",
                            systemImage: controller.briefingOverlayVisible ? "eye.slash" : "eye"
                        )
                    }
                    Button(role: .destructive) {
                        controller.clearActiveBriefing()
                    } label: {
                        Label("Clear Briefing", systemImage: "xmark.circle")
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                        .font(.subheadline)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            Button {
                if matchingRecord == nil {
                    _ = try? controller.ensureActiveFlightPlanRecord()
                }
                selectedTab = .icaoForm
            } label: {
                Label(matchingRecord == nil ? "File" : "Manage", systemImage: "paperplane")
                    .font(.caption.bold())
                    .lineLimit(1)
                    .fixedSize()
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.small)
            .tint(PadFplPalette.plannedRoute)
        }

        VStack(alignment: .leading, spacing: 10) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    aircraftAndBadge
                    Spacer(minLength: 4)
                    if hasRoute {
                        routeActionButtons
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        aircraftAndBadge
                        Spacer(minLength: 0)
                    }
                    if hasRoute {
                        HStack(spacing: 6) {
                            routeActionButtons
                            Spacer(minLength: 0)
                        }
                    }
                }
            }

            if hasRoute && picIncomplete {
                Button {
                    isPilotSheetPresented = true
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "person.text.rectangle")
                            .font(.caption2)
                        Text("Complete Pilot Profile (name & phone) before filing")
                            .font(.caption2.weight(.semibold))
                        Spacer()
                        Image(systemName: "chevron.right")
                            .font(.caption2)
                    }
                    .foregroundStyle(.orange)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(Color.orange.opacity(0.12), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                }
                .buttonStyle(.plain)
            }
        }
        .padding(12)
        .padSheetSectionSurface(cornerRadius: 16)
    }
}

/// Multi-Source Surveillance (`Internet ADS-B` + `Hardware GDL-90` + `Garmin Connext Panel`),
/// Ownship ADS-B Detection/Omission, Panel Flight Plan Transfer, and Earth Vertical Datum sheet.
struct PadReceiverAndDatumSheet: View {
    @Bindable var controller: FlightDeckController
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let st = controller.panelStatus

        return NavigationStack {
            Form {
                if controller.primaryBody == .earth {
                    Section("Multi-Source Surveillance (world-surveillance)") {
                        HStack {
                            Label("Active Fused Targets", systemImage: "dot.radiowaves.left.and.right")
                                .font(.subheadline.weight(.semibold))
                            Spacer()
                            Text("\(max(st.totalTracks - st.omittedOwnshipTracks - st.dedupedGhostTracks, 0)) shown · \(st.dedupedGhostTracks) deduped · \(st.omittedOwnshipTracks) own omitted")
                                .font(.caption.monospaced().bold())
                                .foregroundStyle(PadTheme.value)
                        }

                        HStack(spacing: 8) {
                            sourceCountBadge(label: "PNL", count: st.panelTracks, active: controller.isGarminAccessoryConnected || controller.isConnextConnected || st.panelTracks > 0)
                            sourceCountBadge(label: "GDL-90", count: st.hardwareAdsbTracks, active: controller.isGdl90Listening || st.hardwareAdsbTracks > 0)
                            sourceCountBadge(label: "INTERNET", count: st.internetAdsbTracks, active: controller.internetAdsbEnabled || st.internetAdsbTracks > 0)
                            sourceCountBadge(label: "DEDUP", count: st.dedupedGhostTracks, active: st.dedupedGhostTracks > 0)
                            sourceCountBadge(label: "MULTI", count: st.multiSourceTracks, active: st.multiSourceTracks > 0)
                        }
                        .padding(.vertical, 2)

                        Toggle(
                            isOn: Binding(
                                get: { controller.garminAccessoryEnabled },
                                set: { controller.setGarminAccessoryEnabled($0) }
                            )
                        ) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Garmin Panel (Bluetooth / USB ExternalAccessory)")
                                    .font(.subheadline.weight(.semibold))
                                Text("\(controller.connectedAccessorySummary) · \(controller.garminProtocolIdentifier)")
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(PadTheme.label)
                            }
                        }
                        .tint(PadTheme.active)

                        Toggle(
                            isOn: Binding(
                                get: { controller.isGdl90Listening },
                                set: { _ in controller.toggleGdl90Listener() }
                            )
                        ) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Hardware ADS-B Receiver (GDL-90 UDP :\(String(controller.gdl90Port)))")
                                    .font(.subheadline.weight(.semibold))
                                Text("Sentry, Stratux, Garmin GDL 50/52, SkyEcho — fuses concurrently with Panel & Internet")
                                    .font(.caption2)
                                    .foregroundStyle(PadTheme.label)
                            }
                        }
                        .tint(PadTheme.active)

                        Toggle(
                            isOn: Binding(
                                get: { controller.cockpitFeedStreamEnabled },
                                set: { controller.setCockpitFeedStreamEnabled($0) }
                            )
                        ) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Stream to Vision Pro (Cockpit Feed)")
                                    .font(.subheadline.weight(.semibold))
                                let feedText = cockpitFeedEmitterBadgeText
                                Text(feedText)
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(controller.cockpitFeedPeerCount > 0 ? PadTheme.active : PadTheme.label)
                            }
                        }
                        .tint(PadTheme.active)

                        Toggle(
                            isOn: Binding(
                                get: { controller.internetAdsbEnabled },
                                set: { controller.setInternetAdsbEnabled($0, persist: true) }
                            )
                        ) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Internet ADS-B Feed (adsb.lol / adsb.fi)")
                                    .font(.subheadline.weight(.semibold))
                                Text(controller.internetAdsbStatus)
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(PadTheme.label)
                            }
                        }
                        .tint(PadTheme.active)

                        if controller.internetAdsbEnabled {
                            Stepper(
                                "Internet Query Radius: \(controller.internetAdsbRadiusNm) NM",
                                value: $controller.internetAdsbRadiusNm,
                                in: 20...200,
                                step: 20
                            )
                            .font(.caption.monospaced())
                        }
                    }

                    Section("SVS Attitude & Garmin GNSS / Own IMU Fusion") {
                        HStack {
                            Label("Active Nav · Attitude", systemImage: "gyroscope")
                                .font(.subheadline.weight(.semibold))
                            Spacer()
                            Text(st.svsSensorBadgeText)
                                .font(.caption.monospaced().bold())
                                .foregroundStyle(PadTheme.active)
                        }

                        Picker("SVS Attitude Mode", selection: $controller.attitudeFusionMode) {
                            ForEach(SvsAttitudeFusionMode.allCases) { mode in
                                Text(mode.shortTitle).tag(mode)
                            }
                        }
                        .pickerStyle(.segmented)

                        HStack(spacing: 10) {
                            Button {
                                _ = controller.cageAttitudeZero()
                            } label: {
                                Label(
                                    st.mountCaged ? "Re-Cage Pitch & Roll (0°)" : "Zero Pitch & Roll (Cage 0°)",
                                    systemImage: "level"
                                )
                                .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(PadTheme.commanded)
                            .controlSize(.small)

                            if st.mountCaged {
                                Button("Reset Mount") {
                                    controller.resetAttitudeCage()
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                                .tint(PadTheme.label)
                            }
                        }

                        Toggle(
                            "Internal iPad GPS & Barometer Fallback",
                            isOn: $controller.allowDeviceGnssFallback
                        )
                        .tint(PadTheme.active)

                        Text(controller.attitudeFusionMode.detailSubtitle)
                            .font(.caption2)
                            .foregroundStyle(PadTheme.label)
                    }

                    Section("Ownship ADS-B Detection & Omission") {
                        Toggle(
                            "Omit Ownship ADS-B Shadow",
                            isOn: Binding(
                                get: { controller.omitOwnshipAdsb },
                                set: { controller.setOwnshipAdsbFilter(omit: $0) }
                            )
                        )
                        .tint(PadTheme.commanded)

                        HStack {
                            Text("Detected Identity")
                            Spacer()
                            Text(st.ownshipBadgeText)
                                .font(.caption.monospaced().bold())
                                .foregroundStyle(st.ownshipIcaoHex.isEmpty && st.ownshipCallsign.isEmpty ? PadTheme.label : PadTheme.active)
                        }

                        HStack(spacing: 8) {
                            TextField(
                                "Manual Tail or ICAO24 (e.g. N9758H or AD99B0)",
                                text: $controller.manualOwnshipFilter
                            )
                            .font(.caption.monospaced())
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled()
                            .onSubmit {
                                controller.setOwnshipAdsbFilter(
                                    omit: controller.omitOwnshipAdsb,
                                    manualQuery: controller.manualOwnshipFilter
                                )
                            }

                            Button("Apply") {
                                controller.setOwnshipAdsbFilter(
                                    omit: controller.omitOwnshipAdsb,
                                    manualQuery: controller.manualOwnshipFilter
                                )
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                            .tint(PadTheme.commanded)
                        }

                        Text("Automatically reads Mode-S ICAO24 & callsign from Garmin Panel (svc 0x30 slot 0) or GDL-90 (0x0A), or computes 24-bit Mode-S from US N-number.")
                            .font(.caption2)
                            .foregroundStyle(PadTheme.label)
                    }

                    Section("Garmin Panel Flight Plan Sync & TCP Relay") {
                        HStack {
                            Text("Panel Handshake")
                            Spacer()
                            Text(
                                st.panelModel.isEmpty
                                    ? "\(st.panelPhase)\(st.panelAuthenticated ? " · Auth OK" : "")"
                                    : "\(st.panelModel) (\(st.panelFirmware)) · \(st.panelAuthenticated ? "Auth OK" : st.panelPhase)"
                            )
                            .font(.caption.monospaced().bold())
                            .foregroundStyle(st.panelAuthenticated ? PadTheme.active : PadTheme.label)
                        }

                        Toggle("Auto-Sync Panel Direct-To & Route", isOn: $controller.autoSyncPanelRoute)
                            .tint(PadTheme.active)

                        HStack {
                            Text("Panel Telemetry")
                            Spacer()
                            let fmtTag = st.panelAhrsFormatHex.isEmpty ? "" : " (\(st.panelAhrsFormatHex))"
                            Text("RX \(st.panelConnextRecords) · NMEA \(st.panelNmeaRxCount) · AHRS \(st.panelAhrsRxCount)\(fmtTag) · 0x30 \(st.panelTrafficRxCount) · FPL \(st.panelRouteRxCount)/\(st.panelRouteTxCount)")
                                .font(.caption2.monospaced())
                                .foregroundStyle(st.panelRegistrationSent ? PadTheme.value : PadTheme.label)
                                .lineLimit(2)
                                .multilineTextAlignment(.trailing)
                        }

                        HStack {
                            Text("Panel Route")
                            Spacer()
                            Text(st.panelRoutePreview)
                                .font(.caption.monospaced())
                                .foregroundStyle(PadTheme.value)
                                .lineLimit(1)
                        }

                        if let dep = st.panelDepartureTag {
                            HStack {
                                Text("Panel SID")
                                Spacer()
                                Text(dep).font(.caption.monospaced().bold()).foregroundStyle(PadTheme.commanded)
                            }
                        }
                        if let arr = st.panelArrivalTag {
                            HStack {
                                Text("Panel STAR")
                                Spacer()
                                Text(arr).font(.caption.monospaced().bold()).foregroundStyle(PadTheme.commanded)
                            }
                        }
                        if let app = st.panelApproachTag {
                            HStack {
                                Text("Panel Approach")
                                Spacer()
                                Text(app).font(.caption.monospaced().bold()).foregroundStyle(PadTheme.commanded)
                            }
                        }

                        if !st.panelLastFpnRaw.isEmpty {
                            Text("RX: \(st.panelLastFpnRaw)")
                                .font(.system(size: 10, design: .monospaced))
                                .foregroundStyle(PadTheme.label)
                                .lineLimit(2)
                        }
                        if !st.panelLastTxFpnRaw.isEmpty {
                            Text("TX: \(st.panelLastTxFpnRaw)")
                                .font(.system(size: 10, design: .monospaced))
                                .foregroundStyle(PadTheme.commanded)
                                .lineLimit(2)
                        }

                        Picker("Panel FPN Upload Format", selection: $controller.panelTransferMode) {
                            ForEach(PanelFlightPlanTransferMode.allCases) { mode in
                                Text(mode.rawValue).tag(mode)
                            }
                        }
                        .pickerStyle(.segmented)

                        HStack(spacing: 10) {
                            Button {
                                _ = controller.getPlanFromPanel()
                            } label: {
                                Label("Get Plan from Panel", systemImage: "square.and.arrow.down")
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(PadTheme.commanded)
                            .controlSize(.small)

                            Button {
                                _ = controller.sendPlanToPanel()
                            } label: {
                                let confirmed = controller.panelSyncNote.hasPrefix("Panel confirmed")
                                Label(
                                    confirmed ? "Confirmed on Panel" : "Send Plan to Panel",
                                    systemImage: confirmed ? "checkmark.circle.fill" : "square.and.arrow.up"
                                )
                                    .frame(maxWidth: .infinity)
                            }
                            .disabled(controller.flightPlanWaypoints.isEmpty)
                            .buttonStyle(.borderedProminent)
                            .tint(controller.panelSyncNote.hasPrefix("Panel confirmed") ? PadTheme.active : PadTheme.plan)
                            .controlSize(.small)
                        }

                        if !controller.panelSyncNote.isEmpty {
                            let isConfirmed = controller.panelSyncNote.hasPrefix("Panel confirmed")
                            let isWarning = controller.panelSyncNote.contains("connect")
                                || controller.panelSyncNote.contains("incomplete")
                                || controller.panelSyncNote.contains("Failed")
                                || controller.panelSyncNote.contains("Unable")
                            HStack(spacing: 6) {
                                Image(systemName: isConfirmed ? "checkmark.seal.fill" : (isWarning ? "exclamationmark.triangle.fill" : "paperplane.fill"))
                                    .font(.caption2)
                                Text(controller.panelSyncNote)
                                    .font(.caption2.monospaced())
                            }
                            .foregroundStyle(isConfirmed ? PadTheme.active : (isWarning ? PadTheme.caution : PadTheme.commanded))
                        }

                        Text("Spec: Connext `FPN/RI` sends lateral fixes (`:F:`) or GFP procedures (`:D:/:A:/:AP:`). Altitude constraints & turn types remain local to EFB; GPS 175 rejects procedures that differ from panel NavData.")
                            .font(.caption2)
                            .foregroundStyle(PadTheme.label)

                        VStack(alignment: .leading, spacing: 6) {
                            Toggle("Auto-connect Simulate on Wi-Fi", isOn: $controller.autoConnectSimulator)
                                .font(.caption)
                            if let extName = controller.externalSimLabel, controller.externalSimPacketsReceived > 0 {
                                Label(
                                    "Receiving \(extName) on UDP :\(String(controller.xplaneUdpPort)) (\(controller.externalSimPacketsReceived) msgs)",
                                    systemImage: "dot.radiowaves.left.and.right"
                                )
                                .font(.caption2.monospaced())
                                .foregroundStyle(PadTheme.active)
                            }
                            if controller.discoveredSimulators.isEmpty {
                                Text("Listening on Wi-Fi UDP :63093 (Simulate) & :\(String(controller.xplaneUdpPort)) (X-Plane / MSFS)…")
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(PadTheme.label)
                            } else {
                                ForEach(controller.discoveredSimulators) { sim in
                                    Button {
                                        controller.connectDiscoveredSimulator(sim)
                                    } label: {
                                        HStack {
                                            VStack(alignment: .leading, spacing: 2) {
                                                Text("\(sim.host) — \(sim.vehicle)")
                                                    .font(.caption.bold())
                                                Text(
                                                    sim.connextPort > 0
                                                        ? "\(sim.address):\(String(sim.connextPort)) · GDL-90 :\(String(sim.gdl90Port))"
                                                        : "\(sim.address) · UDP :\(String(sim.gdl90Port)) / :\(String(controller.xplaneUdpPort))"
                                                )
                                                    .font(.caption2.monospaced())
                                                    .foregroundStyle(PadTheme.label)
                                            }
                                            Spacer()
                                            let isCurrent = sim.connextPort > 0
                                                ? (controller.isConnextConnected
                                                    && controller.connextHost == sim.address
                                                    && controller.connextPort == sim.connextPort)
                                                : (controller.sourceMode == .gdl90LiveUdp
                                                    && (controller.connectedSimulatorLabel ?? "").hasPrefix(sim.host))
                                            Text(isCurrent ? "Connected" : "Connect")
                                                .font(.caption2.bold())
                                                .foregroundStyle(isCurrent ? PadTheme.active : PadTheme.plan)
                                        }
                                        .padding(.vertical, 4)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }

                        HStack {
                            TextField("Connext TCP Relay Host", text: $controller.connextHost)
                                .font(.caption.monospaced())
                            Button(controller.isConnextConnected ? "Disconnect" : "Connect :\(String(controller.connextPort))") {
                                controller.toggleConnextConnection()
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                            .tint(controller.isConnextConnected ? PadTheme.caution : PadTheme.active)
                        }
                    }
                }

                Section("GCS Link Authority & Telemetry Source") {
                    Picker("GCS Link Family", selection: Binding(
                        get: { controller.gcsState.receiverFamily },
                        set: { controller.selectReceiverFamily($0) }
                    )) {
                        ForEach(AvionicsReceiverFamily.allCases) { fam in
                            Label(fam.rawValue, systemImage: fam.symbolName).tag(fam)
                        }
                    }

                    Picker("Telemetry Profile", selection: $controller.sourceMode) {
                        Text(TelemetrySourceMode.connextLiveTcp.title).tag(TelemetrySourceMode.connextLiveTcp)
                        Text(TelemetrySourceMode.gdl90LiveUdp.title).tag(TelemetrySourceMode.gdl90LiveUdp)
                    }
                }

                if controller.primaryBody == .earth {
                    Section("Earth Vertical Altitude Datum") {
                        Picker("Altitude Datum", selection: Binding(
                            get: { controller.earthVerticalDatum },
                            set: { controller.setEarthVerticalDatum($0) }
                        )) {
                            ForEach(EarthVerticalDatum.allCases) { datum in
                                VStack(alignment: .leading) {
                                    Text(datum.title)
                                    Text(datum.subtitle)
                                        .font(.caption2)
                                        .foregroundStyle(PadTheme.label)
                                }
                                .tag(datum)
                            }
                        }
                        .pickerStyle(.inline)
                    }
                }
            }
            .navigationTitle("Surveillance, Panel & Datum")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }

    private var cockpitFeedEmitterBadgeText: String {
        if !controller.cockpitFeedStreamEnabled {
            return "Off"
        }
        let cf = controller.cockpitFeedSummary
        let peers = controller.cockpitFeedPeerCount
        if peers > 0 {
            return "Streaming to \(peers) Vision Pro · \(cf.txPackets) pkts · ChaCha20-Poly1305"
        }
        if !cf.hasKey {
            return "Sign in to derive automatic E2EE feed key"
        }
        return "Searching for same-account Vision Pro (_sokoly-feed._udp)…"
    }

    private func sourceCountBadge(label: String, count: Int, active: Bool) -> some View {
        VStack(spacing: 2) {
            Text(label)
                .font(.system(size: 8.5, weight: .bold, design: .monospaced))
                .foregroundStyle(active ? PadTheme.active : PadTheme.label)
                .lineLimit(1)
                .minimumScaleFactor(0.75)
            Text("\(count)")
                .font(.system(size: 13, weight: .heavy, design: .monospaced))
                .foregroundStyle(active ? PadTheme.value : PadTheme.disabled)
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 6)
        .background(
            active ? PadTheme.active.opacity(0.14) : PadTheme.control.opacity(0.65),
            in: RoundedRectangle(cornerRadius: 8, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(active ? PadTheme.active.opacity(0.45) : PadTheme.separator, lineWidth: 1)
        )
    }
}
