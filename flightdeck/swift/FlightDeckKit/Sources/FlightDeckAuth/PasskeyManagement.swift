import Foundation

/// One passkey of the signed-in account, as the server lists it.
public struct AccountPasskey: Decodable, Equatable, Identifiable, Sendable {
    /// What the pilot called it. No other passkey of the account has this name.
    public let name: String
    public let registered: Date

    public var id: String { name }

    public init(name: String, registered: Date) {
        self.name = name
        self.registered = registered
    }

    // The server also sends `last_used`, but it does not write it at every use: a passkey that is
    // synced between devices keeps the time it was added.
    private enum CodingKeys: String, CodingKey {
        case name, registered
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        name = try container.decode(String.self, forKey: .name)
        registered = try Date(timeIntervalSince1970: container.decode(Double.self, forKey: .registered))
    }
}

/// A passkey that was just added, with all passkeys the account has now.
public struct AddedPasskey: Equatable, Sendable {
    public let passkeys: [AccountPasskey]
    public let credentialID: Data

    public init(passkeys: [AccountPasskey], credentialID: Data) {
        self.passkeys = passkeys
        self.credentialID = credentialID
    }
}

/// The names the server accepts for a passkey: letters, digits, spaces, `'`, `.` and `-`, up to 32
/// characters.
public enum PasskeyName {
    public static let longest = 32

    /// What a typed text becomes. A space at the end stays, because the next word may follow.
    public static func corrected(_ typed: String) -> String {
        var name = ""
        var length = 0
        for character in typed {
            // The keyboard writes typographic marks for the plain ones.
            let plain: Character = switch character {
            case "\u{2018}", "\u{2019}": "'"
            case "\u{2013}", "\u{2014}": "-"
            default: character
            }
            // The server counts code points, and an accent can be one of its own.
            let scalars = plain.unicodeScalars
            guard scalars.allSatisfy(isAccepted) else { continue }
            guard length + scalars.count <= longest else { break }
            length += scalars.count
            name.append(plain)
        }
        return name
    }

    /// The name that is sent.
    public static func final(_ typed: String) -> String {
        corrected(typed).trimmingCharacters(in: .whitespaces)
    }

    private static func isAccepted(_ scalar: Unicode.Scalar) -> Bool {
        if "'.-".unicodeScalars.contains(scalar) { return true }
        return switch scalar.properties.generalCategory {
        case .uppercaseLetter, .lowercaseLetter, .titlecaseLetter, .modifierLetter, .otherLetter,
             .nonspacingMark, .spacingMark, .enclosingMark,
             .decimalNumber, .letterNumber, .otherNumber,
             .spaceSeparator: true
        default: false
        }
    }
}

public enum PasskeyManagementError: Error, LocalizedError, Equatable, Sendable {
    /// The sign-in is too old to change passkeys with, although everything else still accepts it.
    case signInNeeded
    /// The server does not offer this.
    case notAvailable
    case nameTaken
    /// The pilot took longer to answer than the server waits.
    case expired
    /// A passkey was not accepted, without a reason.
    case refused
    case tooManyAttempts(retryAfterSeconds: Int?)
    /// The connection was lost before the server said whether the passkey was saved.
    case outcomeUnknown
    case server(status: Int, description: String?)

    public var errorDescription: String? {
        switch self {
        case .signInNeeded:
            return "Confirm your passkey to go on."
        case .notAvailable:
            return "This server does not let the app change passkeys."
        case .nameTaken:
            return "Another passkey of the account has this name. Choose another name."
        case .expired:
            return "That took too long. Please try again."
        case .refused:
            return "The passkey was not accepted."
        case let .tooManyAttempts(seconds):
            guard let seconds, seconds > 0 else { return "Too many attempts, try again in a few minutes." }
            let minutes = (seconds + 59) / 60
            return "Too many attempts, try again in \(minutes) \(minutes == 1 ? "minute" : "minutes")."
        case .outcomeUnknown:
            return "The connection was lost. The passkey may have been added: look at the list when you are connected again."
        case let .server(status, description):
            return description ?? "The server answered \(status)."
        }
    }
}
