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
            NavigationLink {
                PadConnextDevLogPage(controller: controller)
            } label: {
                PadLinkLabel(
                    label: "Open wire log",
                    detail: "\(logger.recentEntries.count) events · \(logger.logFileURL?.lastPathComponent ?? "memory")"
                )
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
        let filtered = logger.recentEntries.reversed().filter(filter.matches)
        VStack(spacing: 0) {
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
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button("Copy", systemImage: "doc.on.doc") {
                    UIPasteboard.general.string = filtered.joined(separator: "\n")
                }
                .disabled(filtered.isEmpty)
                if let url = logger.logFileURL, FileManager.default.fileExists(atPath: url.path) {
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
#endif
