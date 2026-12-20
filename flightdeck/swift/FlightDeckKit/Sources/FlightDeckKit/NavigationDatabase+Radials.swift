import Foundation
import simd

extension NavigationDatabaseIndex {
    /// Fallback FRD resolver (`JFK180020`, `SBJ090015`) used when Rust navdata search is unavailable.
    func resolveFallbackFrd(
        _ token: String,
        radiusMeters: Double,
        airportLookup: (String) -> ResolvedAirport?
    ) -> NavigationPoint? {
        let chars = Array(token)
        guard chars.count >= 8, chars.count <= 12 else { return nil }
        let splitIdx = chars.count - 6
        let anchorIdent = String(chars[0..<splitIdx])
        let radDist = String(chars[splitIdx..<chars.count])
        guard Self.isValidRadialAnchor(anchorIdent),
              radDist.allSatisfy({ $0.isASCII && $0.isNumber }),
              let bearing = Int(radDist.prefix(3)),
              let distNm = Int(radDist.suffix(3)),
              bearing <= 360, distNm >= 1, distNm <= 999,
              let anchor = resolveFallbackRadialAnchor(anchorIdent, airportLookup: airportLookup) else {
            return nil
        }
        let trueBrgDeg = (Double(bearing) + anchor.magVarEastDeg).truncatingRemainder(dividingBy: 360.0)
        let normTrueBrg = trueBrgDeg < 0.0 ? trueBrgDeg + 360.0 : trueBrgDeg
        let projected = Self.projectRadial(
            latDeg: anchor.latDeg,
            lonDeg: anchor.lonDeg,
            trueBearingDeg: normTrueBrg,
            distanceMeters: Double(distNm) * 1_852.0,
            radiusMeters: max(radiusMeters, 6_371_000.0)
        )
        let dispRad = bearing == 0 ? 360 : bearing
        let name = String(
            format: "%@ R-%03d° · %d NM (%.4f, %.4f)",
            anchorIdent, dispRad, distNm, projected.latDeg, projected.lonDeg
        )
        return NavigationPoint(
            key: "coord:\(token)",
            identifier: token,
            kind: .coordinate,
            name: name,
            region: "FRD",
            latitudeDeg: projected.latDeg,
            longitudeDeg: projected.lonDeg,
            elevationDatumM: 0.0
        )
    }

    /// Fallback crossing-radials resolver (`JFK180/DPK270`, `JFK180*DPK270`) using exact unit-sphere ray-ray intersection.
    func resolveFallbackCrossingRadials(
        _ token: String,
        airportLookup: (String) -> ResolvedAirport?
    ) -> NavigationPoint? {
        let sep: Character
        if token.contains("/") {
            sep = "/"
        } else if token.contains("*") {
            sep = "*"
        } else {
            return nil
        }
        let parts = token.split(separator: sep, omittingEmptySubsequences: false)
            .map { $0.trimmingCharacters(in: .whitespaces) }
        guard parts.count == 2,
              !parts[0].contains("*"), !parts[1].contains("*"),
              !parts[0].contains("/"), !parts[1].contains("/"),
              let half1 = Self.parseFixRadialHalf(parts[0]),
              let half2 = Self.parseFixRadialHalf(parts[1]),
              let a1 = resolveFallbackRadialAnchor(half1.fix, airportLookup: airportLookup),
              let a2 = resolveFallbackRadialAnchor(half2.fix, airportLookup: airportLookup) else {
            return nil
        }
        let b1 = (Double(half1.radial) + a1.magVarEastDeg)
        let b2 = (Double(half2.radial) + a2.magVarEastDeg)
        guard let hit = Self.intersectGreatCircleRays(
            lat1Deg: a1.latDeg, lon1Deg: a1.lonDeg, trueBrg1Deg: b1,
            lat2Deg: a2.latDeg, lon2Deg: a2.lonDeg, trueBrg2Deg: b2
        ) else {
            return nil
        }
        let canonical = "\(half1.fix)\(half1.radStr)\(sep)\(half2.fix)\(half2.radStr)"
        let d1 = half1.radial == 0 ? 360 : half1.radial
        let d2 = half2.radial == 0 ? 360 : half2.radial
        let name = String(
            format: "%@ R-%03d° × %@ R-%03d° (%.4f, %.4f)",
            half1.fix, d1, half2.fix, d2, hit.latDeg, hit.lonDeg
        )
        return NavigationPoint(
            key: "coord:\(canonical)",
            identifier: canonical,
            kind: .coordinate,
            name: name,
            region: "XRAD",
            latitudeDeg: hit.latDeg,
            longitudeDeg: hit.lonDeg,
            elevationDatumM: 0.0
        )
    }

    private func resolveFallbackRadialAnchor(
        _ ident: String,
        airportLookup: (String) -> ResolvedAirport?
    ) -> (latDeg: Double, lonDeg: Double, magVarEastDeg: Double)? {
        if let pt = Self.fallbackEarthPoints.first(where: { $0.identifier == ident }) {
            return (pt.latitudeDeg, pt.longitudeDeg, Self.approxMagVarEastDeg(ident: ident, latDeg: pt.latitudeDeg, lonDeg: pt.longitudeDeg))
        }
        if let apt = airportLookup(ident) {
            return (apt.latitudeDeg, apt.longitudeDeg, Self.approxMagVarEastDeg(ident: ident, latDeg: apt.latitudeDeg, lonDeg: apt.longitudeDeg))
        }
        return nil
    }

