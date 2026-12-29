import FlightDeckKit
import SwiftUI
import UIKit

/// Measures shared by every planning screen. `App/STYLE.md` says when to use which.
enum PadStyle {
    enum Space {
        static let tight: CGFloat = 4
        static let small: CGFloat = 8
        static let medium: CGFloat = 12
        static let large: CGFloat = 16
        /// Between sections.
        static let section: CGFloat = 28
    }

    // Corners of surfaces that lie in each other run parallel: the outer radius is the inner one and the gap.
    static let controlRadius: CGFloat = 10
    static let cardRadius: CGFloat = 20
    static let panelRadius: CGFloat = cardRadius + Space.medium
    static let buttonRadius: CGFloat = 16
    static let buttonStackRadius: CGFloat = buttonRadius + Space.tight
    /// Smallest height of anything that can be tapped.
    static let target: CGFloat = 44
}

/// Text roles. All of them follow the reader's text size setting.
extension Font {
    static let padTitle = Font.title2.weight(.semibold)
    static let padSection = Font.headline
    static let padMetric = Font.title3.weight(.semibold).monospacedDigit()
    static let padBody = Font.body
    /// Numbers that sit in columns or change in place.
    static let padValue = Font.body.monospacedDigit()
    static let padDetail = Font.subheadline.monospacedDigit()
    static let padNote = Font.footnote.monospacedDigit()
    /// Text whose characters have meaning by position: METARs, ICAO messages, coordinates.
    static let padCode = Font.footnote.monospaced()
}

extension UIFont {
    /// UIKit counterpart of a text role, for views that cannot be drawn by SwiftUI.
    static func pad(_ style: UIFont.TextStyle, weight: UIFont.Weight = .regular) -> UIFont {
        let base = UIFontDescriptor.preferredFontDescriptor(withTextStyle: style)
        let font = UIFont.monospacedDigitSystemFont(ofSize: base.pointSize, weight: weight)
        return font
    }
}

extension Color {
    static let padCard = PadTheme.surface
    /// Fields and pressed controls inside a card.
    static let padWell = PadTheme.control
    static let padLine = PadTheme.separator
    static let padGround = Color(.sRGB, red: 0.52, green: 0.44, blue: 0.36, opacity: 1)
    /// Foot of the ground in a side view.
    static let padGroundDeep = Color(.sRGB, red: 0.33, green: 0.30, blue: 0.28, opacity: 1)
    static let padSky = Color(.sRGB, red: 0.10, green: 0.13, blue: 0.18, opacity: 1)
    static let padFreezing = Color(.sRGB, red: 0.55, green: 0.80, blue: 1.00, opacity: 1)
    /// Airspace has the colours that the 3D map gives it (`AirspaceClassStyle` in the core).
    static let padClassB = Color(.sRGB, red: 0.18, green: 0.58, blue: 0.98, opacity: 1)
    static let padClassC = Color(.sRGB, red: 0.82, green: 0.24, blue: 0.68, opacity: 1)
    static let padClassD = Color(.sRGB, red: 0.28, green: 0.74, blue: 0.96, opacity: 1)
}

/// How serious something is. Always shown as a symbol with words, never as a colour alone.
enum PadStatus: Equatable {
    case stop, caution, note, good

    var tint: Color {
        switch self {
        case .stop: PadTheme.warning
        case .caution: PadTheme.caution
        case .note: PadTheme.label
        case .good: PadTheme.active
        }
    }

    var symbol: String {
        switch self {
        case .stop: "exclamationmark.octagon.fill"
        case .caution: "exclamationmark.triangle.fill"
        case .note: "info.circle.fill"
        case .good: "checkmark.circle.fill"
        }
    }

    var spoken: String {
        switch self {
        case .stop: "Stop"
        case .caution: "Caution"
        case .note: "Note"
        case .good: "OK"
        }
    }
}

extension PlanFinding.Severity {
    var status: PadStatus {
        switch self {
        case .stop: .stop
        case .caution: .caution
        case .note: .note
        case .clear: .good
        }
    }
}

extension WeatherCategory {
    /// Colours printed on every flight-category product.
    var tint: Color {
        switch self {
        case .vfr: PadTheme.active
        case .mvfr: PadTheme.accent
        case .ifr: PadTheme.warning
        case .lifr: PadTheme.plan
        }
    }
}

// MARK: - Components

