import AuthenticationServices
import AuthgateKit
import CryptoKit
import FlightDeckAuth
import FlightDeckKit
import Foundation
import SwiftUI
import UIKit

/// Native `ASAuthorizationController` Passkey PRF authenticator for `FlightDeckXR` (`visionOS 2.0+`).
/// Requests the deterministic 32-byte WebAuthn PRF salt so `DocSyncKeyWrap` can automatically unwrap
/// the account SMK from iCloud Keychain or cloud keywraps and unlock `CockpitFeed` without manual keys.
@MainActor
final class XrPasskeyAuthenticator: NSObject, ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding {
    private enum PendingOperation {
        case assertion(CheckedContinuation<WebAuthnAssertionPayload, Error>)
        case registration(CheckedContinuation<WebAuthnRegistrationPayload, Error>)
    }

    private var pending: PendingOperation?
    private var activeController: ASAuthorizationController?

    func performAssertion(
        options: WebAuthnRequestOptions,
        immediatelyAvailable: Bool = false
    ) async throws -> WebAuthnAssertionPayload {
        guard let challengeData = AuthorizationChallengeBase64URL.decode(options.challenge) else {
            throw AuthorizationChallengeError.invalidResponse("Server returned invalid base64url challenge.")
        }

        let provider = ASAuthorizationPlatformPublicKeyCredentialProvider(relyingPartyIdentifier: options.rpId)
        let req = provider.createCredentialAssertionRequest(challenge: challengeData)
        if !options.allowCredentials.isEmpty {
            let descriptors = options.allowCredentials.compactMap { cred -> ASAuthorizationPlatformPublicKeyCredentialDescriptor? in
                guard let idData = AuthorizationChallengeBase64URL.decode(cred.id) else { return nil }
                return ASAuthorizationPlatformPublicKeyCredentialDescriptor(credentialID: idData)
            }
            if !descriptors.isEmpty {
                req.allowedCredentials = descriptors
            }
        }
        if let uv = Self.userVerificationPreference(from: options.userVerification) {
            req.userVerificationPreference = uv
        }
        if #available(visionOS 2.0, iOS 18.0, macOS 15.0, *) {
            let salt = DocSyncCrypto.globalPrfSalt()
            if salt.count == 32 {
                req.prf = .inputValues(
                    ASAuthorizationPublicKeyCredentialPRFAssertionInput.InputValues(saltInput1: salt)
                )
            }
        }
        let requestOptions: ASAuthorizationController.RequestOptions =
            immediatelyAvailable ? [.preferImmediatelyAvailableCredentials] : []

        return try await withCheckedThrowingContinuation { cont in
            self.pending = .assertion(cont)
            let controller = ASAuthorizationController(authorizationRequests: [req])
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

        let provider = ASAuthorizationPlatformPublicKeyCredentialProvider(relyingPartyIdentifier: options.rp.id)
        let req = provider.createCredentialRegistrationRequest(
            challenge: challengeData,
            name: options.user.name,
            userID: userIdData
        )
        if let uv = Self.userVerificationPreference(from: options.authenticatorSelection?.userVerification) {
            req.userVerificationPreference = uv
        }
        if let attestation = Self.attestationPreference(from: options.attestation) {
            req.attestationPreference = attestation
        }
        if #available(visionOS 2.0, iOS 18.0, macOS 15.0, *) {
            let salt = DocSyncCrypto.globalPrfSalt()
            if salt.count == 32 {
                req.prf = .inputValues(
                    ASAuthorizationPublicKeyCredentialPRFRegistrationInput.InputValues(saltInput1: salt)
                )
            }
        }

