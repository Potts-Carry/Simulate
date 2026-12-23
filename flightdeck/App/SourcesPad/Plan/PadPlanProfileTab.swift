import FlightDeckKit
import SwiftUI

/// The flight seen from the side: terrain, airspace, weather and the planned path.
struct PadPlanProfileTab: View {
    @Bindable var controller: FlightDeckController
    let slot: PlanSlotId
    let onShowAirspace: (InspectedAirspace) -> Void
    let onFocusFix: (VerticalProfileFixPoint, [VerticalProfileFixPoint]) -> Void
    @State private var inspected: InspectedAirspace?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                if let evaluation = controller.planEvaluation(for: slot) {
                    PadPlanProfileSection(
                        evaluation: evaluation, terrain: controller.planning.terrain[slot] ?? [],
                        corridorWidthNm: $controller.planCorridorWidthNm, onOpen: inspect
                    )
                    PadPlanCruiseSection(controller: controller, slot: slot)
                    PadPlanAirspaceSection(profile: evaluation.profile, onOpen: inspect)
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
        .sheet(item: $inspected) { airspace in
            PadAirspaceDetailSheet(airspace: airspace) {
                inspected = nil
                onShowAirspace($0)
            }
            .presentationDragIndicator(.visible)
        }
    }

    /// Looks the sector up as a touch on the map does, which adds its notes and frequencies.
    private func inspect(_ airspace: PlanProfile.Airspace, _ shelf: PlanProfile.Airspace.Shelf) {
        inspected = controller.airspacesAtPoint(latitudeDeg: shelf.latitudeDeg, longitudeDeg: shelf.longitudeDeg)
            .first { $0.airspaceKey == airspace.airspaceKey }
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

/// The chart with the values and the airspace at the point the pilot touched.
struct PadPlanProfileSection: View {
    let evaluation: PlanEvaluation
    let terrain: [PlanTerrainSample]
    @Binding var corridorWidthNm: Double
    let onOpen: (PlanProfile.Airspace, PlanProfile.Airspace.Shelf) -> Void
    @State private var touchedNm: Double?
    @State private var picked: PadProfilePick?
    @State private var showsWind = true

    var body: some View {
        PadSection("Side view", note: note) {
            PadPlanProfileReadout(evaluation: evaluation, terrain: terrain, distanceNm: touchedNm)
            PadPlanProfileChart(
                evaluation: evaluation, terrain: terrain, showsWind: showsWind, touchedNm: $touchedNm, picked: $picked
            )
            .frame(height: 300)
            .padding(.horizontal, PadStyle.Space.medium)
            .padding(.bottom, PadStyle.Space.medium)
            if let picked {
                PadProfilePickRows(
                    airspaces: picked.airspaces(in: evaluation.profile), hazards: picked.hazards(in: evaluation.profile),
                    onOpen: onOpen
                )
            }
            PadMenuRow(
                label: "Corridor width",
                detail: String(format: "Terrain, airspace and weather within %.0f NM of the path", corridorWidthNm / 2),
                selection: $corridorWidthNm
            ) {
                ForEach(PlanCorridor.widthsNm, id: \.self) { Text(String(format: "%.0f NM", $0)).tag($0) }
            }
        } accessory: {
            Toggle("Wind", isOn: $showsWind).toggleStyle(.button).buttonStyle(.bordered).font(.padDetail)
        }
        .onChange(of: corridorWidthNm) { endReading() }
        .onChange(of: evaluation.log.distanceNm) { endReading() }
    }

    private func endReading() {
        picked = nil
        touchedNm = nil
    }

    private var note: String {
        let terrainNote = terrain.isEmpty
            ? "Terrain has not been loaded."
            : "Dark ground is under the path, light ground is the highest in the corridor. Towers are not shown."
        return terrainNote + " Altitudes are MSL. Prohibited areas and flight restrictions show up to 10 NM away. "
            + "Tap or drag to read values. Wind symbols have north at the top."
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
            let highest = terrain.map(\.corridorFt).max()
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
