import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Flight-scoped panel edits")
struct PanelMergeTests {
    private final class Device {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        deinit { try? FileManager.default.removeItem(at: directory) }
    }

    private let device = Device()
    private let full = "FPN/RP:F:PT1,N00000E001000:F:PT2,N00000E002000:F:PT1,N00000E001000"
    private let cut = "FPN/RP:F:PT2,N00000E002000:F:PT1,N00000E001000"

    private func point(_ i: Int, _ visit: Int) -> FlightPlanWaypoint {
        FlightPlanWaypoint(
            ident: "PT\(i)", kind: .fix, name: "Visit \(visit)", latitudeDeg: 0, longitudeDeg: Double(i),
            altitudeConstraint: .at(feet: 2500), turnType: .flyOver, turnDirection: .left,
            totUtcS: 1_800_000_000 + Int64(visit)
        )
    }

    private func receive(_ c: FlightDeckController, _ text: String) {
        let body = Array(text.utf8)
        let length = body.count + 8
        let packet = Data([1, UInt8(length & 255), UInt8(length >> 8), 12, 2, 80, 0, 16] + body)
        _ = c.ingestConnextBytes(packet, nowMs: RecordingInstant.sessionNowMs)
        c.refreshPanelAndSurveillanceStatus()
    }

    private func launch() -> FlightDeckController {
        let c = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: AeroDataPackStore(storeDirectory: device.directory),
            startingPlan: .lastUsed
        )
        c.sourceMode = .connextLiveTcp
        c.isGarminAccessoryConnected = true
        return c
    }

    @Test func repeatedVisitReturnsWithAllFourValues() throws {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = true
        let points = [point(1, 1), point(2, 2), point(1, 3)]
        c.replaceFlightPlanWaypoints(points)
        receive(c, full)
        receive(c, cut)
        let first = try #require(c.panelSetAside.first)
        #expect(first.name == "Visit 1")
        #expect(c.flightPlanWaypoints.last?.name == "Visit 3")
        receive(c, full)
        #expect(c.panelSetAside.isEmpty)
        #expect(c.flightPlanWaypoints.map(\.name) == points.map(\.name))
        #expect(c.flightPlanWaypoints.map(\.totUtcS) == points.map(\.totUtcS))
        #expect(c.flightPlanWaypoints.allSatisfy { $0.turnType == .flyOver && $0.turnDirection == .left })
        #expect(c.flightPlanWaypoints.allSatisfy { $0.altitudeConstraint == .at(feet: 2500) })
    }

    @Test func cancellationAndApprovalNeverSendAHold() throws {
        let c = launch()
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2)])
        receive(c, "\(full):H:PT1,000,AA0000,000,R,000,0052,15,0:AP:R15")
        let before = c.panelStatus.panelRouteTxCount
        #expect(c.sendPlanToPanel().isEmpty)
        let warning = try #require(c.panelSendWarning)
        #expect(warning.contains("HOLD at PT1 and approach R15"))
        c.cancelPanelSend()
        #expect(c.panelSendWarning == nil)
        #expect(c.panelStatus.panelRouteTxCount == before)
        #expect(c.sendPlanToPanel().isEmpty)
        let packet = try #require(c.confirmPanelSend().first)
        #expect(!String(decoding: packet, as: UTF8.self).contains(":H:"))
        #expect(c.panelStatus.panelRouteTxCount == before + 1)
        #expect(c.confirmPanelSend().isEmpty)
    }

    @Test func editingWhileWaitingAndKeepingMineSendNothing() {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = true
        receive(c, cut)
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2)])
        #expect(!c.sendPlanToPanel().isEmpty)
        c.replaceFlightPlanWaypoints(c.flightPlanWaypoints + [point(4, 3)])
        #expect(!c.waitingForPanel)
        #expect(!c.sendPlanToPanel().isEmpty)
        let tx = c.panelStatus.panelRouteTxCount
        c.checkPanelWait(at: RecordingInstant.sessionNowMs + 121_000)
        #expect(c.panelChoice)
        c.keepMyRoute()
        c.refreshPanelAndSurveillanceStatus()
        #expect(c.panelStatus.panelRouteTxCount == tx)
        c.resetConnextSession()
        receive(c, cut)
        #expect(!c.panelChoice && !c.waitingForPanel)
        #expect(c.flightPlanWaypoints.last?.ident == "PT4")
    }

    @Test func groundClearOffersExactUndo() {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = true
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2), point(1, 3)])
        receive(c, full)
        let plan = c.flightPlanWaypoints
        let now = RecordingInstant.sessionNowMs
        for age in stride(from: UInt64(5000), through: 0, by: -1000) {
            c.ingestDeviceGnss(latitudeDeg: 0, longitudeDeg: 0, gnssAltitudeM: 10,
                               groundSpeedKt: 7, groundTrackTrueDeg: 40, nowMs: now - min(age, now))
        }
        receive(c, "FPN/RP")
        #expect(c.flightPlanWaypoints.isEmpty && c.canUndoPanelClear)
        #expect(c.panelSetAside == plan)
        #expect(c.undoFlightPlanEdit())
        #expect(c.flightPlanWaypoints == plan)
        #expect(!c.canUndoPanelClear && c.panelSetAside.isEmpty)
    }

    @Test func restartPreservesOnlyThisPlansSetAside() throws {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = true
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2), point(1, 3)])
        receive(c, full)
        receive(c, cut)
        let now = RecordingInstant.sessionNowMs
        for age in stride(from: UInt64(4000), through: 0, by: -1000) {
            c.ingestDeviceGnss(latitudeDeg: 0, longitudeDeg: 0, gnssAltitudeM: 100,
                               groundSpeedKt: 85, groundTrackTrueDeg: 40, nowMs: now - min(age, now))
        }
        c.refreshPanelAndSurveillanceStatus()
        let next = launch()
        let visit = try #require(next.panelSetAside.first)
        #expect(visit.name == "Visit 1")
        #expect(visit.totUtcS == 1_800_000_001)
        next.startNewFlightPlan()
        #expect(next.panelSetAside.isEmpty)
    }

    @Test func choosingPanelKeepsLocalAltitudeAndEndsQuestion() throws {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = true
        let panel = "\(cut):AL:7500"
        receive(c, panel)
        c.replaceFlightPlanWaypoints([point(4, 1), point(1, 2)])
        #expect(!c.sendPlanToPanel().isEmpty)
        c.checkPanelWait(at: RecordingInstant.sessionNowMs + 121_000)
        #expect(c.panelChoice && c.panelAnswerAvailable)
        c.usePanelRoute()
        receive(c, panel)
        let last = try #require(c.flightPlanWaypoints.last)
        #expect(last.altitudeConstraint == .at(feet: 2500))
        #expect(last.name == "Visit 2")
        #expect(c.panelSetAside.first?.ident == "PT4")
        #expect(!c.panelChoice && !c.waitingForPanel)
    }

    @Test func obsoleteCacheIsRemovedOnLaunch() throws {
        let key = "com.sokolysystems.flightdeck.panelWaypointMetadataCache.v1"
        UserDefaults.standard.set(["PT1": 7500], forKey: key)
        let c = launch()
        #expect(UserDefaults.standard.object(forKey: key) == nil)
        c.startNewFlightPlan()
        receive(c, full)
        #expect(c.getPlanFromPanel())
        let first = try #require(c.flightPlanWaypoints.first)
        #expect(!first.altitudeConstraint.isAssigned)
    }
}