extension View {
    /// Surface of a group of rows. Cards have no outline and never contain another card.
    func padCard(padding: CGFloat = 0) -> some View {
        self
            .padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.padCard, in: RoundedRectangle(cornerRadius: PadStyle.cardRadius, style: .continuous))
            .clipShape(RoundedRectangle(cornerRadius: PadStyle.cardRadius, style: .continuous))
    }

    /// Inset of a row inside a card.
    func padRow() -> some View {
        self
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
            .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
            .contentShape(Rectangle())
    }

    /// Surface of a panel beside the map. Opaque, because its cards have to stay readable over charts.
    func padFloatingPanel() -> some View {
        self
            .background(PadTheme.background)
            .clipShape(RoundedRectangle(cornerRadius: PadStyle.panelRadius, style: .continuous))
            .containerShape(RoundedRectangle(cornerRadius: PadStyle.panelRadius, style: .continuous))
            .shadow(color: .black.opacity(0.35), radius: 16, y: 6)
            .environment(\.colorScheme, .dark)
    }

    /// Recessed field inside a card.
    func padField() -> some View {
        self.background(
            Color.padWell, in: RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous)
        )
    }
}

/// A titled group of rows.
struct PadSection<Content: View, Accessory: View>: View {
    let title: String?
    let note: String?
    let accessory: Accessory
    let content: Content

    init(
        _ title: String? = nil, note: String? = nil,
        @ViewBuilder content: () -> Content, @ViewBuilder accessory: () -> Accessory
    ) {
        self.title = title
        self.note = note
        self.content = content()
        self.accessory = accessory()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            if let title {
                HStack(alignment: .firstTextBaseline) {
                    Text(title)
                        .font(.padSection)
                        .accessibilityAddTraits(.isHeader)
                    Spacer(minLength: PadStyle.Space.medium)
                    accessory
                }
                .padding(.horizontal, PadStyle.Space.large)
            }
            VStack(alignment: .leading, spacing: 0) { content }
                .padCard()
            if let note {
                Text(note)
                    .font(.padNote)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, PadStyle.Space.large)
            }
        }
    }
}

extension PadSection where Accessory == EmptyView {
    init(_ title: String? = nil, note: String? = nil, @ViewBuilder content: () -> Content) {
        self.init(title, note: note, content: content, accessory: { EmptyView() })
    }
}

/// Hairline between rows, starting where their text starts.
struct PadDivider: View {
    var inset: CGFloat = PadStyle.Space.large

    var body: some View {
        Rectangle()
            .fill(Color.padLine)
            .frame(height: 1 / UIScreen.main.scale)
            .padding(.leading, inset)
            .accessibilityHidden(true)
    }
}

/// Label on the left, value on the right.
struct PadValueRow: View {
    let label: String
    let value: String
    var detail: String?
    var status: PadStatus?
    /// Shows that the row opens something.
    var opens = false

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            // Side by side, large text would be squeezed until words break.
            if textSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 2) {
                    name
                    number
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            } else {
                name
                Spacer(minLength: PadStyle.Space.medium)
                number.multilineTextAlignment(.trailing)
            }
            if opens { PadDisclosure() }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }

    private var name: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label).font(.padBody)
            if let detail {
                Text(detail).font(.padNote).foregroundStyle(.secondary)
            }
        }
    }

    private var number: some View {
        HStack(spacing: PadStyle.Space.medium) {
            if let status {
                Image(systemName: status.symbol)
                    .foregroundStyle(status.tint)
                    .accessibilityLabel(status.spoken)
            }
            Text(value).font(.padValue).foregroundStyle(.secondary)
        }
    }
}

struct PadDisclosure: View {
    var isOpen = false

    var body: some View {
        Image(systemName: "chevron.right")
            .font(.footnote.weight(.semibold))
            .foregroundStyle(.tertiary)
            .rotationEffect(.degrees(isOpen ? 90 : 0))
            .accessibilityHidden(true)
    }
}

/// One number of a summary.
struct PadMetric: View {
    let label: String
    /// Nil while it is not known.
    let value: String?
    var unit: String?
    /// As wide as the value usually is. Holds its room while it is not known, so that nothing below moves.
    var usual = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.padNote)
                .foregroundStyle(.secondary)
            // A value that lost its end could be read as another one.
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: 3) { parts }
                VStack(alignment: .leading, spacing: 0) { parts }
            }
        }
        .lineLimit(1)
        .minimumScaleFactor(0.8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var parts: some View {
        if let value {
            Text(value).font(.padMetric)
        } else {
            Text(usual).hidden().overlay(alignment: .leading) { Text("–").accessibilityLabel("Not known") }
                .font(.padMetric)
        }
        if let unit {
            Text(unit).font(.padNote).foregroundStyle(.secondary)
        }
    }
}

