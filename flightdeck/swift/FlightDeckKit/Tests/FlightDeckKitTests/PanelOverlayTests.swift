import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Panel route ownership")
struct PanelOverlayTests {
    private func point(_ ident: String, _ lat: Double) -> FlightPlanWaypoint {
        FlightPlanWaypoint(ident: ident, kind: .fix, name: ident, latitudeDeg: lat, longitudeDeg: 0)
    }

    private func panel(_ body: String, source: UInt8, into controller: FlightDeckController) {
        let payload = Array(body.utf8)
        let length = 8 + payload.count
        let bytes = Data([1, UInt8(length & 255), UInt8(length >> 8), 12, source, 80, 0, 16] + payload)
        _ = controller.ingestConnextBytes(bytes, nowMs: RecordingInstant.sessionNowMs)
        controller.refreshPanelAndSurveillanceStatus()
    }

    private func connected() -> FlightDeckController {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.sourceMode = .connextLiveTcp
        controller.isGarminAccessoryConnected = true
        controller.clearFlightPlan()
        return controller
    }

    @Test func overlaysPreserveTheWholePlanAndSuspendSequencing() {
        let ctrl = connected()
        let previous = ctrl.autoSyncPanelRoute
        defer { ctrl.autoSyncPanelRoute = previous }
        ctrl.autoSyncPanelRoute = true
        ctrl.replaceFlightPlanWaypoints([point("AAA", 0), point("BBB", 0.5), point("CCC", 1)])
        ctrl.activateDirectTo(index: 1)
        let original = ctrl.flightPlanWaypoints
        let beyond = OwnshipSnapshot(gnssValid: true, groundVectorValid: true, latitudeDeg: 0.5005, longitudeDeg: 0, groundSpeedKt: 120)
        panel("FPN/RP", source: 2, into: ctrl)
        for origin in ["N33549W081012", "N33067W079222"] {
            panel("FPN/RP:ON:\(origin)..N51,N40350W074442", source: 16, into: ctrl)
            #expect(ctrl.panelStatus.panelGuidance.kind == .obs)
            ctrl.advanceWaypointSequencingIfNeeded(ownship: beyond)
            #expect(ctrl.activeWaypointIndex == 1)
            #expect(ctrl.flightPlanWaypoints == original)
        }
        panel("FPN/RP", source: 16, into: ctrl)
        #expect(ctrl.flightPlanWaypoints == original)
        #expect(!ctrl.panelSyncNote.hasPrefix("OBS "))
        panel("FPN/RP:ON:N40347W074442..N51,N40350W074442", source: 16, into: ctrl)
        #expect(ctrl.flightPlanWaypoints == original)
        panel("FPN/RP:ON:AAA,N00000E000000:OF:BBB,N00300E000000", source: 16, into: ctrl)
        ctrl.advanceWaypointSequencingIfNeeded(ownship: beyond)
        #expect(ctrl.activeWaypointIndex == 2)
        panel("FPN/RP:ON:N00001E000000..BBB,N00300E000000", source: 16, into: ctrl)
        #expect(ctrl.activeWaypointIndex == 1)
        #expect(ctrl.flightPlanWaypoints == original)
    }

