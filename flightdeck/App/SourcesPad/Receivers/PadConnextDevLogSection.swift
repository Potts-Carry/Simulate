#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI
import UIKit

/// Both entry points live inside the staging build.
struct PadReceiverDiagnostics: View {
    let controller: FlightDeckController

    var body: some View {
        PadSection {
            NavigationLink {
                PadConnextGroundProbePage(controller: controller)
            } label: {
                PadLinkLabel(label: "Next session", detail: "Ramp checks and saved flight results")
            }
            .buttonStyle(.plain)
            PadDivider()
            NavigationLink {
                PadConnextDevLogPage(controller: controller)
            } label: {
                PadLinkLabel(label: "Panel wire log", detail: "Recording settings and raw messages")
            }
            .buttonStyle(.plain)
        }
    }
}

private enum PadDevLogFilter: String, CaseIterable, Identifiable {
    case all = "All"
    case fpl = "FPL"
    case altitude = "Alt"
    case surveillance = "FIS-B / Traffic"
    case other = "Other"

    var id: String { rawValue }

    func matches(_ line: String) -> Bool {
        switch self {
        case .all:
            true
        case .fpl:
            line.contains("svc=0x50")
        case .altitude:
            line.contains("BARO") || line.contains("ALT-OTHER") || line.contains("svc=0x22")
        case .surveillance:
            line.contains("FIS-B") || line.contains("TRAFFIC") || line.contains("svc=0x30")
        case .other:
            line.contains("CAPS")
                || line.contains("UNKNOWN-SVC")
                || line.contains("NMEA-OTHER")
                || line.contains("svc=0x10")
                || line.contains("svc=0x21")
                || line.contains("AHRS")
                || line.contains("CTRL")
        }
    }
}

private struct PadConnextDevLogPage: View {
    let controller: FlightDeckController
    @State private var filter: PadDevLogFilter = .all

    var body: some View {
        let logger = controller.connextDevLogger
        @Bindable var bindableLogger = logger
        let filtered = logger.recentEntries.reversed().filter(filter.matches)
        let activeRawURL = logger.rawCaptureFileURL?.deletingLastPathComponent() ?? logger.savedFlights.first
        let rawSizeText = ByteCountFormatter.string(fromByteCount: Int64(logger.rawCaptureBytes), countStyle: .file)

        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                Toggle("Record raw flight capture", isOn: $bindableLogger.isRawCaptureEnabled)
                    .font(.padBody)
                    .frame(minHeight: PadStyle.target)
                HStack(alignment: .center, spacing: PadStyle.Space.small) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(activeRawURL?.lastPathComponent ?? "Starts on next packet")
                            .font(.padCode)
                            .foregroundStyle(PadTheme.label)
                            .lineLimit(1)
                            .truncationMode(.middle)
                        Text("\(logger.rawCaptureRecords) records · \(rawSizeText) · 16 MB per part · auth redacted")
                            .font(.padNote)
                            .foregroundStyle(PadTheme.label)
                    }
                    Spacer(minLength: PadStyle.Space.small)
                    if let url = activeRawURL { FlightRecordingShare(url: url) }
                }
                if logger.savedFlights.count > 1 {
                    Menu("Share a saved flight") {
                        ForEach(logger.savedFlights, id: \.self) { url in
                            ShareLink(item: url) { Text(url.lastPathComponent) }
                        }
                    }
                }
            }
            .padCard(padding: PadStyle.Space.medium)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.top, PadStyle.Space.small)

            if let reason = controller.panelStatus.panelRouteError {
                Text("Unreadable routes: \(controller.panelStatus.panelUnreadableCount) · Last reason: \(reason)")
                    .font(.padNote)
                    .padding(.horizontal, PadStyle.Space.large)
            }
            Picker("Filter", selection: $filter) {
                ForEach(PadDevLogFilter.allCases) { item in
                    Text(item.rawValue).tag(item)
                }
            }
            .pickerStyle(.segmented)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.small)

            DisclosureGroup {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: PadStyle.Space.small) {
                        let runner = controller.connextGroundProbe
                        Text(runner.sweepProgressText).font(.padDetail)
                        ForEach(runner.groupSummaries) { group in
                            Text("\(group.title) · \(group.packetsSent) polls · \(group.summary)")
                                .font(.padDetail).padRow()
                        }
                        ForEach(logger.observedChannels) { channel in
                            Text("\(channel.id) · \(channel.rxCount) records · \(channel.lastLen) bytes · \(channel.lastPreview)")
                                .font(.padCode).textSelection(.enabled).padRow()
                        }
                    }
                }
            } label: {
                Text("Channels and group results").font(.padBody).frame(minHeight: PadStyle.target)
            }
            .padding(.horizontal, PadStyle.Space.large)
            if filtered.isEmpty {
                ContentUnavailableView(
                    "No matching events",
                    systemImage: "list.bullet.rectangle",
                    description: Text(logger.recentEntries.isEmpty ? "No panel wire records captured yet." : "Try another filter.")
                )
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: PadStyle.Space.small) {
                        ForEach(Array(filtered.enumerated()), id: \.offset) { _, line in
                            Text(line)
                                .font(.padCode)
                                .textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padCard(padding: PadStyle.Space.medium)
                        }
                    }
                    .padding(.horizontal, PadStyle.Space.large)
                    .padding(.vertical, PadStyle.Space.small)
                }
            }
        }
        .padReadableGrey()
        .navigationTitle("Panel wire log")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            logger.refreshObservedChannels()
            logger.flushRawCapture()
        }
        .onDisappear {
            logger.flushRawCapture()
        }
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                NavigationLink {
                    PadConnextGroundProbePage(controller: controller)
                } label: {
                    Label("Next session", systemImage: "checklist").frame(minHeight: PadStyle.target)
                }
                Button("Copy", systemImage: "doc.on.doc") {
                    UIPasteboard.general.string = filtered.joined(separator: "\n")
                }
                .disabled(filtered.isEmpty)
                if let url = logger.logFileURL {
                    ShareLink(item: url) {
                        Label("Share", systemImage: "square.and.arrow.up")
                    }
                }
                Button("Clear", systemImage: "trash", role: .destructive) {
                    logger.clear()
                }
                .disabled(logger.recentEntries.isEmpty)
            }
        }
    }
}

struct FlightRecordingShare: View {
    let url: URL

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            ShareLink(item: url) { Label("Share flight", systemImage: "square.and.arrow.up") }
                .buttonStyle(.borderedProminent)
                .frame(minHeight: PadStyle.target)
            Text("Contains positions and identities. Stays here until you share.")
                .font(.padNote)
        }
    }
}
#endif
