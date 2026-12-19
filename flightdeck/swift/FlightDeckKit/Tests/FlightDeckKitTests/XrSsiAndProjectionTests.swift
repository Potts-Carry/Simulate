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
}
