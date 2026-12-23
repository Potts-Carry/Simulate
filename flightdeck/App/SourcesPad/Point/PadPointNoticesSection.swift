import FlightDeckKit
import SwiftUI

/// NOTAMs in effect at the airport, closures first.
struct PadPointNoticesSection: View {
    let ident: String
    let summary: FacilityNotamSummaryModel?
    let isLoading: Bool
    @State private var showsAll = false

    /// Enough to see what matters without scrolling past the rest of the sheet.
    private static let shortCount = 6

    var body: some View {
        PadSection("Notices", note: source) {
            if let summary, let received = summary.asOfUtcS {
                if summary.stale {
                    PadStatusLabel(status: .caution, text: "This list is from \(PadFormat.zuluDay(received)) and may be old")
                        .padRow()
                    PadDivider()
                }
                list(summary.closuresFirst)
            } else if isLoading {
                PadPlaceholder(kind: .loading, title: "Getting the notices")
            } else {
                PadPlaceholder(
                    kind: .failed, title: "No notices received yet",
                    message: "There may be some for \(ident). \(Self.reason(summary?.upstreamStatus))"
                )
            }
        } accessory: {
            if isLoading, summary?.asOfUtcS != nil { ProgressView().controlSize(.small) }
        }
    }

    private var source: String? {
        guard let summary, !summary.stale, let received = summary.asOfUtcS else { return nil }
        return "From the FAA at \(PadFormat.zulu(received))."
    }

    @ViewBuilder
    private func list(_ items: [FacilityNotamEntryModel]) -> some View {
        // A closure never hides behind the button.
        let short = max(Self.shortCount, items.filter(\.isClosure).count)
        if items.isEmpty {
            PadPlaceholder(kind: .empty, title: "None in effect at \(ident)")
        } else {
            ForEach(showsAll ? items : Array(items.prefix(short))) { item in
                if item.id != items.first?.id { PadDivider() }
                PadPointNoticeRow(item: item)
            }
            if items.count > short {
                PadDivider()
                PadActionRow(title: showsAll ? "Show fewer" : "Show all \(items.count)") {
                    withAnimation(.snappy) { showsAll.toggle() }
                }
            }
        }
    }

    private static func reason(_ status: String?) -> String {
        switch status {
        case "offline": "This iPad is offline."
        case "unauthenticated": "The notice service needs you to sign in."
        case nil, "ok", "pending": "They have not been asked for yet."
        default: "The notice service does not answer."
        }
    }
}

extension FacilityNotamSummaryModel {
    var closures: [FacilityNotamEntryModel] { items.filter(\.isClosure) }

    fileprivate var closuresFirst: [FacilityNotamEntryModel] { closures + items.filter { !$0.isClosure } }
}

private struct PadPointNoticeRow: View {
    let item: FacilityNotamEntryModel

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            if item.isClosure {
                PadStatusLabel(status: .caution, text: "\(subject), closure").fontWeight(.semibold)
            } else {
                Text(subject).font(.padBody.weight(.semibold))
            }
            if item.plainText.isEmpty {
                Text(item.text).font(.padCode)
            } else {
                Text(item.plainText).font(.padDetail)
            }
            Text("NOTAM \(item.notamId), \(end)").font(.padNote).foregroundStyle(.secondary)
        }
        .fixedSize(horizontal: false, vertical: true)
        .textSelection(.enabled)
        .padRow()
        .accessibilityElement(children: .combine)
    }

    private var end: String { item.effectiveEndUtcS.map { "until \(PadFormat.zuluDay($0))" } ?? "no end given" }

    private var subject: String {
        switch item.keyword.uppercased() {
        case "RWY": "Runway"
        case "TWY": "Taxiway"
        case "AD": "Airport"
        case "NAV": "Navaid"
        case "COM": "Radio"
        case "AIRSPACE": "Airspace"
        case "OBST": "Obstacle"
        case "IAP": "Instrument procedure"
        case "TFR": "Flight restriction"
        case "SUA": "Special use airspace"
        default: "Notice"
        }
    }
}