        return try await withCheckedThrowingContinuation { cont in
            self.pending = .registration(cont)
            let controller = ASAuthorizationController(authorizationRequests: [req])
            controller.delegate = self
            controller.presentationContextProvider = self
            self.activeController = controller
            controller.performRequests()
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
                if #available(visionOS 2.0, iOS 18.0, macOS 15.0, *),
                   let platform = authorization.credential as? ASAuthorizationPlatformPublicKeyCredentialAssertion,
                   let first = platform.prf?.first {
                    let secret = first.withUnsafeBytes { Data($0) }
                    let salt = DocSyncCrypto.globalPrfSalt()
                    if secret.count == 32, salt.count == 32 {
                        PasskeyPrfHandoffStore.shared.store(
                            PasskeyPrfAssertionMaterial(
                                credentialId: Self.base64UrlEncode(platform.credentialID),
                                prfSecret: secret,
                                prfSalt: salt
                            )
                        )
                    }
                }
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
                guard let reg = authorization.credential as? ASAuthorizationPlatformPublicKeyCredentialRegistration,
                      let attestation = reg.rawAttestationObject
                else {
                    cont.resume(throwing: ASAuthorizationError(.invalidResponse))
                    return
                }
                if #available(visionOS 2.0, iOS 18.0, macOS 15.0, *),
                   let first = reg.prf?.first {
                    let secret = first.withUnsafeBytes { Data($0) }
                    let salt = DocSyncCrypto.globalPrfSalt()
                    if secret.count == 32, salt.count == 32 {
                        PasskeyPrfHandoffStore.shared.store(
                            PasskeyPrfAssertionMaterial(
                                credentialId: Self.base64UrlEncode(reg.credentialID),
                                prfSecret: secret,
                                prfSalt: salt
                            )
                        )
                    }
                }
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

    private static func userVerificationPreference(from raw: String?) -> ASAuthorizationPublicKeyCredentialUserVerificationPreference? {
        switch raw?.lowercased() {
        case "required": .required
        case "preferred": .preferred
        case "discouraged": .discouraged
        default: nil
        }
    }

    private static func attestationPreference(from raw: String?) -> ASAuthorizationPublicKeyCredentialAttestationKind? {
        switch raw?.lowercased() {
        case "none": ASAuthorizationPublicKeyCredentialAttestationKind.none
        case "indirect": .indirect
        case "direct": .direct
        case "enterprise": .enterprise
        default: nil
        }
    }

    private static func base64UrlEncode(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }
}

/// Coordinates Passkey PRF sign-in, account creation, and web fallback for `FlightDeckXR`.
@MainActor
private final class XrPasskeyAuthCoordinator {
    private let authenticator = XrPasskeyAuthenticator()
    private let webSignIn = AuthgateWebSignIn()
    private let stateStore = OidcSignInStateStore()

