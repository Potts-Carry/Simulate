import Foundation

/// Where an item lives in the official NGBV2 PDF (design-briefing-map §5.5, step E2).
///
/// Measured on a real KEWR→N51 briefing (65 pages): the NOTAM id as printed (`!EWR 12/069`, the
/// first two tokens of `encodedText`) is found by PDFKit for 167 of 167 NOTAMs; 6 appear twice
/// (a closed/unsafe NOTAM in Adverse Conditions and again in its airport's section; FDC NOTAMs
/// in two FDC lists). International NOTAMs have no `!` (`KZNY A0429/09`).
/// Weather text is reformatted in the PDF, so weather items jump to their section heading
/// instead. Pages 1–3 are front matter (overview, a departure-time summary that repeats section
/// names such as "TAFs" and "SIGMETs", and the table of contents); hits there are skipped.
public struct BriefingPdfTarget: Equatable, Sendable {
    public enum Prefer: Equatable, Sendable {
        case first, last
    }

    /// Search strings in order; the first one with a hit wins.
    public let terms: [String]
    /// Which hit to use when a term is found more than once.
    public let prefer: Prefer
    /// Highlight the matched text (a NOTAM id) rather than just showing the page (a heading).
    public let highlight: Bool

    public static func of(_ item: BriefingAttentionItem) -> BriefingPdfTarget {
        switch item.category {
        case .notam, .closedUnsafeNotam, .unclassified, .tfr:
            if let printed = printedNotamId(item) {
                // Closed/unsafe items: the Adverse Conditions entry comes first and is the one the
                // pilot must read; other NOTAMs: their airport or region section, listed later.
                return BriefingPdfTarget(
                    terms: [printed] + (uoaHeading(item).map { [$0] } ?? []),
                    prefer: item.category == .closedUnsafeNotam ? .first : .last,
                    highlight: true
                )
            }
            return BriefingPdfTarget(terms: item.category == .tfr ? ["Temporary Flight Restrictions"] : [], prefer: .first, highlight: false)
        case .metar:
            // Each observation is printed as `IFR SP KORD 141905Z <decoded text>`.
            if let stamp = metarStamp(item) {
                return BriefingPdfTarget(terms: [stamp, "METARs"], prefer: .first, highlight: true)
            }
            return BriefingPdfTarget(terms: ["METARs"], prefer: .first, highlight: false)
        case .taf:
            // The body heading is spelled out; "TAFs" alone appears only in the front matter.
            return BriefingPdfTarget(terms: ["Terminal Aerodrome Forecasts", "TAFs"], prefer: .first, highlight: false)
        case .pirep:
            // "Urgent PIREPs & AIREPs" contains "PIREPs & AIREPs", so routine reports take the last hit.
            // The report itself is printed as its decoded sentence. An urgent report is also listed
            // among the routine ones; its own section (Urgent PIREPs) comes first.
            let sentence = pirepLead(item).map { [$0] } ?? []
            if item.id.hasPrefix("pirep-uua") {
                return BriefingPdfTarget(terms: sentence + ["Urgent PIREPs"], prefer: .first, highlight: !sentence.isEmpty)
            }
            return BriefingPdfTarget(terms: sentence + ["PIREPs & AIREPs", "PIREPs"], prefer: .last, highlight: !sentence.isEmpty)
        case .weatherAdvisory:
            let t = item.title.uppercased()
            let heading: [String] = if t.contains("G-AIRMET") {
                ["G-AIRMETs"]
            } else if t.contains("CONVECTIVE") {
                ["Convective SIGMETs"]
            } else if t.contains("SIGMET") {
                ["SIGMETs"]
            } else if t.contains("AIRMET") {
                ["AIRMETs", "G-AIRMETs"]
            } else if t.contains("CENTER WEATHER") {
                ["Center Weather Advisories"]
            } else {
                ["Adverse Conditions"]
            }
            return BriefingPdfTarget(terms: heading, prefer: .first, highlight: false)
        }
    }

    /// Picks the hit to show from the page index of every hit, skipping front-matter pages
    /// (index ≤ `frontMatterEnd`, the table of contents; -1 when there is none).
    /// Returns an index into `hitPages`, or nil when every hit is in the front matter.
    public func choose(hitPages: [Int], frontMatterEnd: Int) -> Int? {
        let usable = hitPages.indices.filter { hitPages[$0] > frontMatterEnd }
        return prefer == .first ? usable.first : usable.last
    }

    /// A UAS operating area with no matching NOTAM entry is printed only in the UOA section, as
    /// `UAS Operating Area BOS_12/185` — the id with an underscore instead of the space.
    static func uoaHeading(_ item: BriefingAttentionItem) -> String? {
        guard item.id.hasPrefix("!"), item.encodedText.contains("UAS Operating Area") else { return nil }
        return "UAS Operating Area " + item.id.dropFirst().replacingOccurrences(of: " ", with: "_")
    }

    /// `KORD 141905Z` from the station and the observation time in the decoded text
    /// (`… (KORD). Dec 14, 1905Z. …`).
    static func metarStamp(_ item: BriefingAttentionItem) -> String? {
        guard item.code.count == 4,
              let m = item.plainText.firstMatch(of: /\b[A-Z][a-z]{2} (\d{1,2}), (\d{4})Z\b/),
              let day = Int(m.1) else { return nil }
        return "\(item.code) \(String(format: "%02d", day))\(m.2)Z"
    }

    /// The start of a PIREP's decoded sentence, through `Time: 1921Z` — enough to tell two reports
    /// over the same airport apart.
    static func pirepLead(_ item: BriefingAttentionItem) -> String? {
        let text = item.plainText
        guard text.hasPrefix("Over ") || text.hasPrefix("Urgent, Over ") else { return nil }
        if let r = text.firstMatch(of: /Time: \d{4}Z/)?.range,
           text.distance(from: text.startIndex, to: r.upperBound) <= 120 {
            return String(text[..<r.upperBound])
        }
        return String(text.prefix(48))
    }

    /// The NOTAM id as the PDF prints it — the item id when the parser could read it from the
    /// encoded text (`!EWR 12/069`, `KZNY A0429/09`); nil for `location-number` fallbacks.
    static func printedNotamId(_ item: BriefingAttentionItem) -> String? {
        item.id.hasPrefix("!") || item.id.contains(" ") ? item.id : nil
    }
}