    @Test func waitingSurvivesResetAndManualGetWins() {
        let ctrl = connected()
        let previous = ctrl.autoSyncPanelRoute
        defer { ctrl.autoSyncPanelRoute = previous }
        ctrl.autoSyncPanelRoute = true
        let old = "FPN/RP:F:AAA,N00000E000000"
        panel(old, source: 2, into: ctrl)
        ctrl.replaceFlightPlanWaypoints([point("BBB", 0.5), point("CCC", 1)])
        let sent = ctrl.flightPlanWaypoints
        #expect(!ctrl.sendPlanToPanel(mode: .enrouteFixesOnly).isEmpty)
        ctrl.resetConnextSession()
        panel(old, source: 2, into: ctrl)
        #expect(ctrl.panelSyncNote == "Waiting for panel")
        #expect(ctrl.flightPlanWaypoints == sent)
        #expect(ctrl.getPlanFromPanel())
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["AAA"])
        #expect(ctrl.panelSyncNote != "Waiting for panel")
    }

    @Test func manualGetWhileAirborneKeepsPlanAndExplainsEmptyPanel() {
        let ctrl = connected()
        ctrl.replaceFlightPlanWaypoints([point("AAA", 0), point("BBB", 0.5)])
        let local = ctrl.flightPlanWaypoints
        ctrl.ingestDeviceGnss(
            latitudeDeg: 0, longitudeDeg: 0, gnssAltitudeM: 100,
            groundSpeedKt: 80, groundTrackTrueDeg: 1, nowMs: RecordingInstant.sessionNowMs
        )
        panel("FPN/RP", source: 2, into: ctrl)
        #expect(!ctrl.getPlanFromPanel())
        #expect(ctrl.panelSyncNote == "Panel has no flight plan")
        #expect(ctrl.flightPlanWaypoints == local)
    }

    @Test func replacedPlanDoesNotInheritHistory() {
        let ctrl = connected()
        var original = point("AAA", 0)
        original.altitudeConstraint = .at(feet: 2000)
        ctrl.replaceFlightPlanWaypoints([original, point("BBB", 0.5)])
        panel("FPN/RP:F:BBB,N00300E000000", source: 2, into: ctrl)
        #expect(ctrl.getPlanFromPanel())
        ctrl.replaceFlightPlanWaypoints([point("CCC", 1)])
        panel("FPN/RP:F:AAA,N00000E000000", source: 2, into: ctrl)
        #expect(ctrl.getPlanFromPanel())
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["AAA"])
        #expect(!ctrl.flightPlanWaypoints.contains { $0.altitudeConstraint.isAssigned })
    }

    @Test func offsetRoundTripAndRestorationArePlanLocal() throws {
        let ctrl = connected()
        let previous = ctrl.autoSyncPanelRoute
        defer { ctrl.autoSyncPanelRoute = previous }
        ctrl.autoSyncPanelRoute = true
        var base = FlightPlanWaypoint(ident: "KHWV", kind: .airport, name: "", latitudeDeg: 40.82167, longitudeDeg: -72.86667)
        base.altitudeConstraint = .at(feet: 2000)
        base.turnType = .flyOver
        var custom = point("Local Point", 1.001)
        custom.kind = .coordinate
        custom.totUtcS = 1_800_000_000
        ctrl.replaceFlightPlanWaypoints([base, custom])
        let full = "FPN/RP:F:KHWV,N40493W072520:F:KHWV,N40489W072559:F:N01000E000000"
        panel(full, source: 2, into: ctrl)
        let first = try #require(ctrl.flightPlanWaypoints.first)
        let offset = try #require(ctrl.flightPlanWaypoints.dropFirst().first)
        let last = try #require(ctrl.flightPlanWaypoints.last)
        #expect(first.altitudeConstraint == base.altitudeConstraint)
        #expect(!offset.altitudeConstraint.isAssigned && offset.turnType == .flyBy)
        #expect(last.ident == custom.ident && last.name == custom.name)
        #expect(last.kind == .coordinate && last.totUtcS == custom.totUtcS)
        panel("FPN/RP:F:N01000E000000", source: 2, into: ctrl)
        panel(full, source: 2, into: ctrl)
        #expect(ctrl.flightPlanWaypoints.first?.altitudeConstraint == base.altitudeConstraint)
        ctrl.clearFlightPlan()
        ctrl.replaceFlightPlanWaypoints([point("AAA", 0)])
        #expect(ctrl.getPlanFromPanel())
        #expect(!ctrl.flightPlanWaypoints.contains { $0.altitudeConstraint.isAssigned })
    }
}
