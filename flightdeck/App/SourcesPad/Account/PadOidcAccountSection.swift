import AuthenticationServices
import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI

/// Signs in to the identity service and out of it.
struct PadOidcAccountSection: View {
    let settings: OidcSettings
    var relyingPartyId: String?
    let oidc: OidcSession
    /// False where the screen around it already says what an account is for.
    let hasHeading: Bool
    var onOpenCreateAccount: (() -> Void)?
    var onOpenPasskeys: (() -> Void)?
    var onSignInSuccess: (() -> Void)?

    @State private var signedIn: Bool
    @State private var identityLabel: String?
    @State private var emailUnverified: Bool
    @State private var working = false
    @State private var message: String?
    @State private var authCoordinator = PadPasskeyAuthCoordinator()

    init(
        settings: OidcSettings,
        relyingPartyId: String? = nil,
        oidc: OidcSession,
        failure: String? = nil,
        hasHeading: Bool = true,
        onOpenCreateAccount: (() -> Void)? = nil,
        onOpenPasskeys: (() -> Void)? = nil,
        onSignInSuccess: (() -> Void)? = nil
    ) {
        self.settings = settings
        self.relyingPartyId = relyingPartyId
        self.oidc = oidc
        self.hasHeading = hasHeading
        self.onOpenCreateAccount = onOpenCreateAccount
        self.onOpenPasskeys = onOpenPasskeys
        self.onSignInSuccess = onSignInSuccess
        _signedIn = State(initialValue: oidc.isSignedIn)
        _message = State(initialValue: failure)
        let cached = OidcAccountIdentityStore().load(for: settings)
        _identityLabel = State(initialValue: cached?.displayLabel)
        _emailUnverified = State(initialValue: cached != nil && cached?.email == nil)
    }

    var body: some View {
        PadSection(hasHeading ? "Account" : nil, note: note) {
            if signedIn { identity } else { choices }
            if working {
                PadDivider()
                PadPlaceholder(kind: .loading, title: signedIn ? "Signing out" : "Signing in")
            }
            if let message, !message.isEmpty {
                PadDivider()
                PadStatusLabel(status: .stop, text: message).padRow()
            }
        }
        // The session can end on its own, when its token expires or is revoked.
        .onAppear(perform: syncDisplayedState)
        .onReceive(NotificationCenter.default.publisher(for: .briefingSignInRequired)) { _ in
            syncDisplayedState()
        }
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
            syncDisplayedState()
        }
    }

    private var note: String? {
        signedIn || !hasHeading ? nil : "Briefings, filing and sync between devices need an account."
    }

    @ViewBuilder
    private var identity: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            PadStatusLabel(status: .good, text: "Signed in")
            if let identityLabel, !identityLabel.isEmpty {
                Text(identityLabel).font(.padBody)
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
        if emailUnverified {
            PadDivider()
            PadStatusLabel(
                status: .caution, text: "Your email address is not verified. Verify it before you file a flight plan."
            ).padRow()
        }
        if let onOpenPasskeys {
            PadDivider()
            PadLinkRow(
                label: "Passkeys", detail: "Add one for another phone, tablet or computer", action: onOpenPasskeys
            )
            .disabled(working)
        }
        PadDivider()
        PadActionRow(title: "Sign out", role: .destructive, action: signOut).disabled(working)
    }

    @ViewBuilder
    private var choices: some View {
        Button(action: signInWithPasskey) {
            Label("Sign in with a passkey", systemImage: "person.badge.key").frame(maxWidth: .infinity)
        }
        .padButton(isFirst: true)
        .controlSize(.large)
        .disabled(working)
        .padRow()
        PadDivider()
        PadActionRow(title: "Create an account", detail: "If this is your first time here") { onOpenCreateAccount?() }
            .disabled(working)
        PadDivider()
        PadActionRow(title: "Sign in on the web", action: signInInBrowser).disabled(working)
    }
}

// MARK: - Sign-in

extension PadOidcAccountSection {
    private func signOut() {
        Task {
            working = true
            message = nil
            await OidcAccountIdentityStore.signOutAndClearIdentity(session: oidc, settings: settings)
            signedIn = false
            identityLabel = nil
            emailUnverified = false
            working = false
            NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
        }
    }

    private func signInWithPasskey() {
        signIn {
            try await authCoordinator.signIn(
                settings: settings, relyingPartyId: relyingPartyId, into: oidc, mode: .interactive
            )
        }
    }

    private func signInInBrowser() {
        signIn { try await authCoordinator.signInInBrowser(settings: settings, into: oidc) }
    }

    private func signIn(_ attempt: @escaping @MainActor () async throws -> Void) {
        Task {
            working = true
            message = nil
            defer { working = false }
            do {
                try await attempt()
                syncDisplayedState()
                if signedIn { onSignInSuccess?() }
            } catch let error as ASAuthorizationError where error.code == .canceled {
                // The pilot closed the passkey sheet.
            } catch let error as ASWebAuthenticationSessionError where error.code == .canceledLogin {
                // The pilot closed the sign-in page.
            } catch {
                message = error.localizedDescription
            }
        }
    }

    private func syncDisplayedState() {
        signedIn = oidc.isSignedIn
        let cached = OidcAccountIdentityStore().load(for: settings)
        identityLabel = cached?.displayLabel
        emailUnverified = cached != nil && cached?.email == nil
    }
}
