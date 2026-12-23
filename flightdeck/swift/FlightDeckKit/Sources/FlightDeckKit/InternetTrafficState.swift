import Foundation

/// Whether traffic arrives from the internet.
public enum InternetTrafficState: Equatable, Sendable {
    case off
    case pausedAwayFromEarth
    case connecting
    case receiving(lastAnswer: Date)
    /// `lastAnswer` is `nil` if nothing has arrived since the traffic was switched on.
    case noAnswer(lastAnswer: Date?)

    /// One request may fail while the aircraft of the one before are still on the map.
    static let patience: TimeInterval = 15

    func afterRequest(isAnswered: Bool, at now: Date) -> Self {
        switch self {
        case .off, .pausedAwayFromEarth:
            // The answer to a request from before it was switched off.
            self
        case .connecting:
            isAnswered ? .receiving(lastAnswer: now) : .noAnswer(lastAnswer: nil)
        case .receiving(let lastAnswer):
            if isAnswered {
                .receiving(lastAnswer: now)
            } else {
                now.timeIntervalSince(lastAnswer) < Self.patience ? self : .noAnswer(lastAnswer: lastAnswer)
            }
        case .noAnswer:
            isAnswered ? .receiving(lastAnswer: now) : self
        }
    }
}
