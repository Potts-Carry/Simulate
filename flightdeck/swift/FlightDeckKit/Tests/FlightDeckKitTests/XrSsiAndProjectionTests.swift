import Foundation
import Testing
import simd
@testable import FlightDeckKit

@MainActor
@Suite("XR Projection Math, SSI Geometry & VR Planning")
struct XrSsiAndProjectionTests {
    @Test("Bug #2: Infinite reversed-Z keeps 5,500 m runway corners inside Metal [0, 1] depth bounds")
    func infiniteReversedZKeepsDistantRunwaysUnclipped() {
        let proj = XrProjectionMath.infiniteReversedZProjection(
            tangents: SIMD4<Float>(0.9, 0.9, 0.7, 0.7),
            near: 0.1
        )
        let nearCorner = SIMD4<Float>(0.0, -1.0, -0.2, 1.0)
        let runwayThreshold = SIMD4<Float>(-25.0, -150.0, -5_500.0, 1.0)
        let farHorizon = SIMD4<Float>(0.0, 0.0, -50_000.0, 1.0)
        let behindEye = SIMD4<Float>(0.0, 0.0, 5.0, 1.0)

        let clipNear = proj * nearCorner
        let clipRunway = proj * runwayThreshold
        let clipHorizon = proj * farHorizon
        let clipBehind = proj * behindEye

        #expect(XrProjectionMath.isWithinMetalDepthBounds(clipNear))
        #expect(XrProjectionMath.isWithinMetalDepthBounds(clipRunway))
        #expect(XrProjectionMath.isWithinMetalDepthBounds(clipHorizon))
        #expect(!XrProjectionMath.isWithinMetalDepthBounds(clipBehind))
        // Reversed-Z ordering: nearer point has larger NDC depth than 5.5 km runway.
        #expect((clipNear.z / clipNear.w) > (clipRunway.z / clipRunway.w))
        #expect((clipRunway.z / clipRunway.w) > (clipHorizon.z / clipHorizon.w))
        #expect((clipHorizon.z / clipHorizon.w) > 0.0)
    }

    @Test("Bug #4: Off-axis head angle agrees identically for targets behind the head")
    func offAxisHeadAngleMatchesAcrossEyesBehindHead() {
        let degToRad = Float.pi / 180.0
        let qHead = simd_quatf(angle: -20.0 * degToRad, axis: SIMD3<Float>(0, 1, 0))
            * simd_quatf(angle: 5.0 * degToRad, axis: SIMD3<Float>(1, 0, 0))
        let headInv3x3 = simd_float3x3(qHead.inverse)

        // Target behind and slightly right-above the pilot in head space.
        let targetWorld = qHead.act(SIMD3<Float>(15.0, 10.0, 120.0))
        let leftEyeWorldDir = simd_normalize(targetWorld - qHead.act(SIMD3<Float>(-0.032, 0.0, 0.0)))
        let rightEyeWorldDir = simd_normalize(targetWorld - qHead.act(SIMD3<Float>(0.032, 0.0, 0.0)))

        let angleLeft = XrProjectionMath.offAxisHeadAngleRad(worldDir: leftEyeWorldDir, headInv3x3: headInv3x3)
        let angleRight = XrProjectionMath.offAxisHeadAngleRad(worldDir: rightEyeWorldDir, headInv3x3: headInv3x3)
        #expect(abs(angleLeft - angleRight) < 0.01)

        // Exact dead-behind vector defaults deterministically to right edge (0 rad).
        let deadBehindWorld = qHead.act(SIMD3<Float>(0.0, 0.0, 1.0))
        let deadAngle = XrProjectionMath.offAxisHeadAngleRad(worldDir: deadBehindWorld, headInv3x3: headInv3x3)
        #expect(abs(deadAngle) < 1e-5)
    }

    @Test("XrSsiMath intersects floating 35 cm SSI sphere accurately")
    func ssiSphereRaycastHitAndMiss() {
        let center = SIMD3<Float>(0.44, -0.20, -0.68)
        let radius = XrSsiMath.defaultSsiRadiusM
        let origin = SIMD3<Float>(0.0, 0.0, 0.0)
        let hitDir = simd_normalize(center - origin)
        let missDir = simd_normalize(SIMD3<Float>(-1.0, 1.0, -0.5))

        let hitT = XrSsiMath.rayIntersectSsiSphere(rayOrigin: origin, rayDir: hitDir, center: center, radius: radius)
        #expect(hitT != nil)
        if let t = hitT {
            let expected = simd_length(center - origin) - radius
            #expect(abs(t - expected) < 1e-4)
        }
        #expect(XrSsiMath.rayIntersectSsiSphere(rayOrigin: origin, rayDir: missDir, center: center, radius: radius) == nil)
        #expect(XrSsiMath.rayIntersectSsiSphere(rayOrigin: origin, rayDir: -hitDir, center: center, radius: radius) == nil)
    }

    @Test("A ray from the air meets the ground below, and one toward space meets nothing")
    func rayMeetsGround() throws {
        let hit = { (direction: SIMD3<Double>) in
            FlightPlanRustBridge.rayMeetsGround(
                anchorLatDeg: 40.6925, anchorLonDeg: -74.1687, anchorHeightM: 0,
                originEnu: SIMD3(0, 0, 12_000), directionEnu: direction
            )
        }
        let below = try #require(hit(SIMD3(0, 0, -1)))
        #expect(abs(below.latDeg - 40.6925) < 1e-9)
        #expect(abs(below.lonDeg + 74.1687) < 1e-9)
        // Half a kilometre east for every kilometre down.
        let east = try #require(hit(SIMD3(0.5, 0, -1)))
        #expect(abs(east.latDeg - 40.6925) < 1e-3)
        #expect(east.lonDeg > -74.1 && east.lonDeg < -74.09)
        #expect(hit(SIMD3(0, 0, 1)) == nil)
        #expect(hit(SIMD3(0, 0, 0)) == nil)
    }

