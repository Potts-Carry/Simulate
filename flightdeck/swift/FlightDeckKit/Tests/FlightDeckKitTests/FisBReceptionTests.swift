import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("FIS-B reception")
struct FisBReceptionTests {
    @Test func radarIsCountedAndNotDrawn() throws {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        let initial = try #require(controller.fisBReception())
        #expect(initial.products.first { $0.id == 8 }?.detail == "not seen")
        var bytes: [UInt8] = [1, 185, 1, 12, 16, 48, 0, 0, 1]
        bytes += [0, 0, 0, 0, 0, 1, 32, 0, 4, 0, 0, 252, 60, 0, 128, 0, 1, 2]
        bytes += Array(repeating: 0, count: 414)
        _ = controller.ingestConnextBytes(Data(bytes), nowMs: RecordingInstant.sessionNowMs)
        let radar = try #require(controller.fisBReception()?.products.first { $0.id == 63 })
        #expect(radar.detail.contains("received 1"))
        #expect(radar.detail.contains("not shown"))
    }
}
