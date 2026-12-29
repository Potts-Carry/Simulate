import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Account, sync between devices, pilot and aircraft.
struct PadBriefingCredentialSheet: View {
    var controller: FlightDeckController?

    @Environment(\.dismiss) private var dismiss
    @State private var presented: Presented?
    @State private var isCreatingAccount = false
    @State private var showsPasskeys = false
    private let store = BriefingSettingsStore()

    private enum Presented: Identifiable {
        case pilot, aircraft

        var id: Self { self }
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
            .navigationDestination(isPresented: $isCreatingAccount) {
                if let settings = store.oidcSettings(), let session = store.oidcSession {
                    PadCreateAccountPage(
                        settings: settings, relyingPartyId: store.oidcRelyingPartyId(), oidc: session,
                        onCreated: { dismiss() }
                    )
                }
            }
            .navigationDestination(isPresented: $showsPasskeys) {
                if let settings = store.oidcSettings(), let session = store.oidcSession {
                    PadPasskeysPage(
                        settings: settings, relyingPartyId: store.oidcRelyingPartyId(), oidc: session,
                        controller: controller
                    )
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

    private func account(_ settings: OidcSettings, _ session: OidcSession) -> some View {
        PadOidcAccountSection(
            settings: settings,
            relyingPartyId: store.oidcRelyingPartyId(),
            oidc: session,
            onOpenCreateAccount: { isCreatingAccount = true },
            onOpenPasskeys: { showsPasskeys = true },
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
