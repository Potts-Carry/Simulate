import FlightDeckKit
import SwiftUI

/// Points whose identifier or name begins with what the pilot is typing.
struct PadRouteMatchList: View {
    struct Match: Identifiable {
        let point: NavigationPoint
        /// From the point before the insertion place, or from the aircraft without one.
        let distanceNm: Double?
        var id: NavigationPoint.ID { point.id }
    }

    let matches: [Match]
    /// The match that Tab and Return take.
    let highlightedIndex: Int
    /// Identifier of the selected point, which a match replaces.
    let replacedIdent: String?
    let onPick: (NavigationPoint) -> Void

    var body: some View {
        if let replacedIdent {
            PadStatusLabel(status: .note, text: "Choose a point to replace \(replacedIdent)")
                .padRow()
            PadDivider()
        }
        ForEach(Array(matches.enumerated()), id: \.element.id) { index, match in
            if index > 0 { PadDivider() }
            Button { onPick(match.point) } label: {
                row(match, isHighlighted: index == highlightedIndex)
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(index == highlightedIndex ? [.isButton, .isSelected] : .isButton)
            .accessibilityHint(replacedIdent.map { "Replaces \($0)" } ?? "Adds this point to the route")
        }
    }

    private func row(_ match: Match, isHighlighted: Bool) -> some View {
        HStack(spacing: PadStyle.Space.medium) {
            Image(systemName: match.point.kind.routeSymbol)
                .font(.padDetail)
                .foregroundStyle(.secondary)
                .frame(minWidth: 24)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(match.point.identifier)
                    .font(.padBody.weight(.semibold))
                Text(detail(match.point))
                    .font(.padNote)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
            }
            Spacer(minLength: PadStyle.Space.small)
            if let distance = match.distanceNm {
                Text(PadRouteWords.distance(distance))
                    .font(.padDetail)
                    .foregroundStyle(.secondary)
                    .fixedSize()
            }
            Image(systemName: "return")
                .font(.footnote)
                .foregroundStyle(.tertiary)
                .opacity(isHighlighted ? 1 : 0)
                .accessibilityHidden(true)
        }
        .padRow()
        .background(isHighlighted ? Color.padWell : Color.clear)
    }

    private func detail(_ point: NavigationPoint) -> String {
        [point.name == point.identifier ? "" : point.name, point.kind.routeTitle, point.region]
            .filter { !$0.isEmpty }
            .joined(separator: " · ")
    }
}
