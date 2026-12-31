import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Panel map and log")
struct GuidanceDrawingTests {
    private func waypoint(_ id: String, _ lat: Double) -> FlightPlanWaypoint {
        FlightPlanWaypoint(ident: id, kind: .fix, name: id, latitudeDeg: lat, longitudeDeg: 0)
    }

    private func feed(_ body: String, _ source: UInt8, _ controller: FlightDeckController, age: UInt64 = 0) {
        let bytes = Array(body.utf8)
        let data = Data([1, UInt8(bytes.count + 8), 0, 12, source, 80, 0, 16] + bytes)
        _ = controller.ingestConnextBytes(data, nowMs: RecordingInstant.sessionNowMs &- age)
        controller.refreshPanelAndSurveillanceStatus()
    }

    @Test func obsReplacedAsOneDrawing() throws {
        let c = FlightDeckController(body: .earthWgs84Egm96)
        c.sourceMode = .connextLiveTcp
        feed("FPN/RP:ON:N00000W008.3184..FIX,N00000E000000", 16, c, age: 16_000)
        let old = c.panelStatus.panelGuidance
        let rays = try #require(old.obs)
        #expect(old.stale)
        #expect(old.label?.contains("s ago") == true)
        #expect(rays.inbound.last == rays.outbound.first)
        feed("FPN/RP:ON:S08224E000000..FIX,N00000E000000", 16, c)
        #expect(c.panelStatus.panelGuidance.obs != rays)
        #expect(!c.panelStatus.panelGuidance.stale)
        feed("FPN/RP:ON:N00000W000010..FIX,N00000E000000", 16, c)
        #expect(c.panelStatus.panelGuidance.obs == nil)
        #expect(c.panelStatus.panelGuidance.label == nil)
    }

    @Test func holdRowFollowsTheFixAndStopsSequencing() throws {
        let c = FlightDeckController(body: .earthWgs84Egm96)
        c.sourceMode = .connextLiveTcp
        let prior = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = prior }
        c.autoSyncPanelRoute = false
        let fix = waypoint("FIX", 0.5)
        c.replaceFlightPlanWaypoints([waypoint("AAA", 0), fix, waypoint("END", 1)])
        c.activateDirectTo(index: 1)
        let before = c.flightPlanWaypoints
        feed("FPN/RP:F:FIX,N00300E000000:H:FIX,000,AA0000,000,L,000,0244,10,0", 2, c)
        let hold = try #require(c.panelStatus.panelGuidance.hold)
        #expect(hold.track == nil)
        #expect(hold.text == "Hold at FIX, see panel")
        #expect(c.holdingPoint(hold, in: before) == fix.id)
        #expect(c.holdingPoint(hold, in: [waypoint("FIX", 1)]) == nil)
        c.advanceWaypointSequencingIfNeeded(ownship: OwnshipSnapshot(
            gnssValid: true, groundVectorValid: true, latitudeDeg: 0.5005, longitudeDeg: 0, groundSpeedKt: 120
        ))
        #expect(c.activeWaypointIndex == 1)
        #expect(c.flightPlanWaypoints == before)
    }
}

extension GuidanceDrawingTests {
    @Test func mapPathsAndLabelsShareTheStatus() throws {
        let c = FlightDeckController(body: .earthWgs84Egm96)
        c.sourceMode = .connextLiveTcp
        let rmc = Array("$GPRMC,120000,A,0000.0,N,00000.0,E,120,90,010126,002.0,E".utf8)
        let packet = Data([1, UInt8(rmc.count + 8), 0, 12, 2, 32, 0, 0] + rmc)
        _ = c.ingestConnextBytes(packet, nowMs: RecordingInstant.sessionNowMs &- 200)
        feed("FPN/RP:F:FIX,N00000E000000:H:FIX,000,AA0000,000,R,000,0244,10,0", 2, c)
        feed("FPN/RP:ON:N00000W008.3184..FIX,N00000E000000", 16, c, age: 16_000)
        let map = PanelMapDrawing(c.panelStatus.panelGuidance)
        #expect(map.paths.dimRoute)
        #expect(map.paths.lines.map(\.dashed) == [false, true, true])
        #expect(map.paths.lines.map(\.stale) == [true, true, false])
        #expect(map.labels.map(\.stale) == [true, false])
        let label = try #require(map.labels.last)
        #expect(label.text.contains("approximate"))
        feed("FPN/RP", 16, c)
        let next = PanelMapDrawing(c.panelStatus.panelGuidance)
        #expect(!next.paths.dimRoute)
        #expect(next.paths.lines.count == 1)
    }
}

extension GuidanceDrawingTests {
    @Test func commandsInOneBurstRefreshImmediately() {
        let c = FlightDeckController(body: .earthWgs84Egm96)
        c.sourceMode = .connextLiveTcp
        c.refreshPanelAndSurveillanceStatus(includeDiscovery: false)
        for (message, paused) in [("FPN/RP:ON:N00000W008.3184..FIX,N00000E000000", true), ("FPN/RP", false)] {
            let body = Array(message.utf8)
            let packet = Data([1, UInt8(body.count + 8), 0, 12, 16, 80, 0, 16] + body)
            _ = c.ingestConnextBytes(packet, nowMs: RecordingInstant.sessionNowMs)
            #expect(c.panelStatus.panelGuidance.paused == paused)
        }
    }
}

extension GuidanceDrawingTests {
    @Test func futureHoldDoesNotStopAnEarlierLeg() {
        let c = FlightDeckController(body: .earthWgs84Egm96)
        c.sourceMode = .connextLiveTcp
        let prior = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = prior }
        c.autoSyncPanelRoute = false
        c.replaceFlightPlanWaypoints([waypoint("AAA", 0), waypoint("BBB", 0.5), waypoint("FIX", 1), waypoint("END", 1.5)])
        c.activateDirectTo(index: 1)
        feed("FPN/RP:F:FIX,N01000E000000:H:FIX,000,AA0000,000,R,000,0051,15,0", 2, c)
        func cross(_ lat: Double) {
            c.advanceWaypointSequencingIfNeeded(ownship: OwnshipSnapshot(
                gnssValid: true, groundVectorValid: true, latitudeDeg: lat, longitudeDeg: 0, groundSpeedKt: 120
            ))
        }
        cross(0.5005)
        #expect(c.activeWaypointIndex == 2)
        cross(1.0005)
        #expect(c.activeWaypointIndex == 2)
        c.resetConnextSession()
        cross(1.0005)
        #expect(c.activeWaypointIndex == 3)
        #expect(c.panelStatus.panelGuidance.hold != nil)
    }
}
