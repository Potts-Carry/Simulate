import AuthenticationServices
import AuthgateKit
import CryptoKit
import FlightDeckAuth
import FlightDeckKit
import Foundation
import UIKit

enum PadPasskeyAssertionMode: Sendable {
    case immediatelyAvailable
    case interactive
}

enum PadPasskeyLaunchOutcome: Equatable {
    case signedIn
    case showSignInScreen(initialError: String? = nil, showBrowserFallback: Bool = false)
}

/// Lets the pilot use or create a passkey in the sheet of the system: on this device, on another one
/// by a QR code, or on a security key.
@MainActor
final class PadPasskeyAuthenticator: NSObject, ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding {
    private enum PendingOperation {
        case assertion(CheckedContinuation<WebAuthnAssertionPayload, Error>)
        case registration(CheckedContinuation<WebAuthnRegistrationPayload, Error>)
    }

    private var pending: PendingOperation?
    private var activeController: ASAuthorizationController?
    /// Takes what a passkey gives for the key of the synced data.
    private let syncMaterial: PasskeyPrfHandoffStore

    init(syncMaterial: PasskeyPrfHandoffStore = .shared) {
        self.syncMaterial = syncMaterial
    }

    func performAssertion(
        options: WebAuthnRequestOptions,
        mode: PadPasskeyAssertionMode
    ) async throws -> WebAuthnAssertionPayload {
        guard let challengeData = AuthorizationChallengeBase64URL.decode(options.challenge) else {
            throw AuthorizationChallengeError.invalidResponse("Server returned invalid base64url challenge.")
        }

        // A security key always shows a sheet, so it is not asked when only a silent answer is wanted.
        let requests: [ASAuthorizationRequest] = switch mode {
        case .immediatelyAvailable: [PadPasskeyRequests.passkey(options, challenge: challengeData)]
        case .interactive:
            [
                PadPasskeyRequests.passkey(options, challenge: challengeData),
                PadPasskeyRequests.securityKey(options, challenge: challengeData),
            ]
        }
        let requestOptions: ASAuthorizationController.RequestOptions =
            (mode == .immediatelyAvailable) ? [.preferImmediatelyAvailableCredentials] : []

        return try await withCheckedThrowingContinuation { cont in
            self.pending = .assertion(cont)
            let controller = ASAuthorizationController(authorizationRequests: requests)
            controller.delegate = self
            controller.presentationContextProvider = self
            self.activeController = controller
            controller.performRequests(options: requestOptions)
        }
    }

    func performRegistration(options: WebAuthnCreationOptions) async throws -> WebAuthnRegistrationPayload {
        guard let challengeData = AuthorizationChallengeBase64URL.decode(options.challenge),
              let userIdData = AuthorizationChallengeBase64URL.decode(options.user.id)
        else {
            throw AuthorizationChallengeError.invalidResponse("Server returned invalid registration challenge or user id.")
        }

        let requests: [ASAuthorizationRequest] = [
            PadPasskeyRequests.newPasskey(options, challenge: challengeData, userID: userIdData),
            PadPasskeyRequests.newSecurityKey(options, challenge: challengeData, userID: userIdData),
        ]

        return try await withCheckedThrowingContinuation { cont in
            self.pending = .registration(cont)
            let controller = ASAuthorizationController(authorizationRequests: requests)
            controller.delegate = self
            controller.presentationContextProvider = self
            self.activeController = controller
            controller.performRequests()
        }
    }