    func signIn(
        settings: OidcSettings,
        relyingPartyId: String?,
        into oidc: OidcSession,
        immediatelyAvailable: Bool = false
    ) async throws {
        let client = AuthorizationChallengeClient(settings: settings, relyingPartyId: relyingPartyId)
        do {
            let tokens = try await client.signIn(
                reportUnknownCredential: { _, _ in },
                performAssertion: { [authenticator] options in
                    try await authenticator.performAssertion(
                        options: options,
                        immediatelyAvailable: immediatelyAvailable
                    )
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
                reportUnknownCredential: { _, _ in },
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
        let extraItems: [URLQueryItem] =
            settings.issuer.host?.lowercased().hasSuffix("sokoly.systems") == true
            ? [URLQueryItem(name: "passkey", value: "auto")]
            : []
        try await webSignIn.signInWithWeb(
            settings: settings,
            into: oidc,
            prefersEphemeralWebBrowserSession: true,
            prompt: "login",
            extraQueryItems: extraItems
        )
        stateStore.clearSignedOutByUser(for: settings)
        _ = try? await OidcAccountIdentityStore.refreshAndCacheIdentity(session: oidc, settings: settings)
        NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
    }

    private func completeSignIn(tokens: OidcTokens, settings: OidcSettings, into oidc: OidcSession) async {
        await oidc.signedIn(with: tokens)
        stateStore.clearSignedOutByUser(for: settings)
        _ = try? await OidcAccountIdentityStore.refreshAndCacheIdentity(session: oidc, settings: settings)
        NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
    }
}

/// Zero-key Account & End-to-End Encrypted Sync sheet for `FlightDeckXR`.
/// Displays iCloud Keychain / `DocSyncKeyWrap` sync status, `CockpitFeed` unlock state, and native
/// visionOS 2.0 Passkey PRF sign-in without any manual key entry.
struct XrAccountSyncSheet: View {
    @Bindable var controller: FlightDeckController
    @Environment(\.dismiss) private var dismiss

    private let settingsStore = BriefingSettingsStore()
    @State private var authCoordinator = XrPasskeyAuthCoordinator()
    @State private var signedIn = false
    @State private var identityLabel: String?
    @State private var emailUnverified = false
    @State private var showingCreateAccount = false
    @State private var displayName = ""
    @State private var workingAction: ActionKind?
    @State private var creationPhase: AccountCreationPhase?
    @State private var errorMessage: String?

    private enum ActionKind: Equatable {
        case passkeySignIn
        case unlockSync
        case createAccount
        case webSignIn
        case signOut
    }

    var body: some View {
        NavigationStack {
            Form {
                #if FLIGHTDECK_STAGING
                Section {
                    HStack(spacing: 8) {
                        Image(systemName: "hammer.fill")
                            .foregroundStyle(.orange)
                        Text("Staging Environment · auth-staging.sokoly.systems")
                            .font(.caption.monospaced().bold())
                            .foregroundStyle(.orange)
                    }
                }
                #endif

                accountSection
                syncAndCockpitFeedSection
                if let errorMessage, !errorMessage.isEmpty {
                    Section {
                        Text(errorMessage)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                }
            }
            .navigationTitle("Account & Sync")
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .navigationDestination(isPresented: $showingCreateAccount) {
                createAccountView
            }
            .onAppear {
                refreshIdentityState()
            }
            .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
                refreshIdentityState()
            }
        }
        .frame(minWidth: 520, minHeight: 500)
    }

    @ViewBuilder
    private var accountSection: some View {
        if let settings = settingsStore.oidcSettings(), let oidc = settingsStore.oidcSession {
            Section {
                HStack(spacing: 12) {
                    Image(systemName: signedIn ? "person.crop.circle.badge.checkmark" : "person.crop.circle")
                        .font(.title2)
                        .foregroundStyle(signedIn ? .green : .secondary)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(signedIn ? "Signed in" : "Not signed in")
                            .font(.headline)
                        if signedIn, let identityLabel, !identityLabel.isEmpty {
                            Text(identityLabel)
                                .font(.caption.monospaced())
                                .foregroundStyle(.secondary)
                        }
                        if signedIn, emailUnverified {
                            Text("Email not verified")
                                .font(.caption2)
                                .foregroundStyle(.orange)
                        }
                    }
                    Spacer()
                    if workingAction != nil {
                        ProgressView()
                    }
                }

                if signedIn {
                    Button("Sign Out", role: .destructive) {
                        runSignOut(settings: settings, oidc: oidc)
                    }
                    .disabled(workingAction != nil)
                } else {
                    Button {
                        runPasskeySignIn(settings: settings, rpId: settingsStore.oidcRelyingPartyId(), oidc: oidc)
                    } label: {
                        Label("Sign in with Passkey", systemImage: "person.badge.key.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(workingAction != nil)

                    Button {
                        errorMessage = nil
                        showingCreateAccount = true
                    } label: {
                        Label("Create a New Account", systemImage: "person.crop.circle.badge.plus")
                    }
                    .disabled(workingAction != nil)

                    Button {
                        runWebSignIn(settings: settings, oidc: oidc)
                    } label: {
                        Label("Sign in on the Web", systemImage: "safari")
                    }
                    .disabled(workingAction != nil)
                }
            } header: {
                Text("Sokoly Account")
            } footer: {
                Text("Sign in with the same passkey account used on your iPhone or iPad to unlock end-to-end encrypted sync and local CockpitFeed telemetry automatically.")
            }
        } else {
            Section("Sokoly Account") {
                Label("OIDC Sign-In Not Configured", systemImage: "person.crop.circle.badge.exclamationmark")
                    .foregroundStyle(.secondary)
                Text("Set FLIGHTDECK_OIDC_ISSUER in Config/Local.xcconfig to enable Passkey PRF login and automatic iCloud Keychain sync.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
    }

    private var syncAndCockpitFeedSection: some View {
        let cf = controller.cockpitFeedSummary
        return Section {
            HStack(spacing: 12) {
                syncStatusIcon(for: controller.docSyncUiState)
                    .font(.title3)
                VStack(alignment: .leading, spacing: 2) {
                    Text("iCloud Keychain & E2EE Sync")
                        .font(.subheadline.bold())
                    Text(syncStatusText(for: controller.docSyncUiState))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if controller.docSyncUiState == .syncing || workingAction == .unlockSync {
                    ProgressView()
                }
            }

            HStack(spacing: 12) {
                Image(systemName: cf.hasKey ? "lock.shield.fill" : "lock.slash")
                    .font(.title3)
                    .foregroundStyle(cf.hasKey ? .green : .secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text("CockpitFeed Key")
                        .font(.subheadline.bold())
                    Text(
                        cf.hasKey
                            ? "Unlocked automatically · ChaCha20-Poly1305"
                            : "Locked — sign in or unlock sync with your passkey"
                    )
                    .font(.caption)
                    .foregroundStyle(.secondary)
                }
                Spacer()
            }

            if (controller.docSyncUiState == .needsPasskeyUnlock || (signedIn && !cf.hasKey)),
               let settings = settingsStore.oidcSettings(),
               let oidc = settingsStore.oidcSession {
                Button {
                    runPasskeyUnlock(settings: settings, rpId: settingsStore.oidcRelyingPartyId(), oidc: oidc)
                } label: {
                    Label("Unlock Sync & CockpitFeed with Passkey", systemImage: "person.badge.key.fill")
                }
                .buttonStyle(.borderedProminent)
                .disabled(workingAction != nil)
            }

            if signedIn {
                Button {
                    Task {
                        _ = controller.syncDocSyncKeyToRust()
                        await controller.runDocSyncCycle(online: true)
                        if controller.xrOperatingMode == .liveCockpit {
                            controller.startCockpitFeedReceiver()
                        }
                    }
                } label: {
                    Label("Sync Now", systemImage: "arrow.triangle.2.circlepath")
                }
                .disabled(workingAction != nil)
            }
        } header: {
            Text("End-to-End Encrypted Sync")
        } footer: {
            Text("No manual keys or QR codes required. Passkey PRF automatically unwraps your account SMK from DocSyncKeyWrap and shares it securely via iCloud Keychain.")
        }
    }

    private var createAccountView: some View {
        let trimmed = displayName.trimmingCharacters(in: .whitespacesAndNewlines)
        return Form {
            Section {
                TextField("Display name", text: $displayName)
                    .textContentType(.givenName)
                    .textInputAutocapitalization(.words)
                    .disabled(workingAction != nil)
                    .onChange(of: displayName) { _, next in
                        if next.count > 32 {
                            displayName = String(next.prefix(32))
                        }
                    }
            } header: {
                Text("Display Name")
            } footer: {
                Text("Required, up to 32 characters (\(trimmed.count)/32).")
            }

            if let settings = settingsStore.oidcSettings(), let oidc = settingsStore.oidcSession {
                Section {
                    if workingAction == .createAccount, creationPhase == .preparing {
                        HStack(spacing: 10) {
                            ProgressView()
                            Text("Preparing passkey registration…")
                                .font(.subheadline)
                        }
                    } else {
                        Button {
                            runCreateAccount(
                                settings: settings,
                                rpId: settingsStore.oidcRelyingPartyId(),
                                oidc: oidc,
                                displayName: trimmed
                            )
                        } label: {
                            Label("Create Account with Passkey", systemImage: "person.crop.circle.badge.plus")
                        }
                        .buttonStyle(.borderedProminent)
                        .disabled(trimmed.isEmpty || workingAction != nil)
                    }
                }
            }

            if let errorMessage, !errorMessage.isEmpty {
                Section {
                    Text(errorMessage)
                        .font(.footnote)
                        .foregroundStyle(.red)
                }
            }
        }
        .navigationTitle("Create Account")
    }

    @ViewBuilder
    private func syncStatusIcon(for state: DocSyncUiState) -> some View {
        switch state {
        case .synced:
            Image(systemName: "checkmark.icloud.fill").foregroundStyle(.green)
        case .syncing:
            Image(systemName: "arrow.triangle.2.circlepath.icloud").foregroundStyle(.blue)
        case .offline:
            Image(systemName: "icloud.slash").foregroundStyle(.orange)
        case .needsPasskeyUnlock:
            Image(systemName: "lock.icloud.fill").foregroundStyle(.orange)
        case .signedOut:
            Image(systemName: "icloud").foregroundStyle(.secondary)
        }
    }

    private func syncStatusText(for state: DocSyncUiState) -> String {
        switch state {
        case let .synced(date):
            "Up to date · \(date.formatted(date: .omitted, time: .shortened))"
        case .syncing:
            "Syncing…"
        case .offline:
            "Offline — will sync when connected"
        case .needsPasskeyUnlock:
            "Passkey confirmation required to unwrap SMK on this Vision Pro"
        case .signedOut:
            "Sign in to enable automatic E2EE sync"
        }
    }

    private func refreshIdentityState() {
        guard let settings = settingsStore.oidcSettings(), let oidc = settingsStore.oidcSession else {
            signedIn = false
            identityLabel = nil
            emailUnverified = false
            return
        }
        signedIn = oidc.isSignedIn
        let cached = OidcAccountIdentityStore().load(for: settings)
        identityLabel = cached?.displayLabel
        emailUnverified = (cached != nil && cached?.email == nil)
    }

    private func finishUnlockAndStartFeed() async {
        _ = controller.syncDocSyncKeyToRust()
        await controller.runDocSyncCycle(online: true)
        _ = controller.syncDocSyncKeyToRust()
        if controller.xrOperatingMode == .liveCockpit {
            controller.startCockpitFeedReceiver()
        }
        refreshIdentityState()
    }

    private func runPasskeySignIn(settings: OidcSettings, rpId: String?, oidc: OidcSession) {
        Task {
            workingAction = .passkeySignIn
            errorMessage = nil
            defer { workingAction = nil }
            do {
                try await authCoordinator.signIn(settings: settings, relyingPartyId: rpId, into: oidc)
                await finishUnlockAndStartFeed()
            } catch {
                handleError(error)
            }
        }
    }

    private func runPasskeyUnlock(settings: OidcSettings, rpId: String?, oidc: OidcSession) {
        Task {
            workingAction = .unlockSync
            errorMessage = nil
            defer { workingAction = nil }
            do {
                try await authCoordinator.signIn(settings: settings, relyingPartyId: rpId, into: oidc)
                await finishUnlockAndStartFeed()
            } catch {
                handleError(error)
            }
        }
    }

    private func runCreateAccount(settings: OidcSettings, rpId: String?, oidc: OidcSession, displayName: String) {
        guard !displayName.isEmpty else { return }
        Task {
            workingAction = .createAccount
            creationPhase = .preparing
            errorMessage = nil
            defer {
                workingAction = nil
                creationPhase = nil
            }
            do {
                try await authCoordinator.createAccount(
                    settings: settings,
                    relyingPartyId: rpId,
                    into: oidc,
                    displayName: String(displayName.prefix(32))
                ) { phase in
                    creationPhase = phase
                }
                showingCreateAccount = false
                await finishUnlockAndStartFeed()
            } catch {
                handleError(error)
            }
        }
    }

    private func runWebSignIn(settings: OidcSettings, oidc: OidcSession) {
        Task {
            workingAction = .webSignIn
            errorMessage = nil
            defer { workingAction = nil }
            do {
                try await authCoordinator.signInInBrowser(settings: settings, into: oidc)
                await finishUnlockAndStartFeed()
            } catch {
                handleError(error)
            }
        }
    }

    private func runSignOut(settings: OidcSettings, oidc: OidcSession) {
        Task {
            workingAction = .signOut
            errorMessage = nil
            defer { workingAction = nil }
            await OidcAccountIdentityStore.signOutAndClearIdentity(session: oidc, settings: settings)
            PasskeyPrfHandoffStore.shared.clear()
            controller.stopCockpitFeedReceiver()
            _ = controller.syncDocSyncKeyToRust()
            NotificationCenter.default.post(name: .oidcSessionDidChange, object: nil)
            refreshIdentityState()
        }
    }

    private func handleError(_ error: Error) {
        if let e = error as? ASAuthorizationError, e.code == .canceled {
            errorMessage = nil
            return
        }
        if let e = error as? ASWebAuthenticationSessionError, e.code == .canceledLogin {
            errorMessage = nil
            return
        }
        if let e = error as? AuthorizationChallengeError {
            errorMessage = e.localizedDescription
            return
        }
        errorMessage = error.localizedDescription
    }
}
