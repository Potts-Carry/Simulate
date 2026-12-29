import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Offers an account when the app starts without one. Everything except filing, briefings and sync
/// works without it, so the pilot can always go on.
struct PadSignInSheet: View {
    let settings: OidcSettings
    let relyingPartyId: String?
    let oidc: OidcSession
    var failure: String?
    let onSignedIn: () -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var page: Page?

    private enum Page {
        case createAccount
    }

    var body: some View {
        NavigationStack {
            PadPage {
                VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                    Text("Your plans on every device").font(.padTitle)
                    Text("With an account you can get briefings and file flight plans. The map, charts and planning work without one.")
                        .font(.padBody)
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, PadStyle.Space.large)
                PadOidcAccountSection(
                    settings: settings, relyingPartyId: relyingPartyId, oidc: oidc, failure: failure, hasHeading: false,
                    onOpenCreateAccount: { page = .createAccount }, onSignInSuccess: finish
                )
            }
            .navigationTitle("Sign in")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Not now") { dismiss() }
                }
            }
            .navigationDestination(item: $page) { _ in
                PadCreateAccountPage(
                    settings: settings, relyingPartyId: relyingPartyId, oidc: oidc, onCreated: finish
                )
            }
        }
        .padSheet()
    }

    private func finish() {
        onSignedIn()
        dismiss()
    }
}