    static func reportUnknownPublicKeyCredential(relyingPartyIdentifier: String, credentialID: Data) async {
        if #available(iOS 26.2, *) {
            try? await ASCredentialDataManager().reportUnknownPublicKeyCredential(
                relyingPartyIdentifier: relyingPartyIdentifier,
                credentialID: credentialID
            )
        } else if #available(iOS 26.0, *) {
            try? await ASCredentialUpdater().reportUnknownPublicKeyCredential(
                relyingPartyIdentifier: relyingPartyIdentifier,
                credentialID: credentialID
            )
        }
    }

    func presentationAnchor(for _: ASAuthorizationController) -> ASPresentationAnchor {
        UIApplication.shared.connectedScenes
            .compactMap { ($0 as? UIWindowScene)?.keyWindow }
            .first ?? ASPresentationAnchor()
    }

    nonisolated func authorizationController(
        controller _: ASAuthorizationController,
        didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        Task { @MainActor in
            guard let pending = self.pending else { return }
            self.pending = nil
            self.activeController = nil

            switch pending {
            case let .assertion(cont):
                guard let assertion = authorization.credential as? any ASAuthorizationPublicKeyCredentialAssertion else {
                    cont.resume(throwing: ASAuthorizationError(.invalidResponse))
                    return
                }
                keepSyncSecret(PadPasskeyRequests.syncSecret(of: assertion), of: assertion.credentialID)
                let rawUserID: Data? = assertion.userID
                cont.resume(
                    returning: WebAuthnAssertionPayload(
                        credentialID: assertion.credentialID,
                        authenticatorData: assertion.rawAuthenticatorData,
                        clientDataJSON: assertion.rawClientDataJSON,
                        signature: assertion.signature,
                        userHandle: rawUserID.flatMap { $0.isEmpty ? nil : $0 }
                    )
                )

            case let .registration(cont):
                guard let reg = authorization.credential as? any ASAuthorizationPublicKeyCredentialRegistration,
                      let attestation = reg.rawAttestationObject
                else {
                    cont.resume(throwing: ASAuthorizationError(.invalidResponse))
                    return
                }
                keepSyncSecret(PadPasskeyRequests.syncSecret(of: reg), of: reg.credentialID)
                cont.resume(
                    returning: WebAuthnRegistrationPayload(
                        credentialID: reg.credentialID,
                        attestationObject: attestation,
                        clientDataJSON: reg.rawClientDataJSON
                    )
                )
            }
        }
    }

    nonisolated func authorizationController(
        controller _: ASAuthorizationController,
        didCompleteWithError error: Error
    ) {
        Task { @MainActor in
            guard let pending = self.pending else { return }
            self.pending = nil
            self.activeController = nil
            switch pending {
            case let .assertion(cont):
                cont.resume(throwing: error)
            case let .registration(cont):
                cont.resume(throwing: error)
            }
        }
    }

    private func keepSyncSecret(_ secret: Data?, of credentialID: Data) {
        let salt = DocSyncCrypto.globalPrfSalt()
        guard let secret, secret.count == 32, salt.count == 32 else { return }
        syncMaterial.store(
            PasskeyPrfAssertionMaterial(
                credentialId: AuthorizationChallengeBase64URL.encode(credentialID), prfSecret: secret, prfSalt: salt
            )
        )
    }
}

/// Shared coordinator running `AuthorizationChallengeClient` + `PadPasskeyAuthenticator` + web fallback
/// and persisting session tokens/claims identically for launch check, onboarding sheet, and Account view.
@MainActor
final class PadPasskeyAuthCoordinator {
    private let authenticator = PadPasskeyAuthenticator()
    private let webSignIn = AuthgateWebSignIn()
    private let stateStore = OidcSignInStateStore()

    /// With `subject`, only a passkey of that account is accepted.
    func signIn(
        settings: OidcSettings,
        relyingPartyId: String?,
        into oidc: OidcSession,
        mode: PadPasskeyAssertionMode,
        subject: String? = nil
    ) async throws {
        let client = AuthorizationChallengeClient(settings: settings, relyingPartyId: relyingPartyId)
        do {
            let tokens = try await client.signIn(
                subject: subject,
                reportUnknownCredential: { rpId, credentialID in
                    await PadPasskeyAuthenticator.reportUnknownPublicKeyCredential(
                        relyingPartyIdentifier: rpId,
                        credentialID: credentialID
                    )
                },
                performAssertion: { [authenticator] options in
                    try await authenticator.performAssertion(options: options, mode: mode)
                }
            )
            await completeSignIn(tokens: tokens, settings: settings, into: oidc)
        } catch AuthorizationChallengeError.redirectToWeb where subject == nil {
            PasskeyPrfHandoffStore.shared.clear()
            try await signInInBrowser(settings: settings, into: oidc)
        } catch {
            PasskeyPrfHandoffStore.shared.clear()
            throw error
        }
    }

    /// Signs in again to the account that is signed in: to unlock its synced data on this device, or
    /// because the server wants a fresh sign-in for what comes next.
    func confirmAccount(settings: OidcSettings, relyingPartyId: String?, into oidc: OidcSession) async throws {
        let token = try await oidc.accessToken()
        let account = OidcJwtDecoder.decodeClaims(from: token, fallbackIssuer: settings.issuer.absoluteString)
        guard let account else { throw OidcError.notSignedIn }
        try await signIn(
            settings: settings, relyingPartyId: relyingPartyId, into: oidc, mode: .interactive, subject: account.subject
        )
    }

