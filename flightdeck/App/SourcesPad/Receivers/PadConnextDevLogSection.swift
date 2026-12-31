#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI
import UIKit

/// Dev/staging-only link opening a clean full-screen viewer for the rolling panel wire log.
struct PadConnextDevLogSection: View {
    let controller: FlightDeckController

    var body: some View {
        let logger = controller.connextDevLogger
        PadSection(
            "Panel wire log (dev)",
            note: "Captures full flight-plan messages, capability lists, altitude records, weather uplinks, and unknown services. Auth secrets are redacted."
        ) {
            if logger.reportOnGround {
                NavigationLink {
                    PadFlightReportPage(logger: logger)
                } label: {
                    Text(logger.flightReport?.title ?? "Flight report")
                }
            }
            if let warning = logger.recordingWarning {
                Text(warning).font(.padNote).foregroundStyle(PadTheme.caution)
            }
            NavigationLink {
                PadConnextDevLogPage(controller: controller)
            } label: {
                PadLinkLabel(
                    label: "Open wire log",
                    detail: "\(logger.recentEntries.count) events · raw \(logger.rawCaptureRecords) recs"
                )
            }
            .buttonStyle(.plain)
            NavigationLink {
                PadConnextGroundProbePage(controller: controller)
            } label: {
                PadLinkLabel(
                    label: "Ground test probe",
                    detail: "Read-only polls and ramp checks"
                )
            }
            .buttonStyle(.plain)
        }
    }
}

private struct PadFlightReportPage: View {
    let logger: ConnextDevWireLogger

    var body: some View {
        List {
            if logger.reportOnGround {
                Button("Current recording") { logger.refreshReport(all: false) }
                    .disabled(logger.rawCaptureFileURL == nil)
                Button("All saved flights") { logger.refreshReport(all: true) }
                    .disabled(logger.savedFlights.isEmpty)
                if logger.reportBusy {
                    ProgressView("Reading recordings")
                } else if let report = logger.flightReport {
                    Section(logger.reportIncludesSaved ? "All saved flights" : "Current recording") {
                        Text(report.title)
                        if report.cut {
                            Text("Recording cut. Only verified data was used.")
                        }
                        ForEach(report.exclusions, id: \.self) { reason in
                            Text(reason).font(.padNote)
                        }
                        ShareLink(item: report.share) {
                            Label("Share report", systemImage: "square.and.arrow.up")
                        }
                    }
                    ForEach(report.entries) { entry in
                        VStack(alignment: .leading) {
                            Text(entry.test.question)
                            Text(entry.summary).font(.padNote)
                        }
                    }
                } else {
                    Text(logger.savedFlights.isEmpty ? "No recordings yet." : "Could not read the recordings.")
                }
            } else {
                Text("Reports are available on the ground.")
            }
        }
        .navigationTitle("Flight report")
        .onAppear {
            if !logger.reportBusy { logger.refreshReport(all: logger.rawCaptureFileURL == nil) }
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
                    Label("Probe", systemImage: "checklist")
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
                .controlSize(.small)
            Text("Contains positions and identities. Stays here until you share.")
                .font(.padNote)
        }
    }
}
#endif
