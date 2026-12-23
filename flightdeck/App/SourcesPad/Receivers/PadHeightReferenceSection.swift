import FlightDeckKit
import SwiftUI

/// What altitudes are measured from.
struct PadHeightReferenceSection: View {
    let controller: FlightDeckController

    var body: some View {
        PadSection("Altitudes") {
            PadMenuRow(
                label: "Measured from", detail: controller.earthVerticalDatum.explanation,
                selection: Binding { controller.earthVerticalDatum } set: { controller.setEarthVerticalDatum($0) }
            ) {
                ForEach(EarthVerticalDatum.allCases) { Text($0.fullName).tag($0) }
            }
        }
    }
}

extension EarthVerticalDatum {
    var fullName: String {
        switch self {
        case .egm96Msl: "Mean sea level (MSL)"
        case .wgs84Hae: "WGS 84 ellipsoid (HAE)"
        }
    }

    var explanation: String {
        switch self {
        case .egm96Msl: "As on charts and altimeters"
        case .wgs84Hae: "As GPS computes it. Can differ from charts by more than 100 ft."
        }
    }
}