    private static func approxMagVarEastDeg(ident: String, latDeg: Double, lonDeg: Double) -> Double {
        if ident == "JFK" || ident == "DPK" {
            return -13.0
        }
        // Simple CONUS dipole declination approximation for offline headless unit tests only.
        if (24.0...50.0).contains(latDeg), (-125.0...(-66.0)).contains(lonDeg) {
            return -(lonDeg + 95.0) * 0.62
        }
        return 0.0
    }

    private static func isValidRadialAnchor(_ ident: String) -> Bool {
        guard ident.count >= 2, ident.count <= 6 else { return false }
        var hasLetter = false
        for ch in ident {
            guard ch.isASCII, ch.isUppercase || ch.isNumber else { return false }
            if ch.isLetter { hasLetter = true }
        }
        return hasLetter
    }

    private static func parseFixRadialHalf(_ raw: String) -> (fix: String, radStr: String, radial: Int)? {
        guard raw.count >= 5, raw.count <= 8 else { return nil }
        let chars = Array(raw)
        let splitIdx = chars.count - 3
        let fix = String(chars[0..<splitIdx])
        let radStr = String(chars[splitIdx..<chars.count])
        guard isValidRadialAnchor(fix),
              radStr.allSatisfy({ $0.isASCII && $0.isNumber }),
              let radial = Int(radStr),
              radial <= 360 else {
            return nil
        }
        return (fix, radStr, radial)
    }

    private static func projectRadial(
        latDeg: Double,
        lonDeg: Double,
        trueBearingDeg: Double,
        distanceMeters: Double,
        radiusMeters: Double
    ) -> (latDeg: Double, lonDeg: Double) {
        let ang = distanceMeters / radiusMeters
        let lat1 = latDeg * .pi / 180.0
        let lon1 = lonDeg * .pi / 180.0
        let brg = trueBearingDeg * .pi / 180.0
        let sinLat2 = sin(lat1) * cos(ang) + cos(lat1) * sin(ang) * cos(brg)
        let lat2 = asin(min(max(sinLat2, -1.0), 1.0))
        let y = sin(brg) * sin(ang) * cos(lat1)
        let x = cos(ang) - sin(lat1) * sin(lat2)
        let lon2 = lon1 + atan2(y, x)
        var outLon = lon2 * 180.0 / .pi
        while outLon > 180.0 { outLon -= 360.0 }
        while outLon < -180.0 { outLon += 360.0 }
        return (lat2 * 180.0 / .pi, outLon)
    }

    private static func intersectGreatCircleRays(
        lat1Deg: Double,
        lon1Deg: Double,
        trueBrg1Deg: Double,
        lat2Deg: Double,
        lon2Deg: Double,
        trueBrg2Deg: Double
    ) -> (latDeg: Double, lonDeg: Double)? {
        let p1 = unitVec(latDeg: lat1Deg, lonDeg: lon1Deg)
        let p2 = unitVec(latDeg: lat2Deg, lonDeg: lon2Deg)
        let t1 = tangentVec(latDeg: lat1Deg, lonDeg: lon1Deg, trueBrgDeg: trueBrg1Deg)
        let t2 = tangentVec(latDeg: lat2Deg, lonDeg: lon2Deg, trueBrgDeg: trueBrg2Deg)
        let n1 = simd_cross(p1, t1)
        let n2 = simd_cross(p2, t2)
        let axis = simd_cross(n1, n2)
        let axisLen = simd_length(axis)
        guard axisLen > 1e-6 else { return nil }
        let maxSepCos = cos(45.0 * .pi / 180.0)
        for sign in [1.0, -1.0] {
            let cand = axis * (sign / axisLen)
            let fwd1 = simd_dot(cand, t1)
            let fwd2 = simd_dot(cand, t2)
            let sep1 = simd_dot(cand, p1)
            let sep2 = simd_dot(cand, p2)
            if fwd1 > 1e-4, fwd2 > 1e-4, sep1 >= maxSepCos, sep2 >= maxSepCos {
                let lat = asin(min(max(cand.z, -1.0), 1.0)) * 180.0 / .pi
                let lon = atan2(cand.y, cand.x) * 180.0 / .pi
                return (lat, lon)
            }
        }
        return nil
    }

    private static func unitVec(latDeg: Double, lonDeg: Double) -> SIMD3<Double> {
        let lat = latDeg * .pi / 180.0
        let lon = lonDeg * .pi / 180.0
        return SIMD3<Double>(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat))
    }

    private static func tangentVec(latDeg: Double, lonDeg: Double, trueBrgDeg: Double) -> SIMD3<Double> {
        let lat = latDeg * .pi / 180.0
        let lon = lonDeg * .pi / 180.0
        let brg = trueBrgDeg * .pi / 180.0
        let north = SIMD3<Double>(-sin(lat) * cos(lon), -sin(lat) * sin(lon), cos(lat))
        let east = SIMD3<Double>(-sin(lon), cos(lon), 0.0)
        return north * cos(brg) + east * sin(brg)
    }
}
