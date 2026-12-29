import FlightDeckKit
import SwiftUI

/// Shows in the plan whether the flight is on the device, and opens what it consists of.
struct PadPlanPackSection: View {
    let controller: FlightDeckController
    let onOpen: () -> Void

    @State private var reading: PadFlightPackReading?

    var body: some View {
        PadSection {
            Button(action: onOpen) {
                HStack(spacing: PadStyle.Space.medium) {
                    PadFlightPackHeadlineLabel(headline: PadFlightPackHeadline(reading, of: controller))
                    Spacer(minLength: PadStyle.Space.medium)
                    PadDisclosure()
                }
                .padRow()
            }
            .buttonStyle(.plain)
        }
        .padFlightPackReading($reading, of: controller)
    }
}
