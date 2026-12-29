import AuthenticationServices
import AuthgateKit
import FlightDeckAuth
import FlightDeckKit
import Foundation
import Observation

/// The passkeys of the signed-in account, and one change to them at a time.
@MainActor
@Observable
final class PadPasskeysModel {
    enum List: Equatable {
        case loading
        case loaded([AccountPasskey])
        /// The server wants a fresh sign-in before it shows or changes passkeys.
        case needsConfirmation
        case failed(String)
    }

    struct AddedKey: Equatable {
        let name: String
        let credentialID: Data
    }

    /// What the page waits for.
    enum Step: Equatable {
        case confirming, creating, saving, deleting, sharing
    }

    private(set) var list = List.loading
    private(set) var step: Step?
    /// The passkey that is being deleted, or that the failure is about.
    private(set) var deleted: String?
    private(set) var failure: String?
    /// What the last change achieved.
    private(set) var success: String?
    /// The passkey just added, while it cannot open the synced data on another device.
    private(set) var withoutSync: AddedKey?

    @ObservationIgnored private let settings: OidcSettings
    @ObservationIgnored private let relyingPartyId: String?
    @ObservationIgnored private let oidc: OidcSession
    @ObservationIgnored private let controller: FlightDeckController?
    @ObservationIgnored private let client: PasskeyManagementClient
    @ObservationIgnored private let coordinator = PadPasskeyAuthCoordinator()
    // Apart from the store of a sign-in, whose material the next sync takes for itself.
    @ObservationIgnored private let syncMaterial = PasskeyPrfHandoffStore()
    @ObservationIgnored private let authenticator: PadPasskeyAuthenticator

    init(settings: OidcSettings, relyingPartyId: String?, oidc: OidcSession, controller: FlightDeckController?) {
        self.settings = settings
        self.relyingPartyId = relyingPartyId
        self.oidc = oidc
        self.controller = controller
        client = PasskeyManagementClient(settings: settings, accessToken: { try await oidc.accessToken() })
        authenticator = PadPasskeyAuthenticator(syncMaterial: syncMaterial)
    }

    func load() async {
        do {
            list = try await .loaded(client.passkeys())
        } catch PasskeyManagementError.signInNeeded {
            list = .needsConfirmation
        } catch OidcError.notSignedIn {
            list = .failed("You are signed out. Go back and sign in.")
        } catch is CancellationError {
            // The page was closed.
        } catch let error as URLError where error.code == .cancelled {
            // The page was closed.
        } catch {
            list = .failed(error.localizedDescription)
        }
    }

    func confirmAccount() async {
        await run(.confirming) {
            try await self.coordinator.confirmAccount(
                settings: self.settings, relyingPartyId: self.relyingPartyId, into: self.oidc
            )
            self.list = .loading
            await self.load()
        }
    }

    /// Returns whether the passkey was added.
    func add(name: String) async -> Bool {
        var added: AddedPasskey?
        await run(.confirming) {
            let result = try await self.client.add(
                name: name,
                confirm: { try await self.confirm($0, then: .creating) },
                create: { options in try await self.create(options) },
                reportUnknownCredential: { rpId, id in
                    await PadPasskeyAuthenticator.reportUnknownPublicKeyCredential(
                        relyingPartyIdentifier: rpId, credentialID: id
                    )
                }
            )
            added = result
            self.list = .loaded(result.passkeys)
            let key = AddedKey(name: PasskeyName.final(name), credentialID: result.credentialID)
            self.success = "“\(key.name)” now opens the account"
            let opensSync = await self.shareSyncKey(with: key.credentialID)
            self.withoutSync = opensSync || !self.isSyncOpen ? nil : key
        }
        return added != nil
    }

    func delete(name: String) async {
        await run(.confirming, deleting: name) {
            self.list = try await .loaded(
                self.client.delete(name: name) { try await self.confirm($0, then: .deleting) }
            )
            if self.withoutSync?.name == name { self.withoutSync = nil }
        }
    }

    /// Asks the passkey that was just added for what it did not give when it was created. The answer
    /// signs in to nothing and stays on this device, so its challenge is not the server's.
    func shareSync() async {
        guard let withoutSync else { return }
        await run(.sharing) {
            let options = WebAuthnRequestOptions(
                challenge: AuthorizationChallengePKCE.generate().codeChallenge,
                rpId: self.relyingPartyId ?? self.settings.issuer.host ?? "",
                allowCredentials: [
                    WebAuthnCredentialDescriptor(id: AuthorizationChallengeBase64URL.encode(withoutSync.credentialID)),
                ],
                userVerification: "required"
            )
            _ = try await self.authenticator.performAssertion(options: options, mode: .interactive)
            if await self.shareSyncKey(with: withoutSync.credentialID) {
                self.withoutSync = nil
                self.success = "“\(withoutSync.name)” now opens the synced data too"
            } else {
                self.failure = "This passkey cannot open your synced data. On a new device, confirm another passkey of the account there."
            }
        }
    }

    // MARK: - Steps

    private func run(_ first: Step, deleting name: String? = nil, _ change: () async throws -> Void) async {
        guard step == nil else { return }
        step = first
        deleted = name
        failure = nil
        success = nil
        defer {
            step = nil
            syncMaterial.clear()
        }
        do {
            try await change()
        } catch PasskeyManagementError.signInNeeded {
            list = .needsConfirmation
        } catch let error as ASAuthorizationError where error.code == .canceled {
            // The pilot closed the passkey sheet.
        } catch {
            failure = Self.text(for: error)
        }
    }

    private func confirm(_ options: WebAuthnRequestOptions, then next: Step) async throws -> WebAuthnAssertionPayload {
        let assertion = try await authenticator.performAssertion(options: options, mode: .interactive)
        // On a device whose synced data is locked, this is also what opens it.
        if controller?.docSyncUiState == .needsPasskeyUnlock {
            _ = await shareSyncKey(with: assertion.credentialID)
        }
        syncMaterial.clear()
        step = next
        return assertion
    }

    private func create(_ options: WebAuthnCreationOptions) async throws -> WebAuthnRegistrationPayload {
        let registration = try await authenticator.performRegistration(options: options)
        step = .saving
        return registration
    }

    private func shareSyncKey(with credentialID: Data) async -> Bool {
        guard let controller, let material = syncMaterial.take(),
              material.credentialId == AuthorizationChallengeBase64URL.encode(credentialID)
        else { return false }
        return await controller.shareDocSyncKey(with: material)
    }

    private var isSyncOpen: Bool {
        guard case .synced = controller?.docSyncUiState else { return false }
        return true
    }

    private static func text(for error: any Error) -> String {
        if #available(iOS 18.0, *), (error as? ASAuthorizationError)?.code == .matchedExcludedCredential {
            return "That password manager already has a passkey of this account. Choose “Save on Other Device” for the new one."
        }
        return error.localizedDescription
    }
}
