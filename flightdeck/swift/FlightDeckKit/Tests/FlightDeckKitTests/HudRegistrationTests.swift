import CoreGraphics
import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Head-up display over the view")
struct HudRegistrationTests {
    private static let viewFieldOfViewRad = 62.0 * Double.pi / 180

    @Test("a degree is as long on the display as in the view", arguments: [
        CGSize(width: 1194, height: 834), CGSize(width: 834, height: 1194), CGSize(width: 466, height: 678),
    ])
    @MainActor
    func aDegreeIsAsLongAsInTheView(view: CGSize) throws {
        let room = CGSize(width: view.width * 0.9, height: view.height * 0.8)
        let angle = HudRegistration.fieldOfViewRad(
            fittedInto: room, over: view, viewFieldOfViewRad: Self.viewFieldOfViewRad
        )
        // The same frame and the same fit as the panel uses when it draws.
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let panel = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: folder.path).hudDisplay
        let frame = panel.requirements.frame(fittingPixelSize: room)
        let drawnHeight = min(room.width / frame.width, room.height / frame.height) * frame.height

        let onDisplay = Double(drawnHeight) / 2 / tan(angle / 2)
        let inView = Double(view.height) / 2 / tan(Self.viewFieldOfViewRad / 2)
        #expect(abs(onDisplay - inView) < 0.001)
    }
}
