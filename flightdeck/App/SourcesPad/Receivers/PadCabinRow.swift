import FlightDeckKit
import SwiftUI

/// Only receiver details show the device pressure comparison.
struct PadCabinRow: View {
    let height: Double
    let details: CabinDetails?

    var body: some View {
        switch details?.behaviour {
        case .outside:
            PadValueRow(label: PadDevice.name, value: PadFormat.feet(height),
                        detail: details?.deltaFt.map { String(format: "%+.0f ft from panel pressure altitude", $0) })
        case .pressurized:
            PadValueRow(label: "Cabin", value: PadFormat.feet(height),
                        detail: details?.differentialPsi.map { String(format: "%.1f psi differential", $0) })
        default:
            PadValueRow(label: "Cabin pressure altitude", value: PadFormat.feet(height), detail: "Device sensor only")
        }
        if let observation {
            PadDivider()
            PadValueRow(label: "Pressure check", value: observation, detail: "For flight review")
        }
    }

    private var observation: String? {
        switch details?.finding {
        case .staticBlocked: "Panel altitude held steady as GPS altitude changed"
        case .cabinLeak: "Cabin altitude rose in level flight"
        case .oldSetting: "Baro and GPS drifted apart"
        case .vent: "Brief cabin pressure change"
        case .clear, nil: nil
        }
    }
}
