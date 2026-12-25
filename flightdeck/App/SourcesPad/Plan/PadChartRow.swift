import FlightDeckKit
import SwiftUI

/// One chart. Its name opens it; a cell at the end shows it on the map when it is drawn to scale.
struct PadChartRow: View {
    let chart: ProcedurePlateDescriptor
    /// Quieter line below the name, for places without a header that names the source.
    var detail: String?
    let isOnMap: Bool
    let onOpen: () -> Void
    let onShowOnMap: () -> Void

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // Side by side, large text would be squeezed until words break.
        let isStacked = textSize.isAccessibilitySize
        let layout = isStacked
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
            : AnyLayout(HStackLayout(spacing: 0))
        layout {
            name
            if chart.supportsMapOverlay {
                mapCell
                    .overlay(alignment: .leading) { if !isStacked { hairline } }
                    .padding(.leading, isStacked ? PadStyle.Space.large - PadStyle.Space.medium : 0)
            }
        }
        // The cell is as high as a name that takes two lines, and can be tapped everywhere.
        .fixedSize(horizontal: false, vertical: true)
    }

    private var name: some View {
        Button(action: onOpen) {
            PadRowLabel(text: chart.title, detail: detail).padRow()
        }
        .buttonStyle(.plain)
        .accessibilityHint("Opens the chart")
    }

    private var mapCell: some View {
        Button(action: onShowOnMap) {
            // The longer text holds the place, so that the hairlines of all rows stand in one column.
            ZStack(alignment: .leading) {
                mapLabel(isOnMap: true).hidden()
                mapLabel(isOnMap: isOnMap)
            }
            .padding(.leading, PadStyle.Space.medium)
            .padding(.trailing, PadStyle.Space.large)
            .frame(minWidth: PadStyle.target, minHeight: PadStyle.target, maxHeight: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Show \(chart.title) on the map")
        .accessibilityValue(isOnMap ? "On the map" : "")
    }

    private func mapLabel(isOnMap: Bool) -> some View {
        HStack(spacing: PadStyle.Space.tight) {
            Image(systemName: isOnMap ? "checkmark" : "map")
            Text(isOnMap ? "On map" : "Map").lineLimit(1)
        }
        .font(.padDetail)
    }

    private var hairline: some View {
        Rectangle()
            .fill(Color.padLine)
            .frame(width: 1 / UIScreen.main.scale)
            .padding(.vertical, PadStyle.Space.small)
            .accessibilityHidden(true)
    }
}
