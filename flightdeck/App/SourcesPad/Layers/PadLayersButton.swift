import FlightDeckKit
import SwiftUI

/// Shows which kind of map there is and opens the layers panel, which changes it. A dot says that something
/// switched on cannot be shown.
struct PadLayersButton: View {
    let controller: FlightDeckController
    let layers: PadLayerConfiguration
    let ground: MapGround
    @Binding var isExpanded: Bool

    var body: some View {
        let isIncomplete = controller.primaryBody == .earth && layers.lacksData(in: controller.dataPackStore)
        Button { isExpanded.toggle() } label: {
            Image(systemName: ground == .planet ? controller.primaryBody.symbolName : ground.symbolName)
                .font(.headline)
                .contentTransition(.symbolEffect(.replace))
                .foregroundStyle(isExpanded ? AnyShapeStyle(PadTheme.accent) : AnyShapeStyle(.primary))
                .padMapButtonSize()
                .overlay(alignment: .topTrailing) {
                    if isIncomplete {
                        Circle().fill(PadTheme.caution).frame(width: 10, height: 10).offset(x: -8, y: 8)
                    }
                }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Map layers")
        .accessibilityValue(isIncomplete ? "\(ground.name). Something switched on has no current data" : ground.name)
    }
}
