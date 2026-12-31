import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Panel reception")
struct PanelReceiverTests {
    @Test func receiverUsesReportedEquipmentAndKeepsRouteOnClose() throws {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.sourceMode = .connextLiveTcp
        let point = FlightPlanWaypoint(ident: "FIX", kind: .fix, name: "FIX", latitudeDeg: 0, longitudeDeg: 0)
        controller.replaceFlightPlanWaypoints([point])
        let route = controller.flightPlanWaypoints
        func send(_ id: UInt16, _ payload: [UInt8]) {
            let header: [UInt8] = [1, UInt8(payload.count + 8), 0, 12, UInt8(truncatingIfNeeded: id), UInt8(id >> 8), 0, 0]
            _ = controller.ingestConnextBytes(Data(header + payload), nowMs: RecordingInstant.sessionNowMs)
        }
        send(0, [0, 3, 6, 9, 10, 16, 17, 18].flatMap { [UInt8($0), 16, 0, 0] })
        send(0x1000, Array("\0\04.6\0\0Receiver\0".utf8))
        let entries = ["Radio", "Display", "Sensor"].flatMap { label in
            [UInt8](repeating: 0, count: 4) + Array(label.padding(toLength: 12, withPad: " ", startingAt: 0).utf8)
                + Array("1.2     ".utf8)
        }
        send(0x1006, entries)
        controller.refreshPanelAndSurveillanceStatus()
        let panel = controller.panelStatus.receiver
        #expect(panel.equipment == "Receiver 4.6 → Radio 1.2 · Display 1.2 · Sensor 1.2")
        let list = try #require(panel.features.first { $0.id == "1006" })
        #expect(list.state == .live)
        #expect(panel.features.first { $0.id == "2100" }?.state == .notOffered)
        #expect(panel.features.first { $0.id == "1009" }?.state == .silent)
        controller.resetConnextSession()
        #expect(controller.panelStatus.receiver.routeControls)
        #expect(controller.panelStatus.receiver.equipment == nil)
        #expect(controller.panelStatus.receiver.features.isEmpty)
        #expect(controller.flightPlanWaypoints == route)
    }

    @Test func unknownFeatureStateIsNotLive() {
        let receiver = PanelReceiver(["panel_gps": ["features": [
            "2100": ["state": "other", "label": "Attitude", "detail": "Live"]
        ]]])
        #expect(receiver.features.isEmpty)
    }

    @Test func controlsBeforeCapsAndEquipmentAgeFromCore() {
        #expect(PanelReceiver().routeControls)
        for label in ["Updating", "Last reported"] {
            let receiver = PanelReceiver(["panel_gps": [
                "equipment": "Display 4.1", "equipment_status": label, "route_controls": false
            ]])
            #expect(receiver.equipment == "Display 4.1")
            #expect(receiver.equipmentStatus == label)
            #expect(!receiver.routeControls)
        }
    }
}
