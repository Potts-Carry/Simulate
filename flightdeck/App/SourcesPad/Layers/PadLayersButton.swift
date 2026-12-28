import FlightDeckKit
import SwiftUI

/// Opens the layers panel. A dot says that something switched on cannot be shown.
struct PadLayersButton: View {
    let controller: FlightDeckController
    let layers: PadLayerConfiguration
    @Binding var isExpanded: Bool

    var body: some View {
        let isIncomplete = controller.primaryBody == .earth && layers.lacksData(in: controller.dataPackStore)
        Button { isExpanded.toggle() } label: {
            Image(systemName: controller.primaryBody == .earth ? "square.3.layers.3d" : controller.primaryBody.symbolName)
                .font(.headline)
                .foregroundStyle(isExpanded ? PadTheme.accent : PadTheme.value)
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .frame(width: PadMetrics.buttonSize, height: PadMetrics.buttonSize)
                .contentShape(Circle())
                .overlay(alignment: .topTrailing) {
                    if isIncomplete {
                        Circle().fill(PadTheme.caution).frame(width: 10, height: 10).offset(x: -1, y: 1)
                    }
                }
        }
        .buttonStyle(.plain)
        .padClearGlassCircle()
        .accessibilityLabel("Map layers")
        .accessibilityValue(isIncomplete ? "Something switched on has no current data" : "")
    }
}
