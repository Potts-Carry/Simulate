import FlightDeckKit
import SwiftUI

/// The flight seen from the side: terrain, airspace, weather and the planned path.
struct PadPlanProfileTab: View {
    @Bindable var controller: FlightDeckController
    let slot: PlanSlotId
    let onFocusFix: (VerticalProfileFixPoint, [VerticalProfileFixPoint]) -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                if let evaluation = controller.planEvaluation(for: slot) {
                    PadPlanProfileSection(evaluation: evaluation, terrain: controller.planning.terrain[slot] ?? [])
                    PadPlanCruiseSection(controller: controller, slot: slot)
                    PadPlanAirspaceSection(profile: evaluation.profile)
                } else {
                    PadSection {
                        PadPlaceholder(
                            kind: .empty, title: "No route yet",
                            message: "The profile appears here when the route has a departure and a destination."
                        )
                    }
                }
                if slot == .active { approach }
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
        }
    }

    @ViewBuilder
    private var approach: some View {
        let snapshot = controller.activeApproachProcedure == nil
            ? nil : controller.buildVerticalProfileSnapshot(ownship: controller.latestFrame?.ownship, slot: slot)
        PadSection(snapshot == nil ? nil : "Approach") {
            if let snapshot {
                Picker("Descent", selection: $controller.approachGuidanceMode) {
                    Text("Glidepath").tag(ApproachVerticalGuidanceMode.precisionGlideslope)
                    Text("Step down").tag(ApproachVerticalGuidanceMode.nonPrecisionStepdown)
                }
                .pickerStyle(.segmented)
                .padRow()
                PadPlanApproachChart(snapshot: snapshot).padding(.horizontal, PadStyle.Space.large)
                ForEach(snapshot.fixes) { fix in
                    Button {
                        controller.highlightedProfileWaypointIdent = fix.ident
                        onFocusFix(fix, snapshot.fixes)
                    } label: {
                        PadValueRow(label: fix.ident, value: fix.constraintLabel, opens: true)
                    }
                    .buttonStyle(.plain)
                    .accessibilityHint("Shows the fix on the map")
                    PadDivider()
                }
            }
            Toggle("Show the path in 3D on the map", isOn: $controller.show3dApproachCorridor)
                .font(.padBody)
                .padRow()
        }
    }
}

/// The chart with a line of values for the point under the finger.
struct PadPlanProfileSection: View {
    let evaluation: PlanEvaluation
    let terrain: [PlanTerrainSample]
    @State private var touchedNm: Double?
    @State private var showsWind = true

    var body: some View {
        PadSection("Side view", note: note) {
            PadPlanProfileReadout(evaluation: evaluation, terrain: terrain, distanceNm: touchedNm)
            PadPlanProfileChart(
                evaluation: evaluation, terrain: terrain, showsWind: showsWind, touchedNm: $touchedNm
            )
            .frame(height: 300)
            .padding(.horizontal, PadStyle.Space.medium)
            .padding(.bottom, PadStyle.Space.medium)
        } accessory: {
            Toggle("Wind", isOn: $showsWind).toggleStyle(.button).buttonStyle(.bordered).font(.padDetail)
        }
    }

    private var note: String {
        let terrainNote = terrain.isEmpty ? "Terrain has not been loaded. " : ""
        return terrainNote + "Wind symbols have north at the top. Drag along the chart to read values."
    }
}

/// Values at one point of the route, or the highlights of the whole flight.
private struct PadPlanProfileReadout: View {
    let evaluation: PlanEvaluation
    let terrain: [PlanTerrainSample]
    let distanceNm: Double?

    var body: some View {
        PadMetricGrid {
            ForEach(metrics, id: \.0) { name, value in PadMetric(label: name, value: value) }
        }
        .padding(PadStyle.Space.large)
    }