extension PanelMergeTests {
    @Test func activePlanShowsOnlyCurrentDifferences() throws {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = true
        receive(c, cut)
        let anchor = try #require(c.flightPlanWaypoints.last)
        #expect(c.panelRouteDifference == nil)
        c.replaceFlightPlanWaypoints([point(3, 3), anchor])
        #expect(c.panelRouteDifference == "Differs from panel: +PT3, −PT2")
        #expect(!c.panelSyncNote.contains("Synced"))
        receive(c, "\(cut):F:PT4,N00000E004000")
        #expect(c.panelSyncNote == "Merged with the panel route")
        #expect(c.panelRouteDifference == "Differs from panel: +PT3, −PT2")
        #expect(c.getPlanFromPanel())
        #expect(c.panelRouteDifference == nil)
        #expect(c.panelSetAside.first?.ident == "PT3")
        c.autoSyncPanelRoute = false
        receive(c, cut)
        #expect(c.panelRouteDifference == "Differs from panel: +PT4")
        c.isGarminAccessoryConnected = false
        #expect(c.panelRouteDifference == nil)
    }

    @Test func differenceAfterWaitAndKeepMine() {
        let c = launch()
        let previous = c.autoSyncPanelRoute
        defer { c.autoSyncPanelRoute = previous }
        c.autoSyncPanelRoute = false
        receive(c, cut)
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2)])
        #expect(c.panelRouteDifference == "Differs from panel: order")
        #expect(!c.sendPlanToPanel().isEmpty)
        #expect(c.panelRouteDifference == nil)
        c.replaceFlightPlanWaypoints(c.flightPlanWaypoints + [point(3, 3)])
        #expect(c.panelRouteDifference == "Differs from panel: +PT3")
        #expect(!c.sendPlanToPanel().isEmpty)
        c.checkPanelWait(at: RecordingInstant.sessionNowMs + 121_000)
        c.keepMyRoute()
        #expect(c.panelRouteDifference == "Differs from panel: +PT3")
        #expect(!c.panelSyncNote.contains("confirmed"))
    }

    @Test func unreadableRouteStaysVisibleUntilRepaired() {
        let c = launch()
        let bad = "\(full):UNREAD:45"
        receive(c, bad)
        #expect(c.panelRouteProblem == nil)
        receive(c, bad)
        #expect(c.panelRouteProblem == "Panel route can't be read. Check the panel.")
        #expect(c.panelStatus.panelUnreadableCount == 2)
        #expect(c.panelStatus.panelRouteError == "Unknown route tag UNREAD")
        receive(c, full)
        #expect(c.panelRouteProblem == nil)
        receive(c, bad)
        receive(c, bad)
        c.resetConnextSession()
        #expect(c.panelRouteProblem == nil)
    }

    @Test func cockpitPromptSurvivesAllRefusalsUntilSent() {
        let c = launch()
        c.clearFlightPlan()
        let prompt = CockpitFplPhasePrompt.sendRouteToPanel(routeSummary: "PT1 PT2")
        c.activeCockpitFplPrompt = prompt
        c.isGarminAccessoryConnected = false
        #expect(c.attemptPanelSend(deviceName: "iPad") == .failed("Not sent. Connect the panel and try again."))
        #expect(c.activeCockpitFplPrompt == prompt)
        c.isGarminAccessoryConnected = true
        c.panelStatus.panelAuthenticated = false
        #expect(c.attemptPanelSend(deviceName: "iPad") == .failed("The panel has not accepted this iPad yet. Reconnect and send again."))
        #expect(c.activeCockpitFplPrompt == prompt)
        c.panelStatus.panelAuthenticated = true
        #expect(c.attemptPanelSend(deviceName: "iPad") == .failed("This route cannot be sent to the panel."))
        #expect(c.activeCockpitFplPrompt == prompt)
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2)])
        c.panelStatus.panelAuthenticated = true
        #expect(c.attemptPanelSend(deviceName: "iPad") == .sent)
        #expect(c.activeCockpitFplPrompt == nil)
    }

    @Test func promptIsNotSettledByAWarningOrAFailedConfirmation() throws {
        let c = launch()
        receive(c, "\(full):AP:R12")
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2)])
        let prompt = CockpitFplPhasePrompt.sendRouteToPanel(routeSummary: "PT1 PT2")
        c.activeCockpitFplPrompt = prompt
        c.panelStatus.panelAuthenticated = true
        let result = c.attemptPanelSend(deviceName: "iPad")
        let warning = try #require(c.panelSendWarning)
        #expect(result == .confirmation(warning))
        #expect(c.activeCockpitFplPrompt == prompt)
        c.panelStatus.panelAuthenticated = false
        #expect(c.attemptPanelSend(deviceName: "iPad", confirming: true) ==
            .failed("The panel has not accepted this iPad yet. Reconnect and send again."))
        #expect(c.activeCockpitFplPrompt == prompt)
        #expect(c.panelStatus.panelRouteTxCount == 0)
        c.dismissCockpitFplPrompt(prompt)
        #expect(c.activeCockpitFplPrompt == nil)
    }
}

extension PanelMergeTests {
    @Test func protectedEmptyAnswerEndsWaitAndRestoresDifference() {
        let c = launch()
        c.replaceFlightPlanWaypoints([point(1, 1), point(2, 2)])
        receive(c, "FPN/RP")
        #expect(!c.sendPlanToPanel().isEmpty)
        c.checkPanelWait(at: RecordingInstant.sessionNowMs + 121_000)
        #expect(c.panelChoice && c.panelRouteDifference == nil)
        c.usePanelRoute()
        #expect(!c.waitingForPanel)
        #expect(c.panelSyncNote == "Panel has no flight plan")
        #expect(c.panelRouteDifference == "Differs from panel: +PT1, +PT2")
    }
}
