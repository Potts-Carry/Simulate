import AuthgateKit
import Foundation

/// Persists whether the user explicitly signed out on this install so cold start
/// waits for an intentional tap instead of automatically showing a system passkey sheet.
public final class OidcSignInStateStore: @unchecked Sendable {
    private let defaults: UserDefaults
    private let defaultsPrefix: String

    public init(
        defaults: UserDefaults = .standard,
        defaultsPrefix: String = "sokoly.efb.oidcSignInState.v1"
    ) {
        self.defaults = defaults
        self.defaultsPrefix = defaultsPrefix
    }

    public func hasSignedOutByUser(for settings: OidcSettings) -> Bool {
        defaults.bool(forKey: key(for: settings))
    }

    public func markSignedOutByUser(for settings: OidcSettings) {
        defaults.set(true, forKey: key(for: settings))
    }

    public func clearSignedOutByUser(for settings: OidcSettings) {
        defaults.removeObject(forKey: key(for: settings))
    }

    private func key(for settings: OidcSettings) -> String {
        "\(defaultsPrefix).signedOutByUser.\(settings.issuer.absoluteString)|\(settings.clientId)"
    }
}

public enum PasskeyLaunchDecision: Equatable, Sendable {
    case alreadySignedIn
    case attemptImmediatePasskey
    case showSignInScreen
}

public enum PasskeyImmediateAssertionOutcome: Equatable, Sendable {
    case signedIn
    case showSignInScreen(initialError: String?, showBrowserFallback: Bool)
}

/// Pure launch decision logic:
/// 1. Only auto-prompt on cold start when the user is signed out and has not explicitly signed out.
/// 2. Collapse all "no credential" / dismissal outcomes into a single result (`showSignInScreen`).
public enum PasskeyLaunchPolicy {
    public static func coldStartDecision(isSignedIn: Bool, signedOutByUser: Bool) -> PasskeyLaunchDecision {
        if isSignedIn {
            return .alreadySignedIn
        }
        if signedOutByUser {
            return .showSignInScreen
        }
        return .attemptImmediatePasskey
    }

    public static func outcomeForNoCredentialResult() -> PasskeyImmediateAssertionOutcome {
        .showSignInScreen(initialError: nil, showBrowserFallback: false)
    }

    public static func outcomeForLaunchError(
        _ error: Error,
        isNoCredentialError: (Error) -> Bool
    ) -> PasskeyImmediateAssertionOutcome {
        if isNoCredentialError(error) {
            return outcomeForNoCredentialResult()
        }
        if let challengeError = error as? AuthorizationChallengeError {
            switch challengeError {
            case .accessDenied:
                return .showSignInScreen(
                    initialError: "This passkey is not known to the server",
                    showBrowserFallback: true
                )
            default:
                return .showSignInScreen(
                    initialError: challengeError.localizedDescription,
                    showBrowserFallback: true
                )
            }
        }
        return .showSignInScreen(
            initialError: error.localizedDescription,
            showBrowserFallback: true
        )
    }
}