/// Metrics in one row when they fit at full size, otherwise in columns.
struct PadMetricGrid<Content: View>: View {
    @ViewBuilder let content: Content
    @ScaledMetric(relativeTo: .title3) private var narrowest = 104

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: PadStyle.Space.large) { content }
            LazyVGrid(
                columns: [GridItem(.adaptive(minimum: narrowest), spacing: PadStyle.Space.medium, alignment: .leading)],
                alignment: .leading, spacing: PadStyle.Space.medium
            ) { content }
        }
    }
}

/// One line over the map: what happened, and what can be done about it.
///
/// Urgent is for what endangers people when it is missed, such as an overdue flight plan.
struct PadMapNotice<Content: View, Actions: View>: View {
    var isUrgent = false
    @ViewBuilder let content: Content
    @ViewBuilder let actions: Actions

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.medium) { parts }
            VStack(alignment: .leading, spacing: 0) { parts }.padding(.vertical, PadStyle.Space.small)
        }
        .tint(isUrgent ? .white : PadTheme.accent)
        .padding(.horizontal, PadStyle.Space.large)
        .frame(minHeight: PadStyle.target)
        .background(
            isUrgent ? AnyShapeStyle(PadTheme.warning) : AnyShapeStyle(.regularMaterial),
            in: RoundedRectangle(cornerRadius: PadStyle.target / 2, style: .continuous)
        )
        .environment(\.colorScheme, .dark)
    }

    @ViewBuilder
    private var parts: some View {
        HStack(spacing: PadStyle.Space.medium) { content }
        HStack(spacing: PadStyle.Space.small) { actions }
            .font(.padDetail.weight(.semibold))
            .frame(minHeight: PadStyle.target)
    }
}

extension PadMapNotice where Actions == EmptyView {
    init(@ViewBuilder content: () -> Content) {
        self.init(content: content, actions: { EmptyView() })
    }
}

/// Symbol and words for a status.
struct PadStatusLabel: View {
    let status: PadStatus
    let text: String

    var body: some View {
        Label {
            Text(text).foregroundStyle(status == .note ? AnyShapeStyle(.secondary) : AnyShapeStyle(.primary))
        } icon: {
            Image(systemName: status.symbol).foregroundStyle(status.tint)
        }
        .font(.padDetail)
    }
}

/// Flight category with its usual colour.
struct PadCategoryLabel: View {
    let category: WeatherCategory?

    var body: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(category?.tint ?? PadTheme.disabled)
                .frame(width: 10, height: 10)
            Text(category?.label ?? "Unknown")
                .font(.padDetail.weight(.semibold))
                .foregroundStyle(category == nil ? .secondary : .primary)
        }
        .accessibilityElement(children: .combine)
    }
}

/// A value with minus and plus, and a tap on the value for typing it.
struct PadAdjustRow: View {
    let label: String
    let value: String
    var detail: String?
    var onEdit: (() -> Void)?
    let onStep: (Int) -> Void

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        PadControlRow(label: label, detail: detail) {
            HStack(spacing: PadStyle.Space.medium) {
                PadRowButton(action: onEdit) {
                    Text(value)
                        .font(.padValue)
                        .lineLimit(1)
                        .fixedSize()
                        .foregroundStyle(onEdit == nil ? AnyShapeStyle(.primary) : AnyShapeStyle(PadTheme.accent))
                        .frame(minHeight: PadStyle.target)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("\(label), \(value)")
                .accessibilityHint(onEdit == nil ? "" : "Types another value")
                if textSize.isAccessibilitySize { Spacer(minLength: 0) }
                Stepper(label) { onStep(1) } onDecrement: { onStep(-1) }
                    .labelsHidden()
                    .accessibilityValue(value)
            }
        }
    }
}

/// Small activity indicator that stands on a line of text without making the line taller.
struct PadSpinner: View {
    var body: some View {
        ProgressView()
            .controlSize(.small)
            .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + $0.height / 4 }
    }
}

/// Text explaining an empty, loading or failed part of a screen. The three never look alike.
struct PadPlaceholder: View {
    enum Kind { case empty, loading, failed }

    let kind: Kind
    let title: String
    var message: String?

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            switch kind {
            case .loading: PadSpinner()
            case .failed: Image(systemName: PadStatus.caution.symbol).foregroundStyle(PadStatus.caution.tint)
            case .empty: EmptyView()
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.padBody)
                if let message {
                    Text(message).font(.padNote).foregroundStyle(.secondary)
                }
            }
        }
        .padRow()
    }
}

