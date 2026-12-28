import FlightDeckKit
import SwiftUI

/// What the map can do about a route edit while the aircraft flies. The map stays with the aircraft
/// until the pilot taps.
enum PadRouteEditNotice: Equatable {
    /// The edit is somewhere else.
    case elsewhere([MapPlace])
    /// The map went there and left the aircraft, which it followed this way and from this near.
    case away(MapFollowMode, zoom: Double, pitchDeg: Double)
}

struct PadRouteEditPrompt: View {
    let notice: PadRouteEditNotice
    let onShow: ([MapPlace]) -> Void
    let onReturn: (MapFollowMode, _ zoom: Double, _ pitchDeg: Double) -> Void
    let onDismiss: () -> Void

    var body: some View {
        PadMapNotice {
            switch notice {
            case .elsewhere:
                Text("The change is out of view").font(.padDetail)
            case .away:
                Text("The map has left the aircraft").font(.padDetail)
            }
        } actions: {
            switch notice {
            case let .elsewhere(places): Button("Show on map") { onShow(places) }
            case let .away(mode, zoom, pitchDeg):
                Button("Back to aircraft") { onReturn(mode, zoom, pitchDeg) }
            }
            Button(action: onDismiss) { Image(systemName: "xmark").frame(width: 32) }
                .accessibilityLabel("Dismiss")
        }
    }
}
