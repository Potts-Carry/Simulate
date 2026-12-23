import FlightDeckKit

/// Parts of the explanation of flight plan codes.
enum PadIcaoReferenceSection: CaseIterable, Identifiable {
    case comNav, surveillance, general

    var id: Self { self }

    var title: String {
        switch self {
        case .comNav: "Radios"
        case .surveillance: "Transponder"
        case .general: "Aircraft"
        }
    }

    func groups(in catalog: IcaoCodeCatalog) -> [(title: String, docs: [IcaoCodeDoc])] {
        switch self {
        case .comNav:
            [
                ("Common radios and navigation", catalog.comNav.filter(\.common)),
                ("Data link, satellite voice and others", catalog.comNav.filter { !$0.common }),
            ]
        case .surveillance:
            [
                ("No transponder", [catalog.surveillanceNil]),
                ("Transponders", catalog.transponder),
                ("ADS-B, 1090 MHz", catalog.adsb1090),
                ("ADS-B, 978 MHz (UAT)", catalog.adsbUat),
                ("ADS-B, VDL Mode 4", catalog.adsbVdl4),
                ("ADS-C", catalog.adsc),
            ]
        case .general:
            [("Wake category", catalog.wakeTurbulence), ("Items of the flight plan", catalog.fieldGuides)]
        }
    }
}
