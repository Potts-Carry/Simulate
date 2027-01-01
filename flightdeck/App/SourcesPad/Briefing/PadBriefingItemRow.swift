import FlightDeckKit
import SwiftUI

/// One item of the briefing. Open, it shows the whole text, when it applies, and the way to the PDF.
struct PadBriefingItemRow: View {
    static let textInset = PadPlanFindingRow.textInset

    let item: BriefingAttentionItem
    let change: BriefingItemBadgeModel?
    let isOpen: Bool
    let isSelected: Bool
    let onOpenPdf: ((BriefingAttentionItem?) -> Void)?
    let onTap: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button(action: onTap) {
                HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                    PadSymbolLabel {
                        Image(systemName: item.severity.status.symbol)
                            .foregroundStyle(item.severity.status.tint)
                            .accessibilityLabel(item.severity.status.spoken)
                    } words: {
                        text
                    }
                    Spacer(minLength: PadStyle.Space.small)
                    PadDisclosure(isOpen: isOpen)
                }
                .padRow()
                .accessibilityElement(children: .combine)
            }
            .buttonStyle(.plain)
            .accessibilityHint(isOpen ? "Hides the full text" : "Shows the full text and the place on the map")
            if isOpen, let onOpenPdf {
                Button("Show in the PDF", systemImage: "doc.richtext") { onOpenPdf(item) }
                    .font(.padDetail)
                    .frame(minHeight: PadStyle.target)
                    .padding(.leading, Self.textInset)
            }
        }
        .background(isSelected ? Color.padWell : Color.clear)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    /// The words of the tour card, so that an item has one name everywhere.
    private var entry: PadBriefingEntry { PadBriefingEntry(item: item, route: nil, runways: nil) }

    private var text: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(entry.headline).font(.padBody)
            let facts = [entry.reference, item.altitudeLabel].compactMap { $0 }
            if !facts.isEmpty {
                Text(facts.joined(separator: ", ")).font(.padDetail).foregroundStyle(.secondary)
            }
            if let change, let words = change.status.change {
                PadStatusLabel(status: change.status == .expired ? .note : .caution, text: words)
                if isOpen, !change.detail.isEmpty {
                    Text(change.detail).font(.padNote).foregroundStyle(.secondary)
                }
            }
            if let passing = item.passing {
                Text("You pass it \(PadFormat.zulu(passing.earliest)) to \(PadFormat.zulu(passing.latest))").font(.padDetail)
            }
            Text(isOpen && entry.hasPlainWording ? item.plainText : item.summary)
                .font(.padDetail)
                .foregroundStyle(.secondary)
                .lineLimit(isOpen ? nil : 2)
            if isOpen { details }
        }
        .multilineTextAlignment(.leading)
    }

    @ViewBuilder
    private var details: some View {
        if let effective = item.effective {
            Text(Self.words(for: effective)).font(.padNote).foregroundStyle(.secondary)
        }
        if !item.encodedText.isEmpty {
            Text(item.encodedText).font(.padCode).textSelection(.enabled).padding(.top, PadStyle.Space.tight)
        }
    }

    static func words(for effective: BriefingEffectiveTime) -> String {
        let start = effective.start.map { "From \(PadFormat.zuluDay($0))" }
        let end = effective.end.map { "until \(PadFormat.zuluDay($0))" } ?? "until further notice"
        return start.map { "\($0) \(end)" } ?? end.prefix(1).uppercased() + end.dropFirst()
    }
}

extension BriefingSeverity {
    var status: PadStatus {
        switch self {
        case .warning: .stop
        case .caution: .caution
        case .advisory, .info: .note
        }
    }
}
