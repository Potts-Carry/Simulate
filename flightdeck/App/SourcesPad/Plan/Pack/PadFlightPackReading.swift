import FlightDeckKit
import SwiftUI

/// What was found on the device for the planned flight. It is read when something about it changes,
/// and not each time a view is drawn.
struct PadFlightPackReading: Equatable {
    /// `nil` as long as the lists of published files are not here.
    let pack: FlightPack?
    let notices: FlightNotices
}

extension View {
    /// Keeps `reading` true to what is on the device for the planned flight.
    func padFlightPackReading(_ reading: Binding<PadFlightPackReading?>, of controller: FlightDeckController) -> some View {
        modifier(PadFlightPackReader(controller: controller, reading: reading))
    }
}

private struct PadFlightPackReader: ViewModifier {
    let controller: FlightDeckController
    @Binding var reading: PadFlightPackReading?

    private struct Question: Equatable {
        let files: FlightPackInputs?
        let noticeAnswers: UInt64
    }

    func body(content: Content) -> some View {
        content.task(id: Question(files: controller.flightPackInputs, noticeAnswers: controller.noticeAnswerRevision)) {
            reading = PadFlightPackReading(pack: controller.flightPack, notices: controller.plannedFlightNotices)
        }
    }
}

/// Says in two lines whether the planned flight can be flown without a connection.
@MainActor
struct PadFlightPackHeadline {
    let title: String
    let detail: String
    let status: PadStatus

    init(_ reading: PadFlightPackReading?, of controller: FlightDeckController) {
        let store = controller.dataPackStore
        if case .running(let done, let total)? = controller.keptFlightArea.map({ store.status(of: $0).state }) {
            title = "Getting this flight"
            detail = total > 0 ? "\(PadDownloadWords.size(done)) of \(PadDownloadWords.size(total))" : "Waiting"
            status = .note
            return
        }
        guard let reading, let pack = reading.pack else {
            title = "Offline use"
            detail = reading == nil ? "Looking at what is here" : "Not known yet. The list of files is not here."
            status = .note
            return
        }
        let files = pack.parts.filter(\.isMissing).map { Gap($0.product) } + (pack.missingNavigation.isEmpty ? [] : [.navigation])
        let conditions = Self.missingConditions(reading, of: controller.planning)
        guard (files + conditions).isEmpty else {
            title = "Not all here for offline use"
            detail = Gap.sentence(files + conditions)
            status = files.isEmpty ? .note : .caution
            return
        }
        guard pack.parts.contains(where: { $0.files == .here }) else {
            title = "No charts for this flight"
            detail = pack.parts.isEmpty ? "Nothing is switched on in Downloads" : PadOfflineWords.gapsAlone
            status = .note
            return
        }
        title = "All here for offline use"
        let times = [
            controller.planning.holdings.asOf.map { "Weather from \(PadFormat.zulu($0))" },
            reading.notices.asOfUtcS.map { "NOTAMs from \(PadFormat.zulu($0))" },
        ]
        detail = times.compactMap { $0 }.joined(separator: ", ")
        status = .good
    }

    /// Weather on its way is not called missing.
    private static func missingConditions(_ reading: PadFlightPackReading, of planning: FlightPlanningModel) -> [Gap] {
        let isWeatherHere = planning.isLoadingWeather || planning.holdings.missing.isEmpty
        return (isWeatherHere ? [] : [.weather]) + (reading.notices.asOfUtcS == nil ? [.notams] : [])
    }
}

/// Something a flight lacks, in words for within a sentence.
private struct Gap {
    let noun: String
    let isPlural: Bool

    static let navigation = Gap(noun: "navigation data", isPlural: false)
    static let weather = Gap(noun: "weather", isPlural: false)
    static let notams = Gap(noun: "NOTAMs", isPlural: true)

    private init(noun: String, isPlural: Bool) {
        self.noun = noun
        self.isPlural = isPlural
    }

    init(_ product: OfflineProduct) { self.init(noun: product.noun, isPlural: product != .terrain) }

    static func sentence(_ gaps: [Gap]) -> String {
        let names = gaps.map(\.noun).formatted(.list(type: .and))
        let isPlural = gaps.count > 1 || gaps.contains(where: \.isPlural)
        return "\(names.prefix(1).uppercased())\(names.dropFirst()) \(isPlural ? "are" : "is") missing"
    }
}

/// The headline as a row. The symbol goes above the text when that is large, and leaves it the width.
struct PadFlightPackHeadlineLabel: View {
    let headline: PadFlightPackHeadline
    @Environment(\.dynamicTypeSize) private var textSize
    @ScaledMetric(relativeTo: .title2) private var symbolWidth = PadPlanFindingRow.symbolWidth

    var body: some View {
        let layout = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: PadStyle.Space.small))
            : AnyLayout(HStackLayout(spacing: PadStyle.Space.medium))
        layout {
            Image(systemName: headline.status.symbol)
                .font(.title2)
                .foregroundStyle(headline.status.tint)
                .frame(width: symbolWidth)
                .accessibilityLabel(headline.status.spoken)
            PadRowLabel(text: headline.title, detail: headline.detail).monospacedDigit()
        }
        .accessibilityElement(children: .combine)
    }
}
