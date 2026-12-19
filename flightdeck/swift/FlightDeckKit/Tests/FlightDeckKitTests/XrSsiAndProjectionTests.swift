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

    @Test("XrSsiMath intersects WGS-84 ellipsoid cleanly from orbital/airborne rays")
    func wgs84EllipsoidRaycastRoundTrip() {
        let targetLat = 40.6925
        let targetLon = -74.1687
        let surface = XrSsiMath.geodeticToEcef(latDeg: targetLat, lonDeg: targetLon, heightM: 0.0)
        let origin = XrSsiMath.geodeticToEcef(latDeg: targetLat, lonDeg: targetLon, heightM: 12_000.0)
        let nadirDir = simd_normalize(surface - origin)

        let hit = XrSsiMath.rayIntersectWgs84Ellipsoid(rayOriginEcef: origin, rayDirEcef: nadirDir)
        #expect(hit != nil)
        if let h = hit {
            #expect(abs(h.latDeg - targetLat) < 1e-4)
            #expect(abs(h.lonDeg - targetLon) < 1e-4)
        }

        // Ray pointing straight up into space must miss.
        #expect(XrSsiMath.rayIntersectWgs84Ellipsoid(rayOriginEcef: origin, rayDirEcef: -nadirDir) == nil)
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
}