    func createAccount(
        settings: OidcSettings,
        relyingPartyId: String?,
        into oidc: OidcSession,
        displayName: String,
        onPhaseChange: (@MainActor @Sendable (AccountCreationPhase) -> Void)? = nil
    ) async throws {
        let client = AuthorizationChallengeClient(settings: settings, relyingPartyId: relyingPartyId)
        do {
            let tokens = try await client.createAccount(
                givenName: displayName,
                familyName: nil,
                onPhaseChange: { phase in
                    await MainActor.run {
                        onPhaseChange?(phase)
                    }
                },
                reportUnknownCredential: { rpId, credentialID in
                    await PadPasskeyAuthenticator.reportUnknownPublicKeyCredential(
                        relyingPartyIdentifier: rpId,
                        credentialID: credentialID
                    )
                },
                performRegistration: { [authenticator] options in
                    try await authenticator.performRegistration(options: options)
                }
            )
            await completeSignIn(tokens: tokens, settings: settings, into: oidc)
        } catch AuthorizationChallengeError.redirectToWeb {
            PasskeyPrfHandoffStore.shared.clear()
            try await signInInBrowser(settings: settings, into: oidc)
        } catch {
            PasskeyPrfHandoffStore.shared.clear()
            throw error
        }
    }

    func signInInBrowser(settings: OidcSettings, into oidc: OidcSession) async throws {
        try await webSignIn.signInWithWeb(
            settings: settings,
            into: oidc,
            prefersEphemeralWebBrowserSession: true,
            prompt: "login",
            extraQueryItems: Self.extraAuthorizeItems(for: settings)
        )
        stateStore.clearSignedOutByUser(for: settings)
        _ = try? await OidcAccountIdentityStore.refreshAndCacheIdentity(session: oidc, settings: settings)
        NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
    }

    /// Cold-start behavior:
    /// - Retries any offline-queued revocation first.
    /// - Only auto-prompts if not signed in AND the user has not explicitly signed out.
    /// - Collapses all no-credential/cancel outcomes into `.showSignInScreen` without re-prompting.
    func attemptLaunchSignIn(
        settings: OidcSettings,
        relyingPartyId: String?,
        into oidc: OidcSession
    ) async -> PadPasskeyLaunchOutcome {
        await OidcSignOutService().retryPendingRevocation(for: settings)
        let decision = PasskeyLaunchPolicy.coldStartDecision(
            isSignedIn: oidc.isSignedIn,
            signedOutByUser: stateStore.hasSignedOutByUser(for: settings)
        )
        switch decision {
        case .alreadySignedIn:
            return .signedIn
        case .showSignInScreen:
            return .showSignInScreen(initialError: nil, showBrowserFallback: false)
        case .attemptImmediatePasskey:
            do {
                try await signIn(
                    settings: settings,
                    relyingPartyId: relyingPartyId,
                    into: oidc,
                    mode: .immediatelyAvailable
                )
                return .signedIn
            } catch {
                let outcome = PasskeyLaunchPolicy.outcomeForLaunchError(
                    error,
                    isNoCredentialError: { $0 is ASAuthorizationError }
                )
                switch outcome {
                case .signedIn:
                    return .signedIn
                case let .showSignInScreen(initialError, showBrowserFallback):
                    return .showSignInScreen(
                        initialError: initialError,
                        showBrowserFallback: showBrowserFallback
                    )
                }
            }
        }
    }

    private func completeSignIn(tokens: OidcTokens, settings: OidcSettings, into oidc: OidcSession) async {
        await oidc.signedIn(with: tokens)
        stateStore.clearSignedOutByUser(for: settings)
        _ = try? await OidcAccountIdentityStore.refreshAndCacheIdentity(session: oidc, settings: settings)
        NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
    }

    static func extraAuthorizeItems(for settings: OidcSettings) -> [URLQueryItem] {
        if settings.issuer.host?.lowercased().hasSuffix("sokoly.systems") == true {
            return [URLQueryItem(name: "passkey", value: "auto")]
        }
        return []
    }
}
