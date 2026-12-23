import FlightDeckKit
import SwiftUI

/// One-line briefing result at the top of the map (design-briefing-map §5.1): five states,
/// per-count colours, never a negative claim ("no closures") unless the briefing is fresh and
/// for the current route. Tap the main region to open the briefing panel; sibling action buttons
/// handle Retry PDF, Re-brief, map overlay toggle, and dismiss independently.
struct PadBriefingResultBar: View {
    let summary: BriefingSummary
    let isPdfLoading: Bool
    /// The PDF download failed for this briefing (the map and panel are still valid).
    var pdfError: String?
    var onRetryPdf: (() -> Void)?
    let onOpen: () -> Void
    let onRebrief: () -> Void
    var onToggleMapOverlay: (() -> Void)? = nil
    var isMapOverlayVisible: Bool = true
    var onDismiss: (() -> Void)? = nil

    @Environment(\.padLayoutContext) private var layoutContext

    var body: some View {
        let isCompact = layoutContext.isCompact
        HStack(spacing: isCompact ? 6 : 8) {
            Button(action: onOpen) {
                HStack(spacing: isCompact ? 6 : 8) {
                    Image(systemName: icon)
                        .font(.system(size: 12, weight: .bold))
                        .foregroundStyle(iconColor)
                        .fixedSize()
                    if summary.state == .normal, let headline = summary.topHazardHeadline, !headline.isEmpty {
                        Text(headline)
                            .font(.system(size: isCompact ? 11.5 : 12, weight: .heavy, design: .monospaced))
                            .foregroundStyle(summary.warningCount > 0 ? PadTheme.warning : PadTheme.caution)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    } else {
                        Text(summary.title)
                            .font(.system(size: isCompact ? 11.5 : 12, weight: .heavy, design: .monospaced))
                            .foregroundStyle(PadTheme.value)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    }
                    content
                    if isPdfLoading, summary.state == .normal {
                        HStack(spacing: 4) {
                            ProgressView().controlSize(.mini)
                            Text("PDF")
                                .font(.system(size: 10, weight: .bold, design: .monospaced))
                                .foregroundStyle(PadTheme.label)
                                .lineLimit(1)
                        }
                        .fixedSize()
                    }
                    Image(systemName: "chevron.right")
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(PadTheme.label)
                        .fixedSize()
                }
                .lineLimit(1)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint("Opens the briefing panel")

            trailingActionButtons
        }
        .padding(.horizontal, isCompact ? 10 : 12)
        .padding(.vertical, 7)
        .cockpitFloatingCapsule(borderTint: borderTint)
        .frame(maxWidth: max(240, layoutContext.availableWidth - 28))
    }

    @ViewBuilder
    private var trailingActionButtons: some View {
        let isCompact = layoutContext.isCompact
        if !isPdfLoading, pdfError != nil, let onRetryPdf, summary.state == .normal {
            siblingDivider
            Button(action: onRetryPdf) {
                HStack(spacing: 3) {
                    Image(systemName: "arrow.clockwise")
                    Text(isCompact ? "PDF" : "Retry PDF")
                        .lineLimit(1)
                }
                .font(.system(size: 10.5, weight: .bold))
                .foregroundStyle(PadTheme.caution)
                .fixedSize()
                .padding(.vertical, 2)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Retry briefing PDF")
            .accessibilityHint("The official PDF did not download: \(pdfError ?? ""). Tries again.")
        }

        if isStaleOrChanged {
            siblingDivider
            Button(action: onRebrief) {
                HStack(spacing: 3) {
                    Image(systemName: "arrow.clockwise")
                    Text("Re-brief")
                        .lineLimit(1)
                }
                .font(.system(size: 10.5, weight: .bold))
                .foregroundStyle(PadTheme.caution)
                .fixedSize()
                .padding(.vertical, 2)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Re-brief route")
        }

        if let onToggleMapOverlay, showsOverlayToggle {
            siblingDivider
            Button(action: onToggleMapOverlay) {
                Image(systemName: isMapOverlayVisible ? "eye" : "eye.slash")
                    .font(.system(size: 11.5, weight: .bold))
                    .foregroundStyle(isMapOverlayVisible ? PadTheme.commanded : PadTheme.label)
                    .frame(width: 24, height: 22)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isMapOverlayVisible ? "Hide briefing on map" : "Show briefing on map")
        }

        if let onDismiss {
            siblingDivider
            Button(action: onDismiss) {
                Image(systemName: "xmark")
                    .font(.system(size: 10.5, weight: .bold))
                    .foregroundStyle(PadTheme.label)
                    .frame(width: 22, height: 22)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Dismiss briefing bar")
            .accessibilityHint("Hides this bar without clearing the active briefing")
        }
    }

    private var siblingDivider: some View {
        Rectangle()
            .fill(PadTheme.separator)
            .frame(width: 1, height: 14)
    }

    private var isStaleOrChanged: Bool {
        switch summary.state {
        case .stale, .routeChanged: true
        default: false
        }
    }

    private var showsOverlayToggle: Bool {
        switch summary.state {
        case .normal, .stale, .routeChanged: true
        case .fetching, .failed: false
        }
    }

    @ViewBuilder
    private var content: some View {
        switch summary.state {
        case .fetching:
            Text(layoutContext.isCompact ? "Briefing…" : "Getting briefing…")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(PadTheme.label)
                .lineLimit(1)
        case let .failed(message):
            Text(message)
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(PadTheme.label)
                .lineLimit(1)
        case .normal:
            counts(dimmed: false)
            if !layoutContext.isCompact {
                if let fetched = summary.fetchedAt {
                    Text("· \(Self.zulu(fetched))")
                        .font(.system(size: 11, weight: .semibold, design: .monospaced))
                        .foregroundStyle(PadTheme.label)
                        .lineLimit(1)
                        .fixedSize()
                }
                if layoutContext.tier == .regular,
                   summary.topHazardHeadline == nil,
                   let line = summary.closureLine,
                   summary.closedUnsafeCount == 0 {
                    Text("· \(line)")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(PadTheme.label)
                        .lineLimit(1)
                }
                weatherChips
            }
        case let .stale(minutes):
            counts(dimmed: true)
            Text("\(minutes)m old")
                .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                .foregroundStyle(PadTheme.caution)
                .lineLimit(1)
                .fixedSize()
        case .routeChanged:
            counts(dimmed: true)
            Text("Route changed")
                .font(.system(size: 10.5, weight: .bold))
                .foregroundStyle(PadTheme.caution)
                .lineLimit(1)
                .fixedSize()
        }
    }

    private func counts(dimmed: Bool) -> some View {
        HStack(spacing: layoutContext.isCompact ? 5 : 7) {
            if layoutContext.isCompact {
                countChip("W", summary.warningCount, PadTheme.warning, dimmed: dimmed)
                countChip("C", summary.cautionCount, PadTheme.caution, dimmed: dimmed)
            } else {
                countChip("W", summary.warningCount, PadTheme.warning, dimmed: dimmed)
                countChip("C", summary.cautionCount, PadTheme.caution, dimmed: dimmed)
                countChip("I", summary.advisoryCount, PadTheme.label, dimmed: dimmed)
            }
        }
        .fixedSize()
    }

    private func countChip(_ label: String, _ n: Int, _ color: Color, dimmed: Bool) -> some View {
        HStack(spacing: 2) {
            Text("\(n)")
                .font(.system(size: 11.5, weight: .heavy, design: .monospaced))
                .foregroundStyle(dimmed || n == 0 ? PadTheme.disabled : color)
                .lineLimit(1)
            Text(label)
                .font(.system(size: 10, weight: .bold))
                .foregroundStyle(dimmed ? PadTheme.disabled : PadTheme.label)
                .lineLimit(1)
        }
        .fixedSize()
    }

    @ViewBuilder
    private var weatherChips: some View {
        if summary.departureCategory != nil || summary.destinationCategory != nil {
            HStack(spacing: 4) {
                Text("·").foregroundStyle(PadTheme.label)
                categoryChip(summary.departureCategory)
                Text("→").font(.system(size: 10)).foregroundStyle(PadTheme.label)
                categoryChip(summary.destinationCategory)
            }
            .fixedSize()
        }
    }

    private func categoryChip(_ cat: String?) -> some View {
        Text(cat ?? "—")
            .font(.system(size: 10.5, weight: .heavy, design: .monospaced))
            .foregroundStyle(Self.categoryColor(cat))
            .lineLimit(1)
            .fixedSize()
    }

    private var icon: String {
        switch summary.state {
        case .fetching: "arrow.triangle.2.circlepath"
        case .failed: "exclamationmark.icloud"
        case .stale, .routeChanged: "clock.badge.exclamationmark"
        case .normal: summary.warningCount > 0 ? "exclamationmark.octagon.fill" : "doc.text.fill"
        }
    }

    private var iconColor: Color {
        switch summary.state {
        case .normal: summary.warningCount > 0 ? PadTheme.warning : (summary.cautionCount > 0 ? PadTheme.caution : PadTheme.active)
        case .stale, .routeChanged: PadTheme.caution
        default: PadTheme.label
        }
    }

    private var borderTint: Color {
        summary.state == .normal && summary.warningCount > 0 ? PadTheme.warning.opacity(0.6) : PadTheme.separator
    }

    static func categoryColor(_ cat: String?) -> Color {
        switch cat {
        case "VFR": Color(red: 0.18, green: 0.75, blue: 0.36)
        case "MVFR": Color(red: 0.23, green: 0.51, blue: 0.96)
        case "IFR": Color(red: 0.94, green: 0.27, blue: 0.27)
        case "LIFR": Color(red: 0.85, green: 0.27, blue: 0.94)
        default: PadTheme.label
        }
    }

    static func zulu(_ date: Date) -> String {
        let f = DateFormatter()
        f.timeZone = TimeZone(identifier: "UTC")
        f.dateFormat = "HHmm'Z'"
        return f.string(from: date)
    }
}