    private var metrics: [(String, String)] {
        let track = evaluation.profile.track
        guard let distanceNm, let altitude = PadProfileMath.altitude(track, at: distanceNm) else {
            let highest = terrain.map(\.elevationFt).max()
            return [
                ("Top altitude", PadFormat.nearest(100, evaluation.log.topAltitudeFt)),
                ("Highest terrain", highest.map { PadFormat.nearest(10, $0) } ?? "–"),
                ("Least clearance", evaluation.profile.leastClearance.map { PadFormat.nearest(100, $0.clearanceFt) } ?? "–"),
                ("Freezing level", freezing),
            ]
        }
        let ground = PadProfileMath.elevation(terrain, at: distanceNm)
        let air = evaluation.profile.air.min {
            Self.gap($0, distanceNm, altitude) < Self.gap($1, distanceNm, altitude)
        }
        return [
            ("From departure", String(format: "%.0f NM", distanceNm)),
            ("Altitude", PadFormat.nearest(100, altitude)),
            ("Above ground", ground.map { PadFormat.nearest(100, altitude - $0) } ?? "–"),
            ("Wind, true", air.map {
                "\(PadFormat.course($0.fromTrueDeg)) \(String(format: "%.0f kt", $0.speedKt))"
            } ?? "–"),
        ]
    }

    private var freezing: String {
        evaluation.profile.freezingLevel.map(\.altitudeFt).min()
            .map { $0 < 100 ? "Surface" : PadFormat.nearest(100, $0) } ?? "–"
    }

    private static func gap(_ air: PlanProfile.Air, _ distanceNm: Double, _ altitudeFt: Double) -> Double {
        abs(air.distanceNm - distanceNm) / 10 + abs(air.altitudeFt - altitudeFt) / 1_000
    }
}

/// Airspace the path goes through or passes over, in the order it is met.
private struct PadPlanAirspaceSection: View {
    let profile: PlanProfile
    private var airspaces: [PlanProfile.Airspace] { profile.airspaces }

    private func detail(_ airspace: PlanProfile.Airspace) -> String {
        let kind = PadAirspaceWords.kind(classCode: airspace.classCode, localType: airspace.localType)
        let named = airspace.name.localizedCaseInsensitiveContains(kind)
        let hours = PadAirspaceWords.isContinuous(airspace.hours) ? "" : airspace.hours
        let altitudes = named ? airspace.altitudeSummary : PadAirspaceWords.continued(airspace.altitudeSummary)
        let parts = [named ? "" : kind, altitudes, airspace.agency, hours]
        return parts.filter { !$0.isEmpty }.joined(separator: ", ")
    }

    var body: some View {
        PadSection("Airspace along the route") {
            ForEach(airspaces) { airspace in
                if airspace.id != airspaces.first?.id { PadDivider() }
                PadValueRow(
                    label: airspace.name, value: String(format: "%.0f to %.0f NM", airspace.startNm, airspace.endNm),
                    detail: detail(airspace)
                )
            }
            if !profile.airspaceCharted {
                if !airspaces.isEmpty { PadDivider() }
                PadPlaceholder(
                    kind: .failed, title: "Airspace data is not installed",
                    message: "Class B, C and D and special use airspace are missing here. Flight restrictions are shown."
                )
            } else if airspaces.isEmpty {
                PadPlaceholder(kind: .empty, title: "None on this route")
            }
        }
    }
}

enum PadProfileMath {
    static func altitude(_ track: [PlanProfile.TrackPoint], at distanceNm: Double) -> Double? {
        interpolate(track.map { ($0.distanceNm, $0.altitudeFt) }, at: distanceNm)
    }

    static func elevation(_ terrain: [PlanTerrainSample], at distanceNm: Double) -> Double? {
        interpolate(terrain.map { ($0.distanceNm, $0.elevationFt) }, at: distanceNm)
    }

    /// Value between the two nearest points, or the end value just outside them.
    static func interpolate(_ points: [(x: Double, y: Double)], at x: Double) -> Double? {
        guard let after = points.firstIndex(where: { $0.x >= x }) else { return points.last?.y }
        guard after > 0 else { return points[after].y }
        let (low, high) = (points[after - 1], points[after])
        guard high.x > low.x else { return high.y }
        return low.y + (high.y - low.y) * (x - low.x) / (high.x - low.x)
    }

    /// Round step that gives about four grid lines.
    static func step(for span: Double) -> Double {
        [100, 200, 500, 1_000, 2_000, 5_000, 10_000].first { span / $0 <= 5 } ?? 20_000
    }
}
