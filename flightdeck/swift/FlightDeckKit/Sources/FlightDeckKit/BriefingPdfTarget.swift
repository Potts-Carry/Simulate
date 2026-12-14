import Foundation

/// Where an item lives in the official NGBV2 PDF (design-briefing-map §5.5, step E2).
///
/// Measured on a real KEWR→N51 briefing (65 pages): the NOTAM id as printed (`!EWR 12/069`, the
/// first two tokens of `encodedText`) is found by PDFKit for 167 of 167 NOTAMs; 6 appear twice
/// (a closed/unsafe NOTAM in Adverse Conditions and again in its airport's section; FDC NOTAMs
/// in two FDC lists). Weather text is reformatted in the PDF, so weather items jump to their
/// section heading instead. Page 3 is the table of contents, whose headings must be skipped.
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
            if item.id.hasPrefix("!") {
                // Closed/unsafe items: the Adverse Conditions entry comes first and is the one the
                // pilot must read; other NOTAMs: their airport or region section, listed later.
                return BriefingPdfTarget(
                    terms: [item.id],
                    prefer: item.category == .closedUnsafeNotam ? .first : .last,
                    highlight: true
                )
            }
            return BriefingPdfTarget(terms: item.category == .tfr ? ["Temporary Flight Restrictions"] : [], prefer: .first, highlight: false)
        case .metar:
            return BriefingPdfTarget(terms: ["METARs"], prefer: .first, highlight: false)
        case .taf:
            return BriefingPdfTarget(terms: ["TAFs", "Terminal Aerodrome Forecasts"], prefer: .last, highlight: false)
        case .pirep:
            return BriefingPdfTarget(terms: ["PIREPs", "Pilot Reports"], prefer: .first, highlight: false)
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

    /// Picks the hit to show from the page index of every hit, skipping table-of-contents pages.
    /// Returns an index into `hitPages`, or nil when every hit is on a contents page.
    public func choose(hitPages: [Int], contentsPages: Set<Int>) -> Int? {
        let usable = hitPages.indices.filter { !contentsPages.contains(hitPages[$0]) }
        return prefer == .first ? usable.first : usable.last
    }
}
