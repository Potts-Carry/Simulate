import AuthenticationServices
import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import SwiftUI
import UIKit

/// "Account" section on the briefing credential page: sign in / out with the identity service.
struct PadOidcAccountSection: View {
    let settings: OidcSettings
    var relyingPartyId: String? = nil
    let oidc: OidcSession
    var showsDeviceCredentialNote = true
    var onOpenCreateAccount: (() -> Void)? = nil
    var onSignedOut: (() -> Void)? = nil
    var onSignInSuccess: (() -> Void)? = nil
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
        showsDeviceCredentialNote: Bool = true,
        onOpenCreateAccount: (() -> Void)? = nil,
        onSignedOut: (() -> Void)? = nil,
        onSignInSuccess: (() -> Void)? = nil
    ) {
        self.settings = settings
        self.relyingPartyId = relyingPartyId
        self.oidc = oidc
        self.showsDeviceCredentialNote = showsDeviceCredentialNote
        self.onOpenCreateAccount = onOpenCreateAccount
        self.onSignedOut = onSignedOut
        self.onSignInSuccess = onSignInSuccess
        _signedIn = State(initialValue: oidc.isSignedIn)
        let cached = OidcAccountIdentityStore().load(for: settings)
        _identityLabel = State(initialValue: cached?.displayLabel)
        _emailUnverified = State(initialValue: cached != nil && cached?.email == nil)
    }

    var body: some View {
        Section {
            HStack {
                Image(systemName: signedIn ? "person.crop.circle.badge.checkmark" : "person.crop.circle")
                    .foregroundStyle(signedIn ? .green : .secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text(signedIn ? "Signed in" : "Not signed in")
                    if signedIn, let identityLabel, !identityLabel.isEmpty {
                        Text(identityLabel)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    if signedIn, emailUnverified {
                        Text("Email not verified — verify your email before filing flight plans.")
                            .font(.caption2)
                            .foregroundStyle(.orange)
                    }
                }
                Spacer()
                if working { ProgressView() }
            }
            if signedIn {
                Button("Sign out", role: .destructive) {
                    Task {
                        working = true
                        message = nil
                        await OidcAccountIdentityStore.signOutAndClearIdentity(session: oidc, settings: settings)
                        signedIn = false
                        identityLabel = nil
                        emailUnverified = false
                        working = false
                        NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
                        onSignedOut?()
                    }
                }
                .disabled(working)
            } else {
                Button {
                    triggerPasskeySignIn()
                } label: {
                    Label("Sign in with a passkey", systemImage: "person.badge.key")
                }
                .disabled(working)

                Button {
                    onOpenCreateAccount?()
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Label("Create a new account", systemImage: "person.crop.circle.badge.plus")
                        Text("First time here")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                .disabled(working)

                Button {
                    triggerBrowserSignIn()
                } label: {
                    Label("Sign in on the web", systemImage: "safari")
                }
                .disabled(working)
            }
            if let message, !message.isEmpty {
                Text(message).font(.footnote).foregroundStyle(.red)
            }
        } header: {
            Text("Account")
        } footer: {
            Text(showsDeviceCredentialNote
                ? "Briefings and flight plan filing use your OIDC account once you sign in. The device credential below only covers legacy briefings."
                : "Briefings and flight plan filing use your account.")
        }
        // The session can end on its own (refresh token expired or revoked): re-read it.
        .onAppear {
            syncDisplayedState()
        }
        .onReceive(NotificationCenter.default.publisher(for: .briefingSignInRequired)) { _ in
            syncDisplayedState()
        }
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
            syncDisplayedState()
        }
    }

    private func triggerPasskeySignIn() {
        Task {
            working = true
            message = nil
            defer { working = false }
            do {
                try await authCoordinator.signIn(
                    settings: settings,
                    relyingPartyId: relyingPartyId,
                    into: oidc,
                    mode: .interactive
                )
                syncDisplayedState()
                if signedIn {
                    onSignInSuccess?()
                }
            } catch let e as ASAuthorizationError where e.code == .canceled {
                message = nil
            } catch let e as ASWebAuthenticationSessionError where e.code == .canceledLogin {
                message = nil
            } catch let challengeErr as AuthorizationChallengeError {
                message = challengeErr.localizedDescription
            } catch {
                message = error.localizedDescription
            }
        }
    }

    private func triggerBrowserSignIn() {
        Task {
            working = true
            message = nil
            defer { working = false }
            do {
                try await authCoordinator.signInInBrowser(settings: settings, into: oidc)
                syncDisplayedState()
                if signedIn {
                    onSignInSuccess?()
                }
            } catch let e as ASWebAuthenticationSessionError where e.code == .canceledLogin {
                message = nil
            } catch {
                message = error.localizedDescription
            }
        }
    }

    private func syncDisplayedState() {
        signedIn = oidc.isSignedIn
        let cached = OidcAccountIdentityStore().load(for: settings)
        identityLabel = cached?.displayLabel
        emailUnverified = (cached != nil && cached?.email == nil)
    }
}
