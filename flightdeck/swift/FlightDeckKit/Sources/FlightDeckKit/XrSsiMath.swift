import Foundation
import simd

/// Pure geometric raycast helpers for the floating 3D SSI globe/slice and M3 VR Planning surface.
public enum XrSsiMath {
    /// WGS-84 semi-major axis (`metres`).
    public static let wgs84SemiMajorM: Double = 6_378_137.0
    /// WGS-84 flattening factor (`1 / 298.257223563`).
    public static let wgs84Flattening: Double = 1.0 / 298.257_223_563
    /// WGS-84 semi-minor axis (`metres`).
    public static let wgs84SemiMinorM: Double = wgs84SemiMajorM * (1.0 - wgs84Flattening)
    /// Default locked physical diameter (`0.35 m`, radius `0.175 m`) of the floating SSI sphere.
    public static let defaultSsiRadiusM: Float = 0.175

    /// Intersects a ray (`rayOrigin + t * rayDir`, `t >= 0`) with the floating SSI sphere.
    ///
    /// Returns the nearest forward hit distance `t` in metres, or `nil` on miss / invalid input.
    public static func rayIntersectSsiSphere(
        rayOrigin: SIMD3<Float>,
        rayDir: SIMD3<Float>,
        center: SIMD3<Float>,
        radius: Float = defaultSsiRadiusM
    ) -> Float? {
        guard radius.isFinite, radius > 0.0 else { return nil }
        let dirLen = simd_length(rayDir)
        guard dirLen.isFinite, dirLen > 1e-6 else { return nil }
        let d = rayDir / dirLen
        let oc = rayOrigin - center
        let b = simd_dot(oc, d)
        let c = simd_dot(oc, oc) - radius * radius
        let disc = b * b - c
        guard disc >= 0.0 else { return nil }
        let sqrtDisc = sqrt(disc)
        let tNear = -b - sqrtDisc
        if tNear >= 0.0 {
            return tNear
        }
        let tFar = -b + sqrtDisc
        return tFar >= 0.0 ? tFar : nil
    }

    /// Intersects a ray in Earth-centered, Earth-fixed (`ECEF`, metres) space with the WGS-84
    /// reference ellipsoid (`a = 6,378,137 m`, `b = 6,356,752.314 m`).
    ///
    /// Returns geodetic `(latDeg, lonDeg)` of the nearest forward surface hit, or `nil` on miss.
    public static func rayIntersectWgs84Ellipsoid(
        rayOriginEcef: SIMD3<Double>,
        rayDirEcef: SIMD3<Double>
    ) -> (latDeg: Double, lonDeg: Double)? {
        let dirLen = simd_length(rayDirEcef)
        guard dirLen.isFinite, dirLen > 1e-9 else { return nil }
        let d = rayDirEcef / dirLen
        let invA2 = 1.0 / (wgs84SemiMajorM * wgs84SemiMajorM)
        let invB2 = 1.0 / (wgs84SemiMinorM * wgs84SemiMinorM)
        let scale = SIMD3<Double>(invA2, invA2, invB2)

        let qa = simd_dot(d * scale, d)
        let qb = 2.0 * simd_dot(rayOriginEcef * scale, d)
        let qc = simd_dot(rayOriginEcef * scale, rayOriginEcef) - 1.0
        guard qa > 0.0 else { return nil }
        let disc = qb * qb - 4.0 * qa * qc
        guard disc >= 0.0 else { return nil }

        let sqrtDisc = sqrt(disc)
        let t0 = (-qb - sqrtDisc) / (2.0 * qa)
        let t1 = (-qb + sqrtDisc) / (2.0 * qa)
        let tHit: Double
        if t0 >= 0.0 {
            tHit = t0
        } else if t1 >= 0.0 {
            tHit = t1
        } else {
            return nil
        }

        let p = rayOriginEcef + d * tHit
        return ecefToGeodeticLatLon(p)
    }

    /// Converts geodetic `(latDeg, lonDeg, heightM)` on WGS-84 to ECEF metres (useful for raycast tests).
    public static func geodeticToEcef(
        latDeg: Double,
        lonDeg: Double,
        heightM: Double = 0.0
    ) -> SIMD3<Double> {
        let degToRad = Double.pi / 180.0
        let lat = latDeg * degToRad
        let lon = lonDeg * degToRad
        let sinLat = sin(lat)
        let cosLat = cos(lat)
        let sinLon = sin(lon)
        let cosLon = cos(lon)
        let e2 = wgs84Flattening * (2.0 - wgs84Flattening)
        let n = wgs84SemiMajorM / sqrt(1.0 - e2 * sinLat * sinLat)
        return SIMD3<Double>(
            (n + heightM) * cosLat * cosLon,
            (n + heightM) * cosLat * sinLon,
            (n * (1.0 - e2) + heightM) * sinLat
        )
    }

    /// Converts an ECEF point (`metres`) to geodetic `(latDeg, lonDeg)` via Bowring's formula.
    public static func ecefToGeodeticLatLon(_ p: SIMD3<Double>) -> (latDeg: Double, lonDeg: Double) {
        let lonRad = atan2(p.y, p.x)
        let rho = hypot(p.x, p.y)
        let a = wgs84SemiMajorM
        let b = wgs84SemiMinorM
        let e2 = wgs84Flattening * (2.0 - wgs84Flattening)
        let ep2 = (a * a - b * b) / (b * b)
        let theta = atan2(p.z * a, rho * b)
        let sinT = sin(theta)
        let cosT = cos(theta)
        let latRad = atan2(
            p.z + ep2 * b * sinT * sinT * sinT,
            rho - e2 * a * cosT * cosT * cosT
        )
        let radToDeg = 180.0 / Double.pi
        return (latRad * radToDeg, lonRad * radToDeg)
    }
}
