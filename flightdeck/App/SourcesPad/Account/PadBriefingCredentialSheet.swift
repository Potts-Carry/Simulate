import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Account, sync between devices, pilot and aircraft.
struct PadBriefingCredentialSheet: View {
    var controller: FlightDeckController?

    @Environment(\.dismiss) private var dismiss
    @State private var presented: Presented?
    @State private var page: Page?
    private let store = BriefingSettingsStore()

    private enum Presented: Identifiable {
        case pilot, aircraft

        var id: Self { self }
    }

    private enum Page {
        case createAccount, passkeys
    }

    var body: some View {
        NavigationStack {
            PadPage {
                #if FLIGHTDECK_STAGING
                PadStagingEnvironmentBanner(subtitle: "Accounts and sync are for tests only")
                #endif
                if let settings = store.oidcSettings(), let session = store.oidcSession {
                    account(settings, session)
                } else {
                    unavailable
                }
                if let controller {
                    PadAccountSyncSection(controller: controller)
                    PadAccountProfileSection(
                        controller: controller, onPilot: { presented = .pilot }, onAircraft: { presented = .aircraft }
                    )
                }
            }
            .navigationTitle("Account")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .navigationDestination(item: $page) { page in
                if let settings = store.oidcSettings(), let session = store.oidcSession {
                    destination(page, settings, session)
                }
            }
        }
        .padSheet()
        .sheet(item: $presented) { item in
            sheet(item)
                .presentationDetents([.large])
                .presentationDragIndicator(.visible)
        }
    }

    @ViewBuilder
    private func destination(_ page: Page, _ settings: OidcSettings, _ session: OidcSession) -> some View {
        switch page {
        case .createAccount:
            PadCreateAccountPage(
                settings: settings, relyingPartyId: store.oidcRelyingPartyId(), oidc: session,
                onCreated: { dismiss() }
            )
        case .passkeys:
            PadPasskeysPage(
                settings: settings, relyingPartyId: store.oidcRelyingPartyId(), oidc: session, controller: controller
            )
        }
    }

    private func account(_ settings: OidcSettings, _ session: OidcSession) -> some View {
        PadOidcAccountSection(
            settings: settings,
            relyingPartyId: store.oidcRelyingPartyId(),
            oidc: session,
            onOpenCreateAccount: { page = .createAccount },
            onOpenPasskeys: { page = .passkeys },
            onSignInSuccess: { dismiss() }
        )
    }

    private var unavailable: some View {
        PadSection("Account") {
            PadPlaceholder(
                kind: .failed, title: "Sign-in is not available",
                message: "This copy of the app has no sign-in service. Briefings, filing and sync need one."
            )
            #if DEBUG
            PadDivider()
            PadPlaceholder(
                kind: .empty, title: "For developers", message: "Set FLIGHTDECK_OIDC_ISSUER in Local.xcconfig."
            )
            #endif
        }
    }

    @ViewBuilder
    private func sheet(_ item: Presented) -> some View {
        switch item {
        case .pilot:
            if let controller { PadPilotProfileSheet(controller: controller) }
        case .aircraft:
            if let controller { PadVehicleEditorSheet(controller: controller) }
        }
    }
}