// MARK: - Words for numbers

/// Writes values the same way on every planning screen.
enum PadFormat {
    private static let zuluTime = formatter("HH:mm'Z'")
    private static let zuluDayTime = formatter("d MMM HH:mm'Z'")

    private static func formatter(_ pattern: String) -> DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(secondsFromGMT: 0)
        formatter.dateFormat = pattern
        return formatter
    }

    static func zulu(_ unix: Int64) -> String { zulu(Date(timeIntervalSince1970: TimeInterval(unix))) }

    static func zuluDay(_ unix: Int64) -> String { zuluDay(Date(timeIntervalSince1970: TimeInterval(unix))) }

    static func zulu(_ date: Date) -> String { zuluTime.string(from: date) }

    static func zuluDay(_ date: Date) -> String { zuluDayTime.string(from: date) }

    static func local(_ unix: Int64) -> String {
        Date(timeIntervalSince1970: TimeInterval(unix)).formatted(date: .omitted, time: .shortened)
    }

    /// Hours and minutes, as in 1:05.
    static func duration(_ seconds: Double) -> String {
        let minutes = Int((max(seconds, 0) / 60).rounded())
        return String(format: "%d:%02d", minutes / 60, minutes % 60)
    }

    static func altitude(_ feet: Double) -> String {
        let rounded = Int(feet.rounded())
        return rounded >= 18_000 && rounded % 100 == 0 ? "FL\(rounded / 100)" : self.feet(feet)
    }

    /// Altitude to the nearest step, for values that are not known more closely.
    static func nearest(_ step: Double, _ feet: Double) -> String { altitude((feet / step).rounded() * step) }

    /// Altitude to the nearest 100 ft with its reference, for text that also names heights above ground.
    static func msl(_ feet: Double) -> String {
        let nearest = nearest(100, feet)
        return nearest.hasPrefix("FL") ? nearest : "\(nearest) MSL"
    }

    /// Height that is not a flight level, such as a ceiling above the airport.
    static func feet(_ feet: Double) -> String {
        let whole = Int(abs(feet).rounded()).formatted(.number.locale(Locale(identifier: "en_US")))
        return "\(feet <= -0.5 ? "−" : "")\(whole) ft"
    }

    static func gallons(_ gallons: Double) -> String { String(format: "%.1f gal", gallons) }

    static func course(_ degrees: Double) -> String {
        let whole = Int(degrees.rounded()) % 360
        return String(format: "%03d°", whole == 0 ? 360 : whole)
    }

    static func headwind(_ knots: Double) -> String {
        let whole = Int(abs(knots).rounded())
        if whole == 0 { return "No wind" }
        return "\(whole) kt \(knots > 0 ? "head" : "tail")"
    }

    static func wind(_ conditions: StationConditions) -> String {
        guard let speed = conditions.windKt else { return "Not reported" }
        if speed < 0.5 { return "Calm" }
        let direction = conditions.windFromDeg.map(course) ?? "Variable"
        let gust = conditions.gustKt.map { String(format: ", gusts %.0f", $0) } ?? ""
        return "\(direction) \(String(format: "%.0f", speed)) kt\(gust)"
    }

    static func visibility(_ conditions: StationConditions) -> String {
        guard let miles = conditions.visibilitySm else { return "Not reported" }
        let number = miles == miles.rounded() ? String(format: "%.0f", miles) : String(format: "%.2g", miles)
        return "\(number) SM\(conditions.visibilityOrMore ? " or more" : "")"
    }

    static func ceiling(_ conditions: StationConditions) -> String {
        if let feet = conditions.ceilingFt { return "\(self.feet(feet)) AGL" }
        return conditions.skyReported ? "None" : "Not reported"
    }

    static func temperature(_ celsius: Double) -> String {
        let whole = Int(celsius.rounded())
        return whole < 0 ? "−\(-whole) °C" : "\(whole) °C"
    }

    static func age(since date: Date, now: Date = Date()) -> String {
        let minutes = Int(max(now.timeIntervalSince(date), 0) / 60)
        if minutes < 1 { return "just now" }
        if minutes < 60 { return "\(minutes) min ago" }
        return "\(minutes / 60) h \(minutes % 60) min ago"
    }
}

extension String {
    /// For a phrase that continues a sentence.
    var lowercasedFirst: String { prefix(1).lowercased() + dropFirst() }
}
