import Foundation

/// What a filing command would transmit and whether it could be sent now.
///
/// Only the model lives here. The function that fills it exists in staging libraries alone, so its
/// caller is `PadTransmissionPreviewSource` in the app's staging sources.
public struct TransmissionPreview: Decodable, Sendable, Equatable {
    /// One reason the command would be refused.
    public struct Block: Decodable, Sendable, Equatable {
        public enum Kind: String, Decodable, Sendable {
            case authentication, validation, lifecycle
        }

        public var kind: Kind
        public var message: String
        /// Field diagnostics behind a `.validation` refusal.
        public var issues: [ValidationIssue]
    }

    /// A request header by name. Values never reach the app.
    public struct Header: Decodable, Sendable, Equatable {
        public var name: String
        /// Show the value as redacted: it identifies or authenticates the pilot.
        public var isCredential: Bool
    }

    /// The relay request.
    public struct Request: Decodable, Sendable, Equatable {
        /// `"GET"` or `"POST"`.
        public var method: String
        /// Path relative to the relay base URL.
        public var path: String
        public var headers: [Header]
        /// Pretty-printed JSON body; `nil` for `GET`.
        public var bodyJson: String?
    }

    /// ICAO message text.
    public struct AtsMessage: Decodable, Sendable, Equatable {
        /// The `(FPL-…)` message.
        public var text: String
        /// Item 19, which stays with the filing unit and is not part of the message.
        public var supplementary: String
        /// Elements written as `????` because the plan has no value for them.
        public var missing: [ValidationField]
    }

    public var wouldTransmit: Bool
    public var blocks: [Block]
    /// `nil` when the command cannot be addressed, such as cancelling a plan that is not filed.
    public var request: Request?
    /// `nil` for commands that carry no plan.
    public var atsMessage: AtsMessage?
}
