import FlightDeckKit
import Foundation

extension AeroDataPackStore {
    /// Why a chart cannot be shown, or `nil` when it can.
    func problem(with chart: EarthAeroChart) -> String? {
        switch chart {
        case .none: nil
        case .usVfr:
            switch usVfrChartStatus() {
            case .valid: nil
            case .expired: "Expired, not shown"
            case .notYetEffective: "Not valid yet"
            case .notDownloaded: "Not downloaded"
            }
        case .ifrLow: problem(with: .faaIfrLow)
        case .ifrHigh: problem(with: .faaIfrHigh)
        }
    }

    /// Why a downloaded data set cannot be shown, or `nil` when it can.
    func problem(with data: AeroDataAuthority) -> String? {
        switch validity(for: data) {
        case .valid: nil
        case let .expiredInvalid(pack, _): "Expired \(PadFormat.zuluDay(pack.effectiveUntilUtc)), not shown"
        case let .notYetEffective(pack, _): "Valid from \(PadFormat.zuluDay(pack.effectiveFromUtc))"
        case .notDownloaded: "Not downloaded"
        }
    }
}

extension PadLayerConfiguration {
    /// True when something is switched on whose data is missing or out of date.
    @MainActor
    func lacksData(in store: AeroDataPackStore) -> Bool {
        store.problem(with: aeroChart) != nil
            || (airspace3D && store.problem(with: .faaNasrAirspace) != nil)
            || (aeroNavOverlay && store.validity(for: .faaNasrWaypoints).isExpiredInvalid)
            || (airportSurface && airportRunways && store.validity(for: .faaAirportSurface).isExpiredInvalid)
    }

    var airspaceSummary: String {
        guard airspace3D else { return "Hidden" }
        if aeroChart == .ifrHigh, airspacePolicy == .autoChart { return "Special use airspace only" }
        return resolvedAirspaceIsIfr ? "Class B and C faint, special use airspace" : "Class B to E, special use airspace"
    }
}

extension EarthAeroChart {
    var words: String {
        switch self {
        case .none: "None"
        case .usVfr: "VFR"
        case .ifrLow: "IFR low"
        case .ifrHigh: "IFR high"
        }
    }

    var coverage: String {
        switch self {
        case .none: "Background only"
        case .usVfr: "Sectionals, and terminal charts when zoomed in"
        case .ifrLow: "Below 18,000 ft"
        case .ifrHigh: "FL180 and above"
        }
    }
}

extension EarthBaseSurface {
    var words: String {
        switch self {
        case .aeronautical: "Dark"
        case .terrain: "Terrain"
        case .satellite: "Satellite"
        }
    }
}

extension PadAirwaysMode {
    var words: String {
        switch self {
        case .off: "Hidden"
        case .auto: "Same as the chart"
        case .low: "Low (V and T)"
        case .high: "High (J and Q)"
        }
    }
}

extension PadSymbolScalePreset {
    var words: String {
        switch self {
        case .compact: "Small"
        case .standard: "Standard"
        case .large: "Large"
        case .cockpitXL: "Extra large"
        }
    }
}

extension AirspacePortrayalPolicy {
    var words: String {
        switch self {
        case .autoChart: "Same as the chart"
        case .vfrFull: "VFR, all classes"
        case .ifrDeemphasized: "IFR, class B and C faint"
        }
    }
}

extension MapStylePreset {
    var words: String {
        switch self {
        case .vfr: "VFR"
        case .ifrLow: "IFR low"
        case .ifrHigh: "IFR high"
        case .briefing: "Briefing"
        }
    }
}

extension SvsTerrainColorMode {
    var words: String {
        switch self {
        case .reliefTaws: "Relief and warnings"
        case .relativeTaws: "Warnings only"
        case .mapChart: "Chart"
        }
    }
}

extension TrafficFilterMode {
    var explanation: String {
        switch self {
        case .smart: "Leaves out aircraft that do not matter in the present phase of flight."
        case .verticalBand: "Shows aircraft within 3,500 ft above and below you."
        case .all: "Shows every aircraft received."
        }
    }
}

extension PanelAndSurveillanceStatus {
    /// Which received aircraft is taken to be this one.
    var ownshipWords: String {
        let names = [ownshipCallsign, ownshipIcaoHex].filter { !$0.isEmpty }
        return names.isEmpty ? "Recognized from the receiver or panel" : names.joined(separator: ", ")
    }
}
