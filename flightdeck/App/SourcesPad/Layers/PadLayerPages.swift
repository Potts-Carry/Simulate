import FlightDeckKit
import SwiftUI

/// Airports, navaids, fixes and airways.
struct PadAeronauticalLayerPage: View {
    let controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration

    var body: some View {
        // What the chart style does by itself, for every setting the pilot has not touched.
        let style = FlightDeckAeroStyleLayers.resolveStyleConfig(
            preset: layers.resolvedStylePreset(briefingReportActive: false), overrides: layers.styleOverrides
        ).navdata
        PadSection {
            PadSwitchRow(label: "Airports", isOn: $layers.showAirportSymbols)
            PadDivider()
            PadSwitchRow(label: "VORs and NDBs", isOn: $layers.showNavaidSymbols)
            PadDivider()
            PadSwitchRow(label: "Fixes", detail: "When zoomed in", isOn: $layers.showWaypointSymbols)
            PadDivider()
            PadSwitchRow(label: "VFR waypoints", isOn: Binding {
                layers.styleOverrides.showVfrWaypoints ?? style.showVfrWaypoints
            } set: { layers.styleOverrides.showVfrWaypoints = $0 })
            PadDivider()
            PadMenuRow(label: "Airways", selection: $layers.airwaysMode) {
                ForEach(PadAirwaysMode.allCases) { Text($0.words).tag($0) }
            }
        }
        PadSection("Airports shown") {
            PadSwitchRow(label: "Private fields and heliports", isOn: Binding {
                !(layers.styleOverrides.hidePrivateAndHeliports ?? style.hidePrivateAndHeliports)
            } set: { layers.styleOverrides.hidePrivateAndHeliports = !$0 })
            PadDivider()
            PadMenuRow(label: "Runway at least", selection: $layers.styleOverrides.minAirportRunwayFt) {
                Text("Automatic").tag(UInt32?.none)
                Text("Any length").tag(UInt32?.some(0))
                Text(PadFormat.feet(3_000)).tag(UInt32?.some(3_000))
                Text(PadFormat.feet(5_000)).tag(UInt32?.some(5_000))
            }
        }
        PadSection("Symbols") {
            PadMenuRow(label: "Size", selection: $layers.symbolScalePreset) {
                ForEach(PadSymbolScalePreset.allCases) { Text($0.words).tag($0) }
            }
            PadDivider()
            PadMenuRow(label: "Style", selection: $layers.stylePresetOverride) {
                Text("Same as the chart").tag(MapStylePreset?.none)
                ForEach(MapStylePreset.allCases, id: \.self) { Text($0.words).tag(MapStylePreset?.some($0)) }
            }
            if layers.stylePresetOverride != nil || !layers.styleOverrides.isEmpty {
                PadDivider()
                Button("Reset to the chart's own style") {
                    layers.stylePresetOverride = nil
                    layers.styleOverrides = MapStyleOverridesModel()
                }
                .font(.padBody)
                .foregroundStyle(PadTheme.accent)
                .padRow()
            }
        }
    }
}

struct PadAirspaceLayerPage: View {
    @Binding var layers: PadLayerConfiguration

    var body: some View {
        let style = FlightDeckAeroStyleLayers.resolveStyleConfig(
            preset: layers.resolvedStylePreset(briefingReportActive: false), overrides: layers.styleOverrides
        ).airspace
        PadSection {
            PadMenuRow(label: "Emphasis", selection: $layers.airspacePolicy) {
                ForEach(AirspacePortrayalPolicy.allCases) { Text($0.words).tag($0) }
            }
            PadDivider()
            PadSwitchRow(label: "Floors and ceilings", detail: "Written on class B, C and D", isOn: Binding {
                layers.styleOverrides.showControlledAirspaceLabels ?? style.showControlledAltitudeLabels
            } set: { layers.styleOverrides.showControlledAirspaceLabels = $0 })
        }
        PadSection("Also show") {
            PadSwitchRow(label: "Prohibited, restricted, warning", isOn: $layers.prohibitedRestrictedWarning)
            PadDivider()
            PadSwitchRow(label: "MOAs and alert areas", isOn: $layers.moaAndAlert)
            PadDivider()
            PadSwitchRow(label: "Class E from 700 ft", isOn: $layers.classE5Transition)
            PadDivider()
            PadSwitchRow(label: "Class G", isOn: $layers.classG)
        }
        PadSection(note: "This does not hide prohibited, restricted or warning areas, or flight restrictions.") {
            PadSwitchRow(
                label: "Hide airspace far above", detail: "Compared with your altitude", isOn: $layers.airspaceAltitudeCapEnabled
            )
            if layers.airspaceAltitudeCapEnabled {
                PadDivider()
                PadMenuRow(label: "Starting more than", selection: $layers.airspaceAltitudeCapAboveFt) {
                    ForEach([2_000, 3_000, 5_000], id: \.self) { Text("\(PadFormat.feet(Double($0))) above").tag($0) }
                }
            }
        }
    }
}

struct PadTrafficLayerPage: View {
    let controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration

    var body: some View {
        PadSection(note: layers.trafficFilterMode.explanation) {
            PadMenuRow(label: "Show", selection: $layers.trafficFilterMode) {
                ForEach(TrafficFilterMode.allCases) { Text($0.label).tag($0) }
            }
        }
        PadSection {
            PadSwitchRow(label: "Traffic from the internet", detail: "Arrives later than from a receiver", isOn: Binding {
                controller.internetAdsbEnabled
            } set: { controller.setInternetAdsbEnabled($0, persist: true) })
            PadDivider()
            PadSwitchRow(label: "Hide my own aircraft", detail: controller.panelStatus.ownshipWords, isOn: Binding {
                controller.omitOwnshipAdsb
            } set: { controller.setOwnshipAdsbFilter(omit: $0) })
        }
    }
}

struct PadTerrainLayerPage: View {
    @Binding var layers: PadLayerConfiguration

    var body: some View {
        PadSection {
            PadSwitchRow(label: "Shade the night side", isOn: $layers.solarTerminator)
        }
        PadSection("Synthetic vision", note: "Warnings color terrain that is near or above your altitude.") {
            PadMenuRow(label: "Terrain colors", selection: $layers.svsTerrainMode) {
                ForEach(SvsTerrainColorMode.allCases) { Text($0.words).tag($0) }
            }
            PadDivider()
            PadSwitchRow(label: "Buildings", isOn: $layers.svsBuildings3D)
        }
    }
}
