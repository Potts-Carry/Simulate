import Foundation
import QuartzCore
import RealityKit
import Testing
import simd
@testable import FlightDeckKit

@MainActor
@Suite("XR 3-DoF Boresight Calibration, Operating Mode & Entity Pooling")
struct XrBoresightAndPoolingTests {
    private static func makeTransform(yawDeg: Float, pitchDeg: Float, rollDeg: Float) -> simd_float4x4 {
        let degToRad = Float.pi / 180.0
        let qYaw = simd_quatf(angle: -yawDeg * degToRad, axis: SIMD3<Float>(0, 1, 0))
        let qPitch = simd_quatf(angle: pitchDeg * degToRad, axis: SIMD3<Float>(1, 0, 0))
        let qRoll = simd_quatf(angle: -rollDeg * degToRad, axis: SIMD3<Float>(0, 0, 1))
        let q = simd_normalize(qYaw * qPitch * qRoll)
        var m = simd_float4x4(q)
        m.columns.3 = SIMD4<Float>(0.1, 1.45, -0.2, 1.0)
        return m
    }

    private static func makeController(root: URL, suite: String) throws -> FlightDeckController {
        let defaults = try #require(UserDefaults(suiteName: "\(suite)-\(UUID().uuidString)"))
        let packStore = AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("packs"),
            subscriptionDefaults: defaults
        )
        let brf = BriefingSettingsStore(
            defaults: defaults,
            settingsKey: "brf",
            useKeychain: false,
            environment: .staging
        )
        return FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: packStore,
            fleetStore: AircraftFleetStore(defaults: defaults, storageKey: "fleet"),
            briefingSettingsStore: brf,
            fplStoreBaseDir: root.appendingPathComponent("fpl").path
        )
    }

    private static func clearTrimDefaults() {
        let d = UserDefaults.standard
        d.removeObject(forKey: FlightDeckController.boresightTrimYawDegDefaultsKey)
        d.removeObject(forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey)
        d.removeObject(forKey: FlightDeckController.boresightTrimRollDegDefaultsKey)
    }

    @Test("3-DoF boresight alignment zeros arbitrary yaw/pitch/roll bias and tracks cabin-relative head pose")
    func threeDofBoresightAlignmentAndRelativePose() throws {
        let defaults = UserDefaults.standard
        let savedYaw = defaults.object(forKey: FlightDeckController.boresightTrimYawDegDefaultsKey)
        let savedPitch = defaults.object(forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey)
        let savedRoll = defaults.object(forKey: FlightDeckController.boresightTrimRollDegDefaultsKey)
        defer {
            if let savedYaw { defaults.set(savedYaw, forKey: FlightDeckController.boresightTrimYawDegDefaultsKey) } else { defaults.removeObject(forKey: FlightDeckController.boresightTrimYawDegDefaultsKey) }
            if let savedPitch { defaults.set(savedPitch, forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey) } else { defaults.removeObject(forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey) }
            if let savedRoll { defaults.set(savedRoll, forKey: FlightDeckController.boresightTrimRollDegDefaultsKey) } else { defaults.removeObject(forKey: FlightDeckController.boresightTrimRollDegDefaultsKey) }
        }
        Self.clearTrimDefaults()

        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-xr-bs-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }

        let controller = try Self.makeController(root: root, suite: "xr-bs")
        controller.xrOperatingMode = .simulator

        // Simulate a headset seated at non-zero yaw + pitch + roll bias relative to ARKit world origin.
        let originFromCabin = Self.makeTransform(yawDeg: 32.0, pitchDeg: 8.0, rollDeg: -6.0)
        controller.alignXrBoresightToHeadTransform(originFromCabin)

        // Forward runway vector (-Z in cabin) transformed by cockpitBoresightQuat must match the head forward axis.
        let expectedFwd = simd_normalize(SIMD3<Float>(
            -originFromCabin.columns.2.x,
            -originFromCabin.columns.2.y,
            -originFromCabin.columns.2.z
        ))
        let alignedFwd = controller.cockpitBoresightQuat.act(SIMD3<Float>(0, 0, -1))
        #expect(simd_length(alignedFwd - expectedFwd) < 1e-4)

        // Cabin-relative head pose at exact alignment must be zero across all 3 axes.
        let zeroed = controller.computeCabinRelativeHeadPose(from: originFromCabin)
        #expect(abs(zeroed.yawRad) < 1e-4)
        #expect(abs(zeroed.pitchRad) < 1e-4)
        #expect(abs(zeroed.rollRad) < 1e-4)

        // Rotating head +25° right, -10° down, +5° right-ear tilt in cabin space must recover accurately.
        let degToRad = Float.pi / 180.0
        let qCabinToHead = simd_quatf(angle: -25.0 * degToRad, axis: SIMD3<Float>(0, 1, 0))
            * simd_quatf(angle: -10.0 * degToRad, axis: SIMD3<Float>(1, 0, 0))
            * simd_quatf(angle: -5.0 * degToRad, axis: SIMD3<Float>(0, 0, 1))
        let turnedHead = originFromCabin * simd_float4x4(qCabinToHead)
        let rel = controller.computeCabinRelativeHeadPose(from: turnedHead)
        #expect(abs(rel.yawRad - 25.0 * degToRad) < 1e-3)
        #expect(abs(rel.pitchRad - (-10.0 * degToRad)) < 1e-3)
        #expect(abs(rel.rollRad - 5.0 * degToRad) < 1e-3)

        // Backwards-compatible yaw property reflects the aligned boresight heading.
        #expect(abs(controller.cockpitBoresightYawRad - 32.0 * degToRad) < 0.05)

        // alignXrBoresightToCurrentHead delegates to rawHeadTransform when available.
        controller.rawHeadTransform = turnedHead
        controller.alignXrBoresightToCurrentHead()
        let reZeroed = controller.computeCabinRelativeHeadPose(from: turnedHead)
        #expect(abs(reZeroed.yawRad) < 1e-4)
        #expect(abs(reZeroed.pitchRad) < 1e-4)
        #expect(abs(reZeroed.rollRad) < 1e-4)
    }

    @Test("Boresight optical trim offsets persist across launches and reset cleanly")
    func boresightTrimPersistenceAndReset() throws {
        let defaults = UserDefaults.standard
        let savedYaw = defaults.object(forKey: FlightDeckController.boresightTrimYawDegDefaultsKey)
        let savedPitch = defaults.object(forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey)
        let savedRoll = defaults.object(forKey: FlightDeckController.boresightTrimRollDegDefaultsKey)
        defer {
            if let savedYaw { defaults.set(savedYaw, forKey: FlightDeckController.boresightTrimYawDegDefaultsKey) } else { defaults.removeObject(forKey: FlightDeckController.boresightTrimYawDegDefaultsKey) }
            if let savedPitch { defaults.set(savedPitch, forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey) } else { defaults.removeObject(forKey: FlightDeckController.boresightTrimPitchDegDefaultsKey) }
            if let savedRoll { defaults.set(savedRoll, forKey: FlightDeckController.boresightTrimRollDegDefaultsKey) } else { defaults.removeObject(forKey: FlightDeckController.boresightTrimRollDegDefaultsKey) }
        }
        Self.clearTrimDefaults()

        let rootA = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-xr-trim-a-\(UUID().uuidString)", isDirectory: true)
        let rootB = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-xr-trim-b-\(UUID().uuidString)", isDirectory: true)
        defer {
            try? FileManager.default.removeItem(at: rootA)
            try? FileManager.default.removeItem(at: rootB)
        }

        let c1 = try Self.makeController(root: rootA, suite: "xr-trim-a")
        c1.adjustXrBoresightTrim(dYawDeg: 1.5, dPitchDeg: -2.0, dRollDeg: 0.5)
        #expect(abs(c1.boresightTrimYawDeg - 1.5) < 1e-4)
        #expect(abs(c1.boresightTrimPitchDeg - (-2.0)) < 1e-4)
        #expect(abs(c1.boresightTrimRollDeg - 0.5) < 1e-4)

        // Fresh controller restores persisted trim offsets.
        let c2 = try Self.makeController(root: rootB, suite: "xr-trim-b")
        #expect(abs(c2.boresightTrimYawDeg - 1.5) < 1e-4)
        #expect(abs(c2.boresightTrimPitchDeg - (-2.0)) < 1e-4)
        #expect(abs(c2.boresightTrimRollDeg - 0.5) < 1e-4)

        // Reset clears both memory and persisted defaults.
        c2.resetXrBoresightTrim()
        #expect(c2.boresightTrimYawDeg == 0.0)
        #expect(c2.boresightTrimPitchDeg == 0.0)
        #expect(c2.boresightTrimRollDeg == 0.0)

        let c3 = try Self.makeController(root: rootB, suite: "xr-trim-c")
        #expect(c3.boresightTrimYawDeg == 0.0)
        #expect(c3.boresightTrimPitchDeg == 0.0)
        #expect(c3.boresightTrimRollDeg == 0.0)
    }

    @Test("XrOperatingMode defaults Internet ADS-B overlay OFF in Live Cockpit and resets on switch back")
    func xrOperatingModeInternetAdsbPolicy() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-xr-mode-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }

        let controller = try Self.makeController(root: root, suite: "xr-mode")
        #expect(controller.xrOperatingMode == .liveCockpit)
        #expect(controller.overlayInternetAdsbInXr == false)

        controller.xrOperatingMode = .simulator
        #expect(controller.xrReferenceFrameMode == .gravityHorizon)
        #expect(controller.crownTurn >= 0.85)
        controller.overlayInternetAdsbInXr = true
        #expect(controller.overlayInternetAdsbInXr == true)

        controller.xrOperatingMode = .liveCockpit
        #expect(controller.overlayInternetAdsbInXr == false)
        #expect(controller.xrReferenceFrameMode == .cabinWindshield)
        #expect(controller.crownTurn <= 0.20)
    }

    @Test("SvsRealityScene pools traffic entities across frames and removes expired trackIds")
    func svsRealitySceneTrafficPoolingAndExpiration() throws {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.seedMultiSourceSurveillanceDemo()
        let frame1 = try #require(controller.latestFrame)
        let jbu = try #require(frame1.traffic.first { $0.callsign == "JBU1990" })
        let dal = try #require(frame1.traffic.first { $0.callsign == "DAL402" })

        let scene = SvsRealityScene()
        let boresight = simd_quatf(angle: -0.2, axis: SIMD3<Float>(0, 1, 0))
        scene.update(
            with: frame1,
            designatedTrackId: jbu.trackId,
            headPose: PilotHeadPose(),
            declutterMode: .all,
            showAltitudeStems: true,
            showOffAxisCues: true,
            xrFrameMode: .cabinWindshield,
            boresightQuat: boresight
        )

        let idJbu1 = try #require(scene.trafficEntityIdentifier(for: jbu.trackId))
        let idDal1 = try #require(scene.trafficEntityIdentifier(for: dal.trackId))
        #expect(idJbu1 != idDal1)

        // Second frame with identical trackIds reuses the exact same Entity instances in-place.
        let nextMs = UInt64(max(CACurrentMediaTime() * 1000.0, 0)) + 16
        let frame2 = try #require(controller.stepFrame(nowMs: nextMs))
        scene.update(
            with: frame2,
            designatedTrackId: jbu.trackId,
            headPose: PilotHeadPose(yawRad: 0.9, pitchRad: 0.0, rollRad: 0.0),
            declutterMode: .all,
            showAltitudeStems: true,
            showOffAxisCues: true,
            xrFrameMode: .cabinWindshield,
            boresightQuat: boresight
        )
        let idJbu2 = try #require(scene.trafficEntityIdentifier(for: jbu.trackId))
        let idDal2 = try #require(scene.trafficEntityIdentifier(for: dal.trackId))
        #expect(idJbu1 == idJbu2)
        #expect(idDal1 == idDal2)
        #expect(scene.offAxisCueCount >= 1)

        // Frame without traffic removes expired trackIds from the pool and trafficGroup.
        let emptyFrame = FlightDeckFrame(
            generation: frame2.generation &+ 1,
            sourceMode: frame2.sourceMode,
            blend: frame2.blend,
            ownship: frame2.ownship,
            terrain: frame2.terrain,
            airspaceAlertLevel: frame2.airspaceAlertLevel,
            airspaceAlertMessage: frame2.airspaceAlertMessage,
            airspaces: frame2.airspaces,
            traffic: [],
            ownshipPhase: frame2.ownshipPhase,
            instruments: frame2.instruments
        )
        scene.update(
            with: emptyFrame,
            designatedTrackId: nil,
            headPose: PilotHeadPose(),
            declutterMode: .all,
            showAltitudeStems: true,
            showOffAxisCues: true,
            xrFrameMode: .cabinWindshield,
            boresightQuat: boresight
        )
        #expect(scene.trafficEntityIdentifier(for: jbu.trackId) == nil)
        #expect(scene.trafficEntityIdentifier(for: dal.trackId) == nil)
        #expect(scene.trafficEntityCount == 0)
        #expect(scene.offAxisCueCount == 0)
    }

    @Test("XrTrackingGuard detects tracking loss, translation/rotation jumps, ignores -q double-cover, and recovers")
    func xrTrackingGuardFaultsAndRecovery() {
        var guardState = XrTrackingGuard(
            maxTranslationJumpMeters: 1.5,
            maxRotationJumpDegrees: 35.0,
            recoveryStableFramesRequired: 3
        )
        let base = Self.makeTransform(yawDeg: 0, pitchDeg: 0, rollDeg: 0)
        let okBase = guardState.update(isTracked: true, originFromHead: base)
        #expect(okBase)
        #expect(!guardState.isTrackingDegraded)
        #expect(guardState.statusReason == nil)

        // Small step within thresholds remains healthy.
        var smallMove = base
        smallMove.columns.3.x += 0.4
        let okSmall = guardState.update(isTracked: true, originFromHead: smallMove)
        #expect(okSmall)
        #expect(!guardState.isTrackingDegraded)

        // Negated quaternion double-cover (-q vs +q) must not trigger a false rotation jump.
        let q179 = simd_quatf(angle: 179.0 * (Float.pi / 180.0), axis: SIMD3<Float>(0, 1, 0))
        let qNeg179 = simd_quatf(vector: -q179.vector)
        var mA = simd_float4x4(q179)
        mA.columns.3 = smallMove.columns.3
        var mB = simd_float4x4(qNeg179)
        mB.columns.3 = smallMove.columns.3
        guardState.reset(seedTransform: mA)
        let okDoubleCover = guardState.update(isTracked: true, originFromHead: mB)
        #expect(okDoubleCover)
        #expect(!guardState.isTrackingDegraded)

        // Translation jump > 1.5 m trips degraded alert.
        var bigShift = mB
        bigShift.columns.3.x += 2.0
        let okBigShift = guardState.update(isTracked: true, originFromHead: bigShift)
        #expect(!okBigShift)
        #expect(guardState.isTrackingDegraded)
        #expect(guardState.statusReason == XrTrackingGuard.degradedAlertMessage)

        // 2 stable frames keep it degraded; the 3rd recovers cleanly.
        let rec1 = guardState.update(isTracked: true, originFromHead: bigShift)
        let rec2 = guardState.update(isTracked: true, originFromHead: bigShift)
        let rec3 = guardState.update(isTracked: true, originFromHead: bigShift)
        #expect(!rec1)
        #expect(!rec2)
        #expect(rec3)
        #expect(!guardState.isTrackingDegraded)
        #expect(guardState.statusReason == nil)

        // Rotation jump > 35° trips degraded alert.
        let bigRot = Self.makeTransform(yawDeg: 60.0, pitchDeg: 0, rollDeg: 0)
        var bigRotAtPos = bigRot
        bigRotAtPos.columns.3 = bigShift.columns.3
        let okBigRot = guardState.update(isTracked: true, originFromHead: bigRotAtPos)
        #expect(!okBigRot)
        #expect(guardState.isTrackingDegraded)

        // Explicit reset (Align Cabin) clears immediately.
        guardState.reset(seedTransform: bigRotAtPos)
        #expect(!guardState.isTrackingDegraded)
        #expect(guardState.statusReason == nil)

        // Loss of tracking (`isTracked == false`) and NaN transform both trip degraded.
        let okUntracked = guardState.update(isTracked: false, originFromHead: bigRotAtPos)
        #expect(!okUntracked)
        #expect(guardState.isTrackingDegraded)
        guardState.reset()
        var nanTransform = base
        nanTransform.columns.3.y = .nan
        let okNan = guardState.update(isTracked: true, originFromHead: nanTransform)
        #expect(!okNan)
        #expect(guardState.isTrackingDegraded)
    }

    @Test("FlightDeckController exposes glyph atlas, offline-safe XR MapLibre style, snapshot box, and nonisolated step")
    func controllerXrRendererHelpersAndSnapshotBox() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-xr-helpers-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }

        let controller = try Self.makeController(root: root, suite: "xr-helpers")
        #expect(controller.instrumentGlyphAtlas.cellWidth == controller.glyphAtlas.cellWidth)
        #expect(controller.instrumentGlyphAtlas.cellHeight == controller.glyphAtlas.cellHeight)
        #expect(controller.instrumentGlyphAtlas.cellWidth > 0)

        let styleJson = controller.buildXrMapLibreStyleJson()
        let styleData = try #require(styleJson.data(using: .utf8))
        let parsed = try #require(try JSONSerialization.jsonObject(with: styleData) as? [String: Any])
        #expect(parsed["version"] as? Int == 8)
        let layers = try #require(parsed["layers"] as? [[String: Any]])
        let bg = try #require(layers.first { ($0["id"] as? String) == "background" })
        let paint = try #require(bg["paint"] as? [String: Any])
        #expect((paint["background-opacity"] as? Double) == 0.0)
        #expect((paint["background-color"] as? String) == "rgba(0, 0, 0, 0)")

        controller.crownTurn = 0.42
        controller.xrReferenceFrameMode = .gravityHorizon
        controller.designatedTrackId = 777
        let snap1 = try #require(controller.latestXrRenderSnapshot())
        #expect(abs(snap1.crownTurn - 0.42) < 1e-4)
        #expect(snap1.xrReferenceFrameMode == .gravityHorizon)
        #expect(snap1.designatedTrackId == 777)

        let nowMs = UInt64(max(CACurrentMediaTime() * 1000.0, 1_000))
        let stepped = try #require(
            controller.stepXrFrame(nowMs: nowMs, headPose: PilotHeadPose(yawRad: 0.1, pitchRad: -0.05, rollRad: 0.0))
        )
        let snap2 = try #require(controller.latestXrRenderSnapshot())
        #expect(snap2.frame?.generation == stepped.generation)
        #expect(snap2.designatedTrackId == 777)

        controller.startSimulatorDiscovery()
        controller.stopSimulatorDiscovery()
        #expect(controller.discoveredSimulators.isEmpty)
        #expect(!controller.isXPlaneUdpListening)
    }
}
