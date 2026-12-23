import FlightDeckKit

/// How a chart set and its members are named on screen.
struct PadChartSetText {
    let title: String
    /// One member, and several.
    let singular: String
    let plural: String
    /// A member by itself, as in "Seattle, sectional chart".
    let member: String
    let symbol: String

    static func of(_ set: ChartSet) -> PadChartSetText {
        switch set {
        case .dtppVolumes:
            PadChartSetText(
                title: "Approach plates and diagrams", singular: "volume", plural: "volumes",
                member: "approach plates", symbol: "doc.richtext"
            )
        case .terrainGlobal:
            PadChartSetText(
                title: "World terrain", singular: "pack", plural: "packs", member: "terrain", symbol: "mountain.2"
            )
        case .terrainRegions:
            PadChartSetText(
                title: "Detailed terrain", singular: "region", plural: "regions", member: "terrain",
                symbol: "mountain.2.fill"
            )
        default:
            PadChartSetText(
                title: "Sectional charts", singular: "sheet", plural: "sheets", member: "sectional chart",
                symbol: "map"
            )
        }
    }

    func count(_ number: Int) -> String { "\(number) \(number == 1 ? singular : plural)" }
}