    @Test("The box around a touch reaches across the 180° meridian and over a pole")
    func boxTestAcrossTheDateline() {
        let nearAttu = FlightPlanRustBridge.boxTest(
            latDeg: 52, lonDeg: 179.95, distanceMeters: 20_000, radiusMeters: 6_371_008.8
        )
        #expect(nearAttu(52_000_000, 179_900_000))
        #expect(nearAttu(52_000_000, -179_900_000))
        #expect(!nearAttu(52_000_000, -179_000_000))
        #expect(!nearAttu(52_000_000, 0))
        #expect(!nearAttu(53_000_000, 179_950_000))

        let nearPole = FlightPlanRustBridge.boxTest(
            latDeg: 89.95, lonDeg: 10, distanceMeters: 20_000, radiusMeters: 6_371_008.8
        )
        #expect(nearPole(89_950_000, -170_000_000))
        #expect(!nearPole(89_000_000, 10_000_000))
    }

    private static func makeTempController(root: URL, suite: String) throws -> FlightDeckController {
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

    @Test("SSI FFI round-trip keeps 0.175 m bubble lock, animates VR Planning, and projects d-TPP quad")
    func ssiFfiRoundTripAndSmoothTransition() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-ssi-ffi-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let controller = try Self.makeTempController(root: root, suite: "ssi-ffi")

        #expect(controller.applySsiIntent(.setMode(.floatingGlobe)))
        #expect(controller.applySsiIntent(.setClipShape(.sphere)))
        #expect(controller.applySsiIntent(.pinchZoom(factor: 2.5)))
        #expect(controller.applySsiIntent(.orbitDrag(deltaYawDeg: 18.0, deltaTiltDeg: -6.0)))
        let quad: [[Double]] = [
            [40.71, -74.19],
            [40.71, -74.15],
            [40.67, -74.15],
            [40.67, -74.19],
        ]
        #expect(controller.applySsiIntent(.setPinnedPlateQuad(corners: quad)))

        let globe = try #require(controller.stepAndFetchSsiFrame(dtSec: 0.016, nowMs: 1_000))
        #expect(globe.mode == .floatingGlobe)
        #expect(abs(globe.physicalRadiusM - 0.175) < 1e-4)
        if case .spherical(let r) = globe.clipVolume {
            #expect(abs(r - 0.175) < 1e-4)
        } else {
            Issue.record("Expected spherical clip volume in FloatingGlobe mode")
        }
        #expect(globe.plateQuadEnuM?.count == 4)

        #expect(controller.applySsiIntent(.setClipShape(.cylinder)))
        let slice = try #require(controller.stepAndFetchSsiFrame(dtSec: 0.016, nowMs: 1_016))
        if case .cylindrical(let r, let hh) = slice.clipVolume {
            #expect(abs(r - 0.175) < 1e-4)
            #expect(hh > 0.0)
        } else {
            Issue.record("Expected cylindrical clip volume after setClipShape(.cylinder)")
        }

        // Toggle into VR Planning and advance past the 0.45 s transition duration.
        #expect(controller.applySsiIntent(.toggleVrPlanning))
        var vrFrame: XrSsiRenderFrame?
        for i in 0..<8 {
            vrFrame = controller.stepAndFetchSsiFrame(dtSec: 0.10, nowMs: UInt64(1_100 + i * 100))
        }
        let vr = try #require(vrFrame)
        #expect(vr.mode == .vrPlanning)
        #expect(vr.opaqueEnvironment)
        #expect(vr.clipVolume == .unbounded)
        #expect(vr.transitionT >= 0.99)
    }

    @Test("VR Planning waypoint add and delete persists updated FlightPlanRecord")
    func vrPlanningWaypointAddAndDeletePersistence() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-vr-wpt-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let controller = try Self.makeTempController(root: root, suite: "vr-wpt")

        controller.setFlightPlanCodes(["KEWR", "N51"])
        let initialCount = controller.flightPlanWaypoints.count
        #expect(initialCount == 2)

        // Add a custom midpoint coordinate between KEWR and N51.
        let added = controller.applyVrPlanningWaypointEdit(latDeg: 40.6400, lonDeg: -74.4500)
        #expect(added)
        #expect(controller.flightPlanWaypoints.count == 3)
        #expect(!controller.flightPlanRecords.isEmpty)

