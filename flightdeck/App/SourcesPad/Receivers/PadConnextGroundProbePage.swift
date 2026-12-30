#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// Dev/staging-only guided cockpit runner and read-only capability sweep UI.
struct PadConnextGroundProbePage: View {
    let controller: FlightDeckController
    @State private var shareRawURL: URL?
    @State private var showBaselineChannels = false

    private let quickMarkers = ["Baro +0.30", "Baro back", "Hold loaded", "OBS/CRS", "Bump"]

    var body: some View {
        let logger = controller.connextDevLogger
        let runner = controller.connextGroundProbe
        let activeRawURL = shareRawURL ?? logger.rawCaptureFileURL ?? logger.listRawCaptureURLs().first
        let isLinkReady = (controller.isGarminAccessoryConnected || controller.isConnextConnected)
            && controller.panelStatus.panelAuthenticated

        ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                statusCard(logger: logger, runner: runner, activeRawURL: activeRawURL, isLinkReady: isLinkReady)
                if !runner.groupSummaries.isEmpty || runner.isRunningAutoSweep {
                    sweepResultsCard(runner: runner)
                }
                checklistCard(runner: runner)
                quickMarkersCard(runner: runner)
                discoveredChannelsCard(logger: logger)
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
        }
        .padReadableGrey()
        .navigationTitle("Ground test probe")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            logger.flushRawCapture()
            logger.refreshObservedChannels()
            shareRawURL = logger.rawCaptureFileURL ?? logger.listRawCaptureURLs().first
        }
        .onChange(of: logger.rawCaptureFileURL) { _, url in
            shareRawURL = url ?? logger.listRawCaptureURLs().first
        }
        .onDisappear {
            logger.flushRawCapture()
        }
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if let url = activeRawURL, FileManager.default.fileExists(atPath: url.path) {
                    ShareLink(item: url) {
                        Label("Share raw", systemImage: "square.and.arrow.up")
                    }
                }
                if let logURL = logger.logFileURL, FileManager.default.fileExists(atPath: logURL.path) {
                    ShareLink(item: logURL) {
                        Label("Share log", systemImage: "doc.text")
                    }
                }
            }
        }
    }

    private func statusCard(
        logger: ConnextDevWireLogger,
        runner: ConnextDevGroundProbeRunner,
        activeRawURL: URL?,
        isLinkReady: Bool
    ) -> some View {
        let capsCount = logger.advertisedCaps.count
        let phase = controller.panelStatus.panelPhase
        let rawSizeText = ByteCountFormatter.string(fromByteCount: Int64(logger.rawCaptureBytes), countStyle: .file)

        return VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            HStack(spacing: PadStyle.Space.small) {
                Image(systemName: isLinkReady ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                    .foregroundStyle(isLinkReady ? PadTheme.active : PadTheme.caution)
                Text(isLinkReady ? "Panel link authenticated" : "Waiting for authenticated panel link")
                    .font(.padBody.weight(.semibold))
                    .foregroundStyle(PadTheme.value)
                Spacer(minLength: PadStyle.Space.small)
                Text("\(capsCount) CAPS")
                    .font(.padCode)
                    .foregroundStyle(PadTheme.label)
            }

            Text("Phase: \(phase) · Raw: \(activeRawURL?.lastPathComponent ?? "pending next packet") (\(logger.rawCaptureRecords) recs, \(rawSizeText))")
                .font(.padNote)
                .foregroundStyle(PadTheme.label)

            if !isLinkReady {
                Text("Connect the panel to run live read-only probes. You can still start a clean file or mark steps here.")
                    .font(.padNote)
                    .foregroundStyle(PadTheme.caution)
            }

            if !runner.sweepProgressText.isEmpty {
                Text(runner.sweepProgressText)
                    .font(.padDetail)
                    .foregroundStyle(runner.isRunningAutoSweep ? PadTheme.accent : PadTheme.active)
            }

            HStack(spacing: PadStyle.Space.small) {
                if runner.isRunningAutoSweep {
                    Button("Stop sweep", role: .destructive) {
                        runner.stopAutoSweep(controller: controller)
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                } else {
                    Button("Run auto-probe") {
                        runner.runAutoCapsSweep(controller: controller)
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                }

                Button("New capture file") {
                    runner.startCleanTestSession(controller: controller)
                    shareRawURL = nil
                }
                .buttonStyle(.bordered)
                .controlSize(.small)

                Button("Poll FPL") {
                    logger.recordMarker("MANUAL_POLL_FPL")
                    _ = controller.requestPanelFlightPlanPoll()
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padCard(padding: PadStyle.Space.medium)
    }

    private func sweepResultsCard(runner: ConnextDevGroundProbeRunner) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            HStack(spacing: PadStyle.Space.small) {
                Text("Auto-probe group results")
                    .font(.padBody.weight(.semibold))
                    .foregroundStyle(PadTheme.value)
                Spacer(minLength: PadStyle.Space.small)
                if runner.isRunningAutoSweep {
                    ProgressView()
                        .controlSize(.small)
                }
            }
            ForEach(runner.groupSummaries) { item in
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(item.title) · \(item.packetsSent) pkts")
                        .font(.padDetail.weight(.medium))
                        .foregroundStyle(PadTheme.value)
                    Text(item.summary)
                        .font(.padCode)
                        .foregroundStyle(item.newChannels.isEmpty && item.changedChannels.isEmpty ? PadTheme.label : PadTheme.active)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padCard(padding: PadStyle.Space.medium)
    }

    private func checklistCard(runner: ConnextDevGroundProbeRunner) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            HStack {
                Text("Guided cockpit checklist")
                    .font(.padBody.weight(.semibold))
                    .foregroundStyle(PadTheme.value)
                Spacer(minLength: PadStyle.Space.small)
                Button("Reset steps") {
                    runner.resetSteps()
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            ForEach(runner.steps) { step in
                stepRow(step: step, runner: runner)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padCard(padding: PadStyle.Space.medium)
    }

    private func stepRow(
        step: ConnextDevGroundProbeRunner.GuidedStep,
        runner: ConnextDevGroundProbeRunner
    ) -> some View {
        let iconName: String
        let iconColor: Color
        switch step.status {
        case .pending:
            iconName = "circle"
            iconColor = PadTheme.label
        case .inProgress:
            iconName = "record.circle"
            iconColor = PadTheme.caution
        case .completed:
            iconName = "checkmark.circle.fill"
            iconColor = PadTheme.active
        }

        return VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            Divider()
            HStack(alignment: .top, spacing: PadStyle.Space.small) {
                Image(systemName: iconName)
                    .foregroundStyle(iconColor)
                    .padding(.top, 2)
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: PadStyle.Space.small) {
                        Text("\(step.number). \(step.title)")
                            .font(.padDetail.weight(.semibold))
                            .foregroundStyle(PadTheme.value)
                        if step.isOptional {
                            Text("Optional")
                                .font(.padNote)
                                .foregroundStyle(PadTheme.label)
                        }
                    }
                    Text(step.cockpitInstruction)
                        .font(.padNote)
                        .foregroundStyle(PadTheme.label)
                    if !step.resultSummary.isEmpty {
                        Text(step.resultSummary)
                            .font(.padCode)
                            .foregroundStyle(step.status == .completed ? PadTheme.active : PadTheme.caution)
                    }
                    HStack(spacing: PadStyle.Space.small) {
                        if step.isAutomated {
                            if runner.isRunningAutoSweep {
                                Button("Stop sweep", role: .destructive) {
                                    runner.stopAutoSweep(controller: controller)
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                            } else {
                                Button("Run auto-probe") {
                                    runner.runAutoCapsSweep(controller: controller)
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                            }
                        } else if step.status == .inProgress {
                            Button("Finish step") {
                                runner.finishStep(id: step.id, controller: controller)
                            }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.small)
                        } else {
                            Button(step.status == .completed ? "Run again" : "Start") {
                                runner.startStep(id: step.id, controller: controller)
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                        }
                    }
                }
            }
        }
    }

    private func quickMarkersCard(runner: ConnextDevGroundProbeRunner) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            Text("Quick timestamp markers")
                .font(.padBody.weight(.semibold))
                .foregroundStyle(PadTheme.value)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: PadStyle.Space.small) {
                    ForEach(quickMarkers, id: \.self) { marker in
                        Button(marker) {
                            runner.addQuickNote(marker, controller: controller)
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                    }
                }
            }
            if !runner.lastQuickMarkerText.isEmpty {
                Text(runner.lastQuickMarkerText)
                    .font(.padNote)
                    .foregroundStyle(PadTheme.active)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padCard(padding: PadStyle.Space.medium)
    }

    private func discoveredChannelsCard(logger: ConnextDevWireLogger) -> some View {
        let nonBaseline = logger.observedChannels.filter { !$0.isBaselineSubscribed }
        let baseline = logger.observedChannels.filter(\.isBaselineSubscribed)

        return VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            HStack {
                Text("Observed channels")
                    .font(.padBody.weight(.semibold))
                    .foregroundStyle(PadTheme.value)
                Spacer(minLength: PadStyle.Space.small)
                Button("Refresh") {
                    logger.refreshObservedChannels()
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            if nonBaseline.isEmpty {
                Text("No newly discovered non-baseline channels yet.")
                    .font(.padNote)
                    .foregroundStyle(PadTheme.label)
            } else {
                ForEach(nonBaseline) { item in
                    channelRow(item, highlight: true)
                }
            }

            Toggle("Show baseline channels (\(baseline.count))", isOn: $showBaselineChannels)
                .font(.padDetail)
                .foregroundStyle(PadTheme.label)

            if showBaselineChannels {
                ForEach(baseline) { item in
                    channelRow(item, highlight: false)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padCard(padding: PadStyle.Space.medium)
    }

    private func channelRow(
        _ item: ConnextDevWireLogger.ObservedChannel,
        highlight: Bool
    ) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: PadStyle.Space.small) {
                Text(item.tuple.key)
                    .font(.padCode)
                    .foregroundStyle(highlight ? PadTheme.active : PadTheme.value)
                Text("rx=\(item.rxCount) · \(item.lastLen) B · Δ\(item.payloadChanges)")
                    .font(.padNote)
                    .foregroundStyle(PadTheme.label)
            }
            Text(item.lastPreview)
                .font(.padCode)
                .foregroundStyle(PadTheme.label)
                .lineLimit(2)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
#endif
