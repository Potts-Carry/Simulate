import Foundation
import Testing
@testable import FlightDeckKit

@Suite("State of internet traffic")
struct InternetTrafficStateTests {
    private let start = Date(timeIntervalSince1970: 1_798_030_000)

    @Test("One failed request does not call the service silent, a longer silence does")
    func patience() {
        let receiving = InternetTrafficState.connecting.afterRequest(isAnswered: true, at: start)
        #expect(receiving == .receiving(lastAnswer: start))
        #expect(receiving.afterRequest(isAnswered: false, at: start.addingTimeInterval(4)) == receiving)
        let silent = receiving.afterRequest(isAnswered: false, at: start.addingTimeInterval(16))
        #expect(silent == .noAnswer(lastAnswer: start))
        #expect(silent.afterRequest(isAnswered: false, at: start.addingTimeInterval(60)) == silent)
        let later = start.addingTimeInterval(64)
        #expect(silent.afterRequest(isAnswered: true, at: later) == .receiving(lastAnswer: later))
    }

    @Test("A service that never answers is reported at once")
    func neverAnswered() {
        #expect(InternetTrafficState.connecting.afterRequest(isAnswered: false, at: start) == .noAnswer(lastAnswer: nil))
    }

    @Test("A late answer does not switch the traffic on again", arguments: [true, false])
    func lateAnswer(isAnswered: Bool) {
        #expect(InternetTrafficState.off.afterRequest(isAnswered: isAnswered, at: start) == .off)
        #expect(InternetTrafficState.pausedAwayFromEarth.afterRequest(isAnswered: isAnswered, at: start) == .pausedAwayFromEarth)
    }
}