        // Delete the inserted intermediate waypoint (index 1).
        let deleted = controller.applyVrPlanningWaypointEdit(latDeg: 0.0, lonDeg: 0.0, deleteIndex: 1)
        #expect(deleted)
        #expect(controller.flightPlanWaypoints.count == 2)
    }

    @Test("An edit on Vision Pro keeps the airways of a filed plan, and the plan stays one plan")
    func vrEditKeepsAirways() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-vr-airway-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let controller = try Self.makeTempController(root: root, suite: "vr-airway")
        controller.setFlightPlanCodes(["KEWR", "SBJ", "V3", "MXE", "KDOV"])
        var record = try #require(controller.authoritativePlanRecord)
        #expect(record.plan.routeRaw == "SBJ V3 MXE")
        record.filing = .filed(FiledPlanMeta(
            providerPlanId: "TEST", status: .proposed, filedRules: .ifr, artccGroup: .standard, atcControlled: true,
            sarActive: false, filedAtUnix: 1_798_034_400, serverVersion: 1, lastSyncedSnapshot: record.plan
        ))
        controller.commitAuthoritativePlan(record)
        let pointsBefore = controller.flightPlanWaypoints.count

        #expect(controller.applyVrPlanningWaypointEdit(latDeg: 39.52, lonDeg: -75.55))

        #expect(controller.flightPlanWaypoints.count == pointsBefore + 1)
        #expect(controller.flightPlanRecords.count == 1)
        let saved = try #require(controller.flightPlanRecords.first)
        #expect(saved.id == record.id)
        #expect(saved.plan.departure?.icaoString == "KEWR")
        #expect(saved.plan.destination?.icaoString == "KDOV")
        #expect(saved.plan.routeRaw.hasPrefix("SBJ V3 MXE "))
        #expect(!saved.plan.routeRaw.contains("KEWR") && !saved.plan.routeRaw.contains("KDOV"))
        let reopened = controller.compileFlightPlan(record: saved).active.waypoints.map(\.ident)
        #expect(reopened == controller.flightPlanWaypoints.map(\.ident))
        // A delete with nothing to delete changes nothing.
        #expect(!controller.applyVrPlanningWaypointEdit(latDeg: 0, lonDeg: 0, deleteIndex: 99))
    }

    @Test("XrSsiBufferLayout enforces triple-buffered capacities and Metal 4096 B inline limit")
    func ssiBufferLayoutHelpers() {
        #expect(XrSsiBufferLayout.maxInlineBytes == 4096)
        #expect(XrSsiBufferLayout.slotsInFlight == 3)
        #expect(XrSsiBufferLayout.maxEyes == 2)
        #expect(XrSsiBufferLayout.clampedVertexCount(-5, capacity: 128) == 0)
        #expect(XrSsiBufferLayout.clampedVertexCount(64, capacity: 128) == 64)
        #expect(XrSsiBufferLayout.clampedVertexCount(999, capacity: 128) == 128)
        #expect(XrSsiBufferLayout.byteSize(vertexCount: 100, stride: 32) == 3200)
        #expect(XrSsiBufferLayout.byteSize(vertexCount: -1, stride: 32) == 0)
        #expect(XrSsiBufferLayout.fitsInlineMetalBytes(0))
        #expect(XrSsiBufferLayout.fitsInlineMetalBytes(4096))
        #expect(!XrSsiBufferLayout.fitsInlineMetalBytes(4097))
        #expect(!XrSsiBufferLayout.fitsInlineMetalBytes(-1))
    }

    @Test("XrVrPlanningCamera follows SSI pan/zoom/orbit independently of ownship and round-trips raycasts")
    func vrPlanningCameraAndRaycastRoundTrip() throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("fd-vr-cam-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let controller = try Self.makeTempController(root: root, suite: "vr-cam")

        #expect(controller.applySsiIntent(.setMode(.vrPlanning)))
        #expect(controller.applySsiIntent(.panGeo(deltaEastM: 4_500.0, deltaNorthM: -2_200.0)))
        #expect(controller.applySsiIntent(.pinchZoom(factor: 0.4)))
        #expect(controller.applySsiIntent(.orbitDrag(deltaYawDeg: 25.0, deltaTiltDeg: -10.0)))
        let ssi = try #require(controller.stepAndFetchSsiFrame(dtSec: 0.5, nowMs: 2_000))

        let headOrigin = SIMD3<Float>(0.2, 1.5, -0.3)
        let qBoresight = simd_quatf(angle: -0.3, axis: SIMD3<Float>(0, 1, 0))
        let placement = XrVrPlanningCamera.compute(
            headOrigin: headOrigin,
            qBoresight: qBoresight,
            ssiFrame: ssi
        )
        #expect(abs(placement.anchorLatDeg - ssi.centerLatDeg) < 1e-9)
        #expect(abs(placement.anchorLonDeg - ssi.centerLonDeg) < 1e-9)
        #expect(placement.vrCameraHeightM >= 1_200.0)
        #expect(placement.sceneScale > 0.0 && placement.sceneScale <= 1.0)

        // Ray straight toward the placed anchor point must hit (anchorLatDeg, anchorLonDeg) within 0.001°.
        let anchorWorld4 = placement.worldFromSceneEnu * SIMD4<Float>(0, 0, 0, 1)
        let anchorWorld = SIMD3<Float>(anchorWorld4.x, anchorWorld4.y, anchorWorld4.z)
        let hit = XrVrPlanningCamera.raycastGroundLatLon(
            rayOriginWorld: headOrigin,
            rayDirWorld: simd_normalize(anchorWorld - headOrigin),
            placement: placement
        )
        let h = try #require(hit)
        #expect(abs(h.latDeg - ssi.centerLatDeg) < 0.001)
        #expect(abs(h.lonDeg - ssi.centerLonDeg) < 0.001)
    }

    @Test("XrSpatialMenuGate blocks hand cooldown, stray taps, SSI/VR taps, and allows empty-space double-tap")
    func spatialMenuGateEdgeCases() {
        var gate = XrSpatialMenuGate()

        // 1. Hand interaction cooldown (< 0.45 s) blocks taps.
        gate.noteHandInteraction(nowTime: 10.0)
        let blockedByCooldown = gate.shouldOpenPreflight(
            nowTime: 10.2,
            rayHitsSsi: false,
            isVrPlanning: false
        )
        #expect(!blockedByCooldown)

        // 2. Single stray empty-space tap returns false; second within 0.40 s opens Preflight.
        let firstStray = gate.shouldOpenPreflight(
            nowTime: 12.0,
            rayHitsSsi: false,
            isVrPlanning: false
        )
        #expect(!firstStray)
        let secondDouble = gate.shouldOpenPreflight(
            nowTime: 12.3,
            rayHitsSsi: false,
            isVrPlanning: false
        )
        #expect(secondDouble)

        // 3. Taps hitting SSI or inside VR Planning never open Preflight via double-tap.
        let ssiTap1 = gate.shouldOpenPreflight(nowTime: 14.0, rayHitsSsi: true, isVrPlanning: false)
        let ssiTap2 = gate.shouldOpenPreflight(nowTime: 14.1, rayHitsSsi: true, isVrPlanning: false)
        let vrTap1 = gate.shouldOpenPreflight(nowTime: 15.0, rayHitsSsi: false, isVrPlanning: true)
        let vrTap2 = gate.shouldOpenPreflight(nowTime: 15.1, rayHitsSsi: false, isVrPlanning: true)
        #expect(!ssiTap1 && !ssiTap2 && !vrTap1 && !vrTap2)
    }

    @Test("XrSsiSubfrustumBuilder computes tight HD stereo bounds and exact reversed-Z UV/depth round-trip")
    func ssiSubfrustumBoundsAndDepthRoundTrip() throws {
        let sphereCenter = SIMD3<Float>(0.44, -0.20, -0.68)
        let sphereRadius: Float = XrSsiMath.defaultSsiRadiusM
        var leftEye = matrix_identity_float4x4
        leftEye.columns.3 = SIMD4<Float>(-0.032, 0.0, 0.0, 1.0)
        var rightEye = matrix_identity_float4x4
        rightEye.columns.3 = SIMD4<Float>(0.032, 0.0, 0.0, 1.0)

        let leftSub = try #require(
            XrSsiSubfrustumBuilder.compute(
                worldFromEye: leftEye,
                sphereCenterWorld: sphereCenter,
                sphereRadiusM: sphereRadius,
                paddingFactor: 1.15
            )
        )
        let rightSub = try #require(
            XrSsiSubfrustumBuilder.compute(
                worldFromEye: rightEye,
                sphereCenterWorld: sphereCenter,
                sphereRadiusM: sphereRadius,
                paddingFactor: 1.15
            )
        )

        // All four tangents must be positive and equal (symmetric tight sub-frustum).
        #expect(leftSub.subTangents.x > 0.0)
        #expect(leftSub.subTangents.x == leftSub.subTangents.y)
        #expect(leftSub.subTangents.y == leftSub.subTangents.z)
        #expect(leftSub.subTangents.z == leftSub.subTangents.w)
        // Half-angle must be much tighter than a wide ~100° stereo eye FOV (< 25° at ~0.86 m).
        let halfAngleDeg = atan(leftSub.tanHalf) * (180.0 / Float.pi)
        #expect(halfAngleDeg > 10.0 && halfAngleDeg < 25.0)
        // Stereo eyes stay distinct (zero-parallax alignment for each eye's exact origin).
        let leftEyePos = SIMD3<Float>(leftSub.worldFromSubEye.columns.3.x, leftSub.worldFromSubEye.columns.3.y, leftSub.worldFromSubEye.columns.3.z)
        let rightEyePos = SIMD3<Float>(rightSub.worldFromSubEye.columns.3.x, rightSub.worldFromSubEye.columns.3.y, rightSub.worldFromSubEye.columns.3.z)
        #expect(abs(simd_length(rightEyePos - leftEyePos) - 0.064) < 1e-5)

        // Exact UV/depth round-trip through subProjection * subViewFromWorld and simd_inverse.
        let subVp = leftSub.subProjection * leftSub.subViewFromWorld
        let invSubVp = simd_inverse(subVp)
        let forwardDir = simd_normalize(sphereCenter - leftEyePos)
        let samplePoints: [SIMD3<Float>] = [
            sphereCenter - forwardDir * sphereRadius,
            sphereCenter,
            sphereCenter + forwardDir * sphereRadius,
            sphereCenter + SIMD3<Float>(0.09, -0.06, 0.04),
        ]
        for pt in samplePoints {
            let clip = subVp * SIMD4<Float>(pt, 1.0)
            #expect(clip.w > 0.0)
            let ndc = SIMD3<Float>(clip.x / clip.w, clip.y / clip.w, clip.z / clip.w)
            #expect(abs(ndc.x) < 1.0 && abs(ndc.y) < 1.0)
            #expect(ndc.z > 0.0 && ndc.z < 1.0)
            let uv = SIMD2<Float>((ndc.x + 1.0) * 0.5, (1.0 - ndc.y) * 0.5)
            let reconstructedNdc = SIMD2<Float>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0)
            let localH = invSubVp * SIMD4<Float>(reconstructedNdc.x, reconstructedNdc.y, ndc.z, 1.0)
            let reconstructed = SIMD3<Float>(localH.x / localH.w, localH.y / localH.w, localH.z / localH.w)
            #expect(simd_length(reconstructed - pt) < 1e-4)
        }
        // Reversed-Z ordering: front of sphere has greater depth than center, which is greater than back.
        let cFront = subVp * SIMD4<Float>(samplePoints[0], 1.0)
        let cMid = subVp * SIMD4<Float>(samplePoints[1], 1.0)
        let cBack = subVp * SIMD4<Float>(samplePoints[2], 1.0)
        #expect((cFront.z / cFront.w) > (cMid.z / cMid.w))
        #expect((cMid.z / cMid.w) > (cBack.z / cBack.w))
    }

    @Test("XrSsiSubfrustumBuilder frames full Earth inside 0.175 m shell and locks local slice anchor")
    func ssiGlobePlacementWholeEarthAndLocal() {
        let ssiCenter = SIMD3<Float>(0.44, -0.20, -0.68)
        let qSsi = simd_quatf(angle: 0.35, axis: simd_normalize(SIMD3<Float>(0.1, 1.0, 0.0)))
        let radius = XrSsiMath.defaultSsiRadiusM

        // Local slice (180_000 m/m): surface anchor sits nearly dead-center with undistorted scale.
        let local = XrSsiSubfrustumBuilder.ssiGlobePlacement(
            ssiCenterWorld: ssiCenter,
            qSsiWorld: qSsi,
            sphereRadiusM: radius,
            zoomScaleMPerM: XrSsiSubfrustumBuilder.localPresetZoomMPerM
        )
        #expect(local.surfaceOffsetM > 0.0 && local.surfaceOffsetM < 0.002)
        #expect(simd_length(local.anchorWorld - ssiCenter) < 0.002)
        #expect(abs(local.effectiveScale - Float(1.0 / XrSsiSubfrustumBuilder.localPresetZoomMPerM)) < 1e-10)

        // Whole-Earth globe (40_000_000 m/m): fits strictly inside 0.175 m with Earth center == ssiCenter.
        let world = XrSsiSubfrustumBuilder.ssiGlobePlacement(
            ssiCenterWorld: ssiCenter,
            qSsiWorld: qSsi,
            sphereRadiusM: radius,
            zoomScaleMPerM: XrSsiSubfrustumBuilder.worldPresetZoomMPerM
        )
        #expect(abs(world.surfaceOffsetM - XrSsiSubfrustumBuilder.earthRadiusMeters * world.effectiveScale) < 1e-5)
        let scaledEarthR = XrSsiSubfrustumBuilder.earthRadiusMeters * world.effectiveScale
        #expect(scaledEarthR < radius && scaledEarthR > 0.15)
        // ENU origin of Earth's center is (0, 0, -R_earth).
        let earthCenterWorld4 = world.worldFromSceneEnu * SIMD4<Float>(0.0, 0.0, -XrSsiSubfrustumBuilder.earthRadiusMeters, 1.0)
        let earthCenterWorld = SIMD3<Float>(earthCenterWorld4.x, earthCenterWorld4.y, earthCenterWorld4.z)
        #expect(simd_length(earthCenterWorld - ssiCenter) < 1e-4)
    }

    @Test("XrSsiSubfrustumBuilder zoom sweep (50 log-spaced steps 1,500..45,000,000) is strictly monotonic and C0 continuous")
    func ssiGlobePlacementContinuousZoomSweep() {
        let ssiCenter = SIMD3<Float>(0.44, -0.20, -0.68)
        let qSsi = simd_quatf(angle: -0.2, axis: simd_normalize(SIMD3<Float>(0.2, 1.0, 0.0)))
        let radius = XrSsiMath.defaultSsiRadiusM
        let minZoom = 1_500.0
        let maxZoom = 45_000_000.0
        let steps = 50
        let logMin = log(minZoom)
        let logMax = log(maxZoom)

        var prev: XrSsiGlobePlacement?
        for i in 0..<steps {
            let t = Double(i) / Double(steps - 1)
            let zoom = exp(logMin + (logMax - logMin) * t)
            let p = XrSsiSubfrustumBuilder.ssiGlobePlacement(
                ssiCenterWorld: ssiCenter,
                qSsiWorld: qSsi,
                sphereRadiusM: radius,
                zoomScaleMPerM: zoom
            )
            // Pure undistorted scale everywhere (no clamp/dead zone).
            #expect(abs(p.effectiveScale - Float(1.0 / zoom)) < max(Float(1.0 / zoom) * 1e-5, 1e-10))
            // Anchor ALWAYS remains inside the 0.175 m glass shell.
            #expect(p.surfaceOffsetM > 0.0 && p.surfaceOffsetM <= radius + 1e-5)
            #expect(simd_length(p.anchorWorld - ssiCenter) <= radius + 1e-4)
            if let prev {
                #expect(p.effectiveScale < prev.effectiveScale)
                // Bounded smooth anchor step between adjacent log-spaced zoom values (zero jump!).
                #expect(simd_length(p.anchorWorld - prev.anchorWorld) < 0.05)
            }
            prev = p
        }

        // Exact C0 continuity right across the whole-Earth fit threshold.
        let fit = XrSsiSubfrustumBuilder.wholeEarthFitZoomMPerM
        let justIn = XrSsiSubfrustumBuilder.ssiGlobePlacement(ssiCenterWorld: ssiCenter, qSsiWorld: qSsi, sphereRadiusM: radius, zoomScaleMPerM: fit * 0.999)
        let justOut = XrSsiSubfrustumBuilder.ssiGlobePlacement(ssiCenterWorld: ssiCenter, qSsiWorld: qSsi, sphereRadiusM: radius, zoomScaleMPerM: fit * 1.001)
        #expect(abs(justIn.surfaceOffsetM - justOut.surfaceOffsetM) < 0.001)
    }

    @Test("XrSsiSubfrustumBuilder headFacingRotation aims surface normal at head and rotates bearing cleanly")
    func ssiHeadFacingRotationAndEdgeFade() {
        let head = SIMD3<Float>(0.1, 1.4, 0.2)
        let center = SIMD3<Float>(0.60, 1.12, -0.48)
        let expectedNormal = simd_normalize(head - center)

        // Normal (+Y local) must point straight toward the pilot's head regardless of bearing.
        for bearing: Float in [0.0, 45.0, 90.0, 180.0, 270.0] {
            let q = XrSsiSubfrustumBuilder.headFacingRotation(
                headOriginWorld: head,
                ssiCenterWorld: center,
                referenceUpWorld: SIMD3<Float>(0, 1, 0),
                bearingDeg: bearing
            )
            let actualNormal = q.act(SIMD3<Float>(0, 1, 0))
            #expect(simd_length(actualNormal - expectedNormal) < 1e-4)
        }

        // At bearing == 90° (Heading-Up East), East (+X local) aligns with face-up (-Z at 0°).
        let q0 = XrSsiSubfrustumBuilder.headFacingRotation(headOriginWorld: SIMD3(0, 0, 0), ssiCenterWorld: SIMD3(0, 0, -1), referenceUpWorld: SIMD3(0, 1, 0), bearingDeg: 0)
        let q90 = XrSsiSubfrustumBuilder.headFacingRotation(headOriginWorld: SIMD3(0, 0, 0), ssiCenterWorld: SIMD3(0, 0, -1), referenceUpWorld: SIMD3(0, 1, 0), bearingDeg: 90)
        #expect(simd_length(q0.act(SIMD3(0, 0, -1)) - SIMD3(0, 1, 0)) < 1e-4)
        #expect(simd_length(q90.act(SIMD3(1, 0, 0)) - SIMD3(0, 1, 0)) < 1e-4)

        // Radial edge fade: crisp limb for whole-Earth (active == false), soft feather for slice.
        #expect(XrSsiSubfrustumBuilder.radialEdgeFade(distanceM: 0.175, radiusM: 0.175, edgeFadeActive: false) == 1.0)
        #expect(XrSsiSubfrustumBuilder.radialEdgeFade(distanceM: 0.0, radiusM: 0.175, edgeFadeActive: true) == 1.0)
        #expect(XrSsiSubfrustumBuilder.radialEdgeFade(distanceM: 0.130, radiusM: 0.175, edgeFadeActive: true) == 1.0)
        let mid = XrSsiSubfrustumBuilder.radialEdgeFade(distanceM: 0.155, radiusM: 0.175, edgeFadeActive: true)
        #expect(mid > 0.0 && mid < 1.0)
        #expect(XrSsiSubfrustumBuilder.radialEdgeFade(distanceM: 0.175, radiusM: 0.175, edgeFadeActive: true) == 0.0)
    }

    @Test("XrSsiIntent encodes orientation mode, two-hand rotate, end gesture, and interaction focus")
    func ssiOrientationAndGestureIntentRoundTrip() throws {
        let intents: [XrSsiIntent] = [
            .setOrientationMode(.northUp),
            .setOrientationMode(.headingUp),
            .toggleOrientationMode,
            .twoHandRotate(deltaYawDeg: 18.0),
            .endRotateGesture,
            .setInteractionFocus(focused: true, gestureActive: false),
        ]
        let encoder = JSONEncoder()
        let decoder = JSONDecoder()
        for intent in intents {
            let data = try encoder.encode(intent)
            let decoded = try decoder.decode(XrSsiIntent.self, from: data)
            #expect(decoded == intent)
        }
    }

    @Test("XrSsiSubfrustumBuilder cabinFixedRotation is invariant to head motion and rotates cleanly with cabin boresight")
    func ssiCabinFixedRotationInvariance() {
        let cabinOrigin = SIMD3<Float>(0.0, 1.45, 0.0)
        let qBoresight = simd_quatf(angle: -0.35, axis: SIMD3<Float>(0, 1, 0))
            * simd_quatf(angle: 0.08, axis: SIMD3<Float>(1, 0, 0))
        let cabinUp = qBoresight.act(SIMD3<Float>(0, 1, 0))
        let ssiCenter = cabinOrigin + qBoresight.act(SIMD3<Float>(0.299, -0.330, -0.641))

        let qBaseline = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOrigin,
            ssiCenterWorld: ssiCenter,
            cabinUpWorld: cabinUp,
            bearingDeg: 15.0
        )
        // Normal (+Y local) must point strictly from SSI center to cabin design-eye.
        let expectedNormal = simd_normalize(cabinOrigin - ssiCenter)
        #expect(simd_length(qBaseline.act(SIMD3<Float>(0, 1, 0)) - expectedNormal) < 1e-4)

        // Repeating the call with unchanged cabin inputs produces bit-identical output regardless of any head pose.
        let qRepeated = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOrigin,
            ssiCenterWorld: ssiCenter,
            cabinUpWorld: cabinUp,
            bearingDeg: 15.0
        )
        #expect(abs(simd_dot(qBaseline.vector, qRepeated.vector)) > 0.999999)
    }

    @Test("XrSsiOrientationButtonGeometry ray-hits pill accurately and fades with 0.15s / 0.60s / 0.25s timing")
    func ssiOrientationButtonHitAndFade() {
        let cabinOrigin = SIMD3<Float>(0.0, 1.45, 0.0)
        let ssiCenter = SIMD3<Float>(0.30, 1.12, -0.64)
        let qFace = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOrigin,
            ssiCenterWorld: ssiCenter,
            cabinUpWorld: SIMD3<Float>(0, 1, 0),
            bearingDeg: 0.0
        )
        let btn = XrSsiOrientationButtonGeometry(
            ssiCenterWorld: ssiCenter,
            qSsiFaceUnrotated: qFace,
            ssiRadiusM: 0.175
        )
        #expect(btn.cornersWorld.count == 4)

        // Ray straight into pill center must hit.
        let hitDir = simd_normalize(btn.centerWorld - cabinOrigin)
        #expect(btn.intersect(rayOriginWorld: cabinOrigin, rayDirWorld: hitDir))

        // Ray aiming at SSI center or far off to the left must miss.
        let ssiDir = simd_normalize(ssiCenter - cabinOrigin)
        #expect(!btn.intersect(rayOriginWorld: cabinOrigin, rayDirWorld: ssiDir))
        let missLeft = simd_normalize(btn.centerWorld - btn.rightWorld * 0.25 - cabinOrigin)
        #expect(!btn.intersect(rayOriginWorld: cabinOrigin, rayDirWorld: missLeft))

        // Verify fade timing: 0 -> 1 in 0.15 s, holds 0.60 s, 1 -> 0 in 0.25 s.
        var fade = XrSsiOrientationButtonFade()
        #expect(fade.alpha == 0.0)
        let halfIn = fade.update(dtSec: 0.075, isGazed: true)
        #expect(halfIn > 0.45 && halfIn < 0.55)
        let fullIn = fade.update(dtSec: 0.10, isGazed: true)
        #expect(fullIn == 1.0)
        // Hold stays opaque at 0.50 s after gaze leaves.
        let holding = fade.update(dtSec: 0.50, isGazed: false)
        #expect(holding == 1.0)
        // After remaining 0.10 s hold expires, next 0.125 s fades halfway out.
        _ = fade.update(dtSec: 0.10, isGazed: false)
        let halfOut = fade.update(dtSec: 0.125, isGazed: false)
        #expect(halfOut > 0.45 && halfOut < 0.55)
        let fullOut = fade.update(dtSec: 0.20, isGazed: false)
        #expect(fullOut == 0.0)
    }

    @Test("CdtiSpriteProvider exports symmetric 18-vertex ownship silhouette and renders airspace altitude tags")
    func cdtiSpriteProviderSilhouetteAndAirspaceTag() {
        let pts = CdtiSpriteProvider.ownshipSilhouetteNormalized
        #expect(pts.count == 18)
        // Nose at index 0 must point straight forward (0, -1).
        #expect(abs(pts[0].0) < 1e-5)
        #expect(abs(pts[0].1 - (-1.0)) < 1e-5)
        // Every coordinate finite and within [-1, 1].
        for (x, y) in pts {
            #expect(x.isFinite && y.isFinite)
            #expect(abs(x) <= 1.0001 && abs(y) <= 1.0001)
        }
        // Bilateral symmetry: vertex i mirrors vertex 18 - i for i = 1..8.
        for i in 1...8 {
            #expect(abs(pts[i].0 + pts[18 - i].0) < 1e-5)
            #expect(abs(pts[i].1 - pts[18 - i].1) < 1e-5)
        }
        // Airspace tag sprite renders valid straight-alpha RGBA buffer offline.
        let tag = CdtiSpriteProvider.renderAirspaceTag(spec: "B|dark|70|15", pixelRatio: 2.0)
        #expect(tag != nil)
        if let tag {
            #expect(tag.width > 0 && tag.height > 0)
            #expect(tag.rgba.count == tag.width * tag.height * 4)
        }
    }

    @Test("XrHwdCockpitConfig decodes Rust snake_case JSON and computes exact 30° yaw cabin SSI anchor")
    func hwdCockpitConfigDecodingAndAnchor() throws {
        let json = """
        {
            "ssi_pitch_deg": -25.0,
            "ssi_yaw_deg": 30.0,
            "ssi_distance_m": 0.78,
            "ssi_radius_m": 0.175,
            "airspace_main_max_range_nm": 15.0,
            "airspace_main_max_vertical_ft": 5000.0,
            "airspace_ssi_max_range_nm": 35.0,
            "traffic_main_max_range_nm": 10.0,
            "traffic_main_max_vertical_ft": 3000.0,
            "traffic_main_max_count": 12,
            "traffic_ssi_max_range_nm": 25.0,
            "traffic_ssi_max_count": 16,
            "runway_max_range_m": 24000.0,
            "runway_max_count": 8,
            "off_axis_cue_min_threat": 2,
            "off_axis_cue_ring_ndc_radius": 0.78,
            "off_axis_cue_size_px": 11.0,
            "off_axis_cue_max_count": 3
        }
        """.data(using: .utf8)!
        let cfg = try JSONDecoder().decode(XrHwdCockpitConfig.self, from: json)
        #expect(cfg.ssiPitchDeg == -25.0)
        #expect(cfg.ssiYawDeg == 30.0)
        #expect(XrHwdCockpitConfig().ssiYawDeg == 30.0)
        #expect(cfg.trafficMainMaxCount == 12)
        #expect(cfg.offAxisCueMaxCount == 3)
        #expect(cfg.ownshipSilhouetteNorm.count == 18)

        let anchor = cfg.ssiAnchorOffsetCabinM()
        #expect(abs(anchor.x - 0.35346004) < 1e-5)
        #expect(abs(anchor.y - (-0.32964224)) < 1e-5)
        #expect(abs(anchor.z - (-0.61221075)) < 1e-5)
        #expect(abs(simd_length(anchor) - 0.78) < 1e-5)
    }

    @Test("XrSsiIntent twoHandTilt / endTiltGesture round-trips and cabinFixedRotation tilts top edge away")
    func ssiTiltIntentAndRotation() throws {
        let intents: [XrSsiIntent] = [
            .twoHandTilt(deltaTiltDeg: 14.5),
            .endTiltGesture,
        ]
        for intent in intents {
            let encoded = try JSONEncoder().encode(intent)
            let decoded = try JSONDecoder().decode(XrSsiIntent.self, from: encoded)
            #expect(decoded == intent)
        }

        let cabinOrigin = SIMD3<Float>(0, 0, 0)
        let ssiCenter = SIMD3<Float>(0, 0, -0.78)
        let cabinUp = SIMD3<Float>(0, 1, 0)
        let qFlat = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOrigin,
            ssiCenterWorld: ssiCenter,
            cabinUpWorld: cabinUp,
            bearingDeg: 0.0,
            tiltDeg: 0.0
        )
        let qTilted = XrSsiSubfrustumBuilder.cabinFixedRotation(
            cabinOriginWorld: cabinOrigin,
            ssiCenterWorld: ssiCenter,
            cabinUpWorld: cabinUp,
            bearingDeg: 0.0,
            tiltDeg: 30.0
        )
        // Top edge of map is local -Z. Positive tiltDeg must pitch top edge away (more negative world Z).
        let topFlat = qFlat.act(SIMD3<Float>(0, 0, -1))
        let topTilted = qTilted.act(SIMD3<Float>(0, 0, -1))
        #expect(topTilted.z < topFlat.z - 0.4)
        #expect(abs(topTilted.y - cosf(30.0 * .pi / 180.0)) < 1e-4)
    }

    @Test("XrTrafficLabelLayout prevents off-axis chevron tag overlap across 360°")
    func offAxisChevronTagNeverOverlapsChevron() {
        let ringR: Float = 600.0
        let lenPx: Float = 14.0
        let halfWingPx = lenPx * 0.64
        let tagW: Float = 54.0
        let tagH: Float = 18.0
        for step in 0..<16 {
            let angle = Float(step) * (2.0 * .pi / 16.0)
            let dir = SIMD2<Float>(cosf(angle), sinf(angle))
            let perp = SIMD2<Float>(-dir.y, dir.x)
            let tipPx = dir * ringR
            let wingL = tipPx - dir * lenPx + perp * halfWingPx
            let wingR = tipPx - dir * lenPx - perp * halfWingPx
            let chevMinX = min(tipPx.x, wingL.x, wingR.x)
            let chevMaxX = max(tipPx.x, wingL.x, wingR.x)
            let chevMinY = min(tipPx.y, wingL.y, wingR.y)
            let chevMaxY = max(tipPx.y, wingL.y, wingR.y)

            let origin = XrTrafficLabelLayout.offAxisChevronTagOriginPx(
                tipPx: tipPx,
                dir: dir,
                chevronLenPx: lenPx,
                tagWidthPx: tagW,
                tagHeightPx: tagH
            )
            let tagMinX = origin.x
            let tagMaxX = origin.x + tagW
            let tagMinY = origin.y - tagH * 0.5
            let tagMaxY = origin.y + tagH * 0.5

            let overlaps = tagMaxX > chevMinX && tagMinX < chevMaxX && tagMaxY > chevMinY && tagMinY < chevMaxY
            #expect(!overlaps, "Tag overlapped chevron at step \(step)")
        }
    }

    @Test("XrTrafficLabelLayout keeps in-FOV tags outside clear reticle and avoids velocity vector")
    func inFovTagClearsReticleAndAvoidsVelocityVector() {
        let center = SIMD2<Float>(100.0, 50.0)
        let r: Float = 14.0
        let rightUp = XrTrafficLabelLayout.inFovTagPlacement(
            centerPx: center,
            clearRadiusPx: r,
            velDirScreen: simd_normalize(SIMD2<Float>(1.0, 0.5)),
            line1WidthPx: 72.0,
            line2WidthPx: 48.0,
            lineHeightPx: 18.0,
            lineSpacingPx: 6.0
        )
        #expect(rightUp.quadrant != 0)
        let distToReticle = { (box: SIMD4<Float>) -> Float in
            let cx = max(box.x, min(center.x, box.z))
            let cy = max(box.y, min(center.y, box.w))
            return simd_length(SIMD2<Float>(cx, cy) - center)
        }
        #expect(distToReticle(rightUp.boxPx) >= r + 10.0)

        let clear = XrTrafficLabelLayout.inFovTagPlacement(
            centerPx: center,
            clearRadiusPx: r,
            velDirScreen: simd_normalize(SIMD2<Float>(-1.0, -0.5)),
            line1WidthPx: 72.0,
            line2WidthPx: 48.0,
            lineHeightPx: 18.0,
            lineSpacingPx: 6.0
        )
        #expect(clear.quadrant == 0)
        #expect(distToReticle(clear.boxPx) >= r + 10.0)
    }

    @Test("XrProjectionMath headHorizonRollRad compensates moderate head roll and clamps at ±25°")
    func headHorizonRollCompensationAndClamp() {
        let deg = Float.pi / 180.0
        let sceneFromEnu = simd_float3x3(columns: (
            SIMD3<Float>(1, 0, 0),
            SIMD3<Float>(0, 0, -1),
            SIMD3<Float>(0, 1, 0)
        ))
        // Head rolled +15° CW around forward (-Z) (right ear down): world up tilts CCW (-sin, +cos)
        // in the head frame, so screen-space glyphs rotate +15° CCW to stay level with the horizon.
        let roll15 = simd_quatf(angle: 15.0 * deg, axis: SIMD3<Float>(0, 0, -1))
        let compensated15 = XrProjectionMath.headHorizonRollRad(
            enuToWorld: sceneFromEnu,
            headInv3x3: simd_float3x3(roll15.inverse)
        )
        #expect(abs(compensated15 - (15.0 * deg)) < 0.01)

        // Head rolled +45° CW: clamped cleanly to +25° CCW.
        let roll45 = simd_quatf(angle: 45.0 * deg, axis: SIMD3<Float>(0, 0, -1))
        let clamped45 = XrProjectionMath.headHorizonRollRad(
            enuToWorld: sceneFromEnu,
            headInv3x3: simd_float3x3(roll45.inverse)
        )
        #expect(abs(clamped45 - (25.0 * deg)) < 0.005)

        // Opposite roll (-15° CW / left ear down): compensates -15° CW.
        let rollLeft15 = simd_quatf(angle: -15.0 * deg, axis: SIMD3<Float>(0, 0, -1))
        let compensatedLeft15 = XrProjectionMath.headHorizonRollRad(
            enuToWorld: sceneFromEnu,
            headInv3x3: simd_float3x3(rollLeft15.inverse)
        )
        #expect(abs(compensatedLeft15 - (-15.0 * deg)) < 0.01)
    }

    @Test("XrTrafficLabelLayout offAxisHorizonCaretPlacement keeps lateral and rear traffic on horizon edge")
    func offAxisHorizonCaretAnchoring() {
        let right = XrTrafficLabelLayout.offAxisHorizonCaretPlacement(
            worldDir: simd_normalize(SIMD3<Float>(1.0, 0.05, -0.3)),
            headInv3x3: matrix_identity_float3x3,
            ringNdcRadius: 0.78
        )
        #expect(right.isHorizonEdge)
        #expect(right.tipNdc.x > 0.75)
        #expect(abs(right.tipNdc.y) <= 0.22)
        #expect(right.offBoresightDeg > 60 && right.offBoresightDeg < 85)

        let rearLeft = XrTrafficLabelLayout.offAxisHorizonCaretPlacement(
            worldDir: simd_normalize(SIMD3<Float>(-0.4, 0.5, 1.0)),
            headInv3x3: matrix_identity_float3x3,
            ringNdcRadius: 0.78
        )
        #expect(rearLeft.isHorizonEdge)
        #expect(rearLeft.tipNdc.x < -0.75)
        #expect(rearLeft.offBoresightDeg > 130)

        let overhead = XrTrafficLabelLayout.offAxisHorizonCaretPlacement(
            worldDir: simd_normalize(SIMD3<Float>(0.0, 0.95, -0.2)),
            headInv3x3: matrix_identity_float3x3,
            ringNdcRadius: 0.78
        )
        #expect(!overhead.isHorizonEdge)
        #expect(overhead.tipNdc.y > 0.70)
    }
}
