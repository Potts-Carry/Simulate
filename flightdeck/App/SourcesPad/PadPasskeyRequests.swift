import AuthenticationServices
import FlightDeckAuth
import FlightDeckKit
import Foundation

/// What the system is asked for: a passkey of a password manager here or on another device, or a
/// physical security key. Each request also asks for the secret that opens the synced data.
enum PadPasskeyRequests {
    // MARK: - Use

    static func passkey(_ options: WebAuthnRequestOptions, challenge: Data) -> ASAuthorizationRequest {
        let request = ASAuthorizationPlatformPublicKeyCredentialProvider(relyingPartyIdentifier: options.rpId)
            .createCredentialAssertionRequest(challenge: challenge)
        request.allowedCredentials = ids(of: options.allowCredentials)
            .map(ASAuthorizationPlatformPublicKeyCredentialDescriptor.init(credentialID:))
        if let verification = userVerification(options.userVerification) {
            request.userVerificationPreference = verification
        }
        if #available(iOS 18.0, *) { request.prf = secretOfUse }
        return request
    }

    static func securityKey(_ options: WebAuthnRequestOptions, challenge: Data) -> ASAuthorizationRequest {
        let request = ASAuthorizationSecurityKeyPublicKeyCredentialProvider(relyingPartyIdentifier: options.rpId)
            .createCredentialAssertionRequest(challenge: challenge)
        request.allowedCredentials = ids(of: options.allowCredentials).map(securityKeyDescriptor)
        if let verification = userVerification(options.userVerification) {
            request.userVerificationPreference = verification
        }
        if #available(iOS 26.4, *) { request.prf = secretOfUse }
        return request
    }

    // MARK: - Creation

    static func newPasskey(_ options: WebAuthnCreationOptions, challenge: Data, userID: Data) -> ASAuthorizationRequest {
        let request = ASAuthorizationPlatformPublicKeyCredentialProvider(relyingPartyIdentifier: options.rp.id)
            .createCredentialRegistrationRequest(challenge: challenge, name: options.user.name, userID: userID)
        if let verification = userVerification(options.authenticatorSelection?.userVerification) {
            request.userVerificationPreference = verification
        }
        if let kind = attestation(options.attestation) { request.attestationPreference = kind }
        // Without this, a second passkey in the same password manager would replace the first one
        // there, and the first would stay on the server without anybody who has it.
        if #available(iOS 17.4, *) {
            request.excludedCredentials = ids(of: options.excludeCredentials)
                .map(ASAuthorizationPlatformPublicKeyCredentialDescriptor.init(credentialID:))
        }
        if #available(iOS 18.0, *) { request.prf = secretOfCreation }
        return request
    }

    static func newSecurityKey(
        _ options: WebAuthnCreationOptions, challenge: Data, userID: Data
    ) -> ASAuthorizationRequest {
        let request = ASAuthorizationSecurityKeyPublicKeyCredentialProvider(relyingPartyIdentifier: options.rp.id)
            .createCredentialRegistrationRequest(
                challenge: challenge, displayName: options.user.displayName, name: options.user.name, userID: userID
            )
        request.credentialParameters = options.pubKeyCredParams
            .map { ASAuthorizationPublicKeyCredentialParameters(algorithm: .init(rawValue: $0.alg)) }
        // The app asks for no user name, so the key itself has to keep the account.
        request.residentKeyPreference = .required
        if let verification = userVerification(options.authenticatorSelection?.userVerification) {
            request.userVerificationPreference = verification
        }
        if let kind = attestation(options.attestation) { request.attestationPreference = kind }
        request.excludedCredentials = ids(of: options.excludeCredentials).map(securityKeyDescriptor)
        if #available(iOS 26.4, *) { request.prf = secretOfCreation }
        return request
    }

    // MARK: - The secret for the synced data

    static func syncSecret(of assertion: any ASAuthorizationPublicKeyCredentialAssertion) -> Data? {
        if #available(iOS 18.0, *), let passkey = assertion as? ASAuthorizationPlatformPublicKeyCredentialAssertion {
            return passkey.prf?.first.withUnsafeBytes { Data($0) }
        }
        if #available(iOS 26.4, *), let key = assertion as? ASAuthorizationSecurityKeyPublicKeyCredentialAssertion {
            return key.prf?.first.withUnsafeBytes { Data($0) }
        }
        return nil
    }

    static func syncSecret(of registration: any ASAuthorizationPublicKeyCredentialRegistration) -> Data? {
        if #available(iOS 18.0, *),
           let passkey = registration as? ASAuthorizationPlatformPublicKeyCredentialRegistration {
            return passkey.prf?.first?.withUnsafeBytes { Data($0) }
        }
        if #available(iOS 26.4, *),
           let key = registration as? ASAuthorizationSecurityKeyPublicKeyCredentialRegistration {
            return key.prf?.first?.withUnsafeBytes { Data($0) }
        }
        return nil
    }

    @available(iOS 18.0, *)
    private static var secretOfUse: ASAuthorizationPublicKeyCredentialPRFAssertionInput? {
        salt.map { .inputValues(.init(saltInput1: $0)) }
    }

    @available(iOS 18.0, *)
    private static var secretOfCreation: ASAuthorizationPublicKeyCredentialPRFRegistrationInput? {
        salt.map { .inputValues(.init(saltInput1: $0)) }
    }

    private static var salt: Data? {
        let salt = DocSyncCrypto.globalPrfSalt()
        return salt.count == 32 ? salt : nil
    }

    // MARK: - The words of the server

    private static func ids(of credentials: [WebAuthnCredentialDescriptor]) -> [Data] {
        credentials.compactMap { AuthorizationChallengeBase64URL.decode($0.id) }
    }

    private static func securityKeyDescriptor(_ id: Data) -> ASAuthorizationSecurityKeyPublicKeyCredentialDescriptor {
        .init(credentialID: id, transports: ASAuthorizationSecurityKeyPublicKeyCredentialDescriptor.Transport.allSupported)
    }

    private static func userVerification(
        _ word: String?
    ) -> ASAuthorizationPublicKeyCredentialUserVerificationPreference? {
        switch word?.lowercased() {
        case "required": .required
        case "preferred": .preferred
        case "discouraged": .discouraged
        default: nil
        }
    }

    private static func attestation(_ word: String?) -> ASAuthorizationPublicKeyCredentialAttestationKind? {
        switch word?.lowercased() {
        // Written in full: `.none` would be the missing value.
        case "none": ASAuthorizationPublicKeyCredentialAttestationKind.none
        case "indirect": .indirect
        case "direct": .direct
        case "enterprise": .enterprise
        default: nil
        }
    }
}
