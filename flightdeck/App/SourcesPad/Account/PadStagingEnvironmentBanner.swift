#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// Says that this build talks to test services, and to which. Production builds do not contain it.
struct PadStagingEnvironmentBanner: View {
    var subtitle: String?

    @State private var isOpen = false
    private let store = BriefingSettingsStore()

    private var relayHost: String { store.loadSettings().normalizedBaseURL?.host ?? "no server" }

    var body: some View {
        PadSection {
            PadDisclosureRow(
                label: "Test system",
                detail: [subtitle, relayHost].compactMap { $0 }.joined(separator: ". "),
                status: .caution, isOpen: $isOpen
            )
            if isOpen {
                PadDivider()
                PadValueRow(label: "App", value: Bundle.main.bundleIdentifier ?? "Unknown")
                PadDivider()
                PadValueRow(label: "Server", value: store.loadSettings().baseURLString)
                PadDivider()
                PadValueRow(label: "Sign-in server", value: store.oidcSettings()?.issuer.host ?? "None")
                PadDivider()
                PadValueRow(label: "Domain of the passkeys", value: store.oidcRelyingPartyId() ?? "None")
                PadDivider()
                PadValueRow(label: "Test NOTAMs", value: "Allowed")
            }
        }
    }
}
#endif
