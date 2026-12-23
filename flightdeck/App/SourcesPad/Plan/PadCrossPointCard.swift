import FlightDeckKit
import SwiftUI

/// Sets up a leg that crosses a point on a bearing, with the leg drawn on the map while it is set up.
///
/// Whoever closes the card takes the leg off the map. The card cannot do it when it goes away,
/// because a card for another point may already have drawn its own.
struct PadCrossPointCard: View {
    private enum Leg: Hashable {
        case preset(Double), other
    }

    private enum Field {
        case bearing, leg
    }

    let controller: FlightDeckController
    let target: FlightPlanWaypoint
    /// Brings the point and a leg of this length into view beside the card, whose frame is in the window.
    let onFrame: (_ legNm: Double, _ card: CGRect) -> Void
    /// Closes the card, and says what was done.
    let onDone: (String?) -> Void

    @State private var inboundId = UUID()
    @State private var bearing = ""
    @State private var isMagnetic = true
    @State private var leg = Leg.preset(5)
    @State private var otherLeg = ""
    @State private var preview: Result<CrossBearingLeg, NavigationToolError>?
    @State private var refusal: String?
    @State private var cardFrame = CGRect.zero
    @FocusState private var focus: Field?
    @Environment(\.padLayoutContext) private var layout

    private static let lengths = FlightPlanRustBridge.crossBearingLegLengths

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            PadMapCardHeader(onClose: { onDone(nil) }) {
                Text("Cross \(target.ident) at a bearing").font(.padSection).accessibilityAddTraits(.isHeader)
            }
            PadFittedScroll {
                VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                    PadSection { fields }
                    result
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: PadStyle.Space.small) { buttons }
                        VStack(spacing: PadStyle.Space.small) { buttons }
                    }
                    .controlSize(.large)
                    .disabled(planned == nil)
                }
                .padding(.horizontal, PadStyle.Space.medium)
                .padding(.bottom, PadStyle.Space.large)
            }
            .scrollDismissesKeyboard(.immediately)
        }
        .frame(maxWidth: 380)
        .padFloatingPanel()
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { cardFrame = $0 }
        .tint(PadTheme.accent)
        // Larger text would leave no room for the map with the leg on it.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .onAppear(perform: begin)
        .onChange(of: edit, initial: true) { _, edit in
            refusal = nil
            guard let edit else {
                controller.endCrossingPreview()
                preview = nil
                return
            }
            preview = controller.previewCrossing(edit)
        }
        .onChange(of: framedLegNm, initial: true) { _, legNm in
            if let legNm { onFrame(legNm, cardFrame) }
        }
        // Turning the device leaves less of the map on one side, and the leg may be there.
        .onChange(of: layout.size) { _, _ in
            if let framedLegNm { onFrame(framedLegNm, cardFrame) }
        }
        // The number pad has no key to put it away, and covers the map.
        .onChange(of: leg) { _, leg in focus = leg == .other ? .leg : nil }
        .onChange(of: isMagnetic) { _, _ in focus = nil }
        .toolbar {
            if focus != nil {
                ToolbarItemGroup(placement: .keyboard) {
                    Spacer()
                    Button("Done") { focus = nil }
                }
            }
        }
    }

    // MARK: - Fields

    @ViewBuilder
    private var fields: some View {
        PadControlRow(label: "Bearing over the point") {
            HStack(spacing: PadStyle.Space.small) {
                number("001 to 360", text: $bearing, field: .bearing, label: "Bearing in degrees")
                    .keyboardType(.numberPad)
                if place == nil {
                    Text("true").font(.padBody)
                } else {
                    Picker("North reference", selection: $isMagnetic) {
                        Text("°M").tag(true).accessibilityLabel("Magnetic")
                        Text("°T").tag(false).accessibilityLabel("True")
                    }
                    .pickerStyle(.segmented)
                    .fixedSize()
                }
            }
        }
        PadDivider()
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            PadRowLabel(text: "Leg to the point, NM")
            Picker("Leg to the point", selection: $leg) {
                ForEach(Self.lengths.presetsNm, id: \.self) { Text(Self.number($0)).tag(Leg.preset($0)) }
                Text("Other").tag(Leg.other)
            }
            .pickerStyle(.segmented)
            if leg == .other {
                HStack(spacing: PadStyle.Space.small) {
                    number(
                        "\(Self.number(Self.lengths.minNm)) to \(Self.number(Self.lengths.maxNm))",
                        text: $otherLeg, field: .leg, label: "Leg length in nautical miles"
                    )
                    .keyboardType(.decimalPad)
                    Text("NM").font(.padBody).foregroundStyle(.secondary)
                }
            }
        }
        .padRow()
    }

    private func number(
        _ prompt: String, text: Binding<String>, field: Field, label: String
    ) -> some View {
        TextField(prompt, text: text)
            .font(.padValue)
            .padding(.horizontal, PadStyle.Space.medium)
            .frame(minWidth: 112, minHeight: PadStyle.target)
            .padField()
            .focused($focus, equals: field)
            .accessibilityLabel(label)
    }

    // MARK: - Result

    @ViewBuilder
    private var result: some View {
        Group {
            if let refusal {
                PadStatusLabel(status: .caution, text: refusal)
            } else if case let .success(leg) = preview {
                Text(words(leg)).font(.padDetail).foregroundStyle(.secondary)
            } else if case let .failure(problem) = preview {
                PadStatusLabel(status: .caution, text: problem.message)
            } else {
                Text("Type the bearing on which to fly over \(target.ident).").font(.padDetail).foregroundStyle(.secondary)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.horizontal, PadStyle.Space.large)
    }

    private func words(_ leg: CrossBearingLeg) -> String {
        let trueCourse = "\(PadFormat.course(leg.bearingTrueDeg)) true"
        let course = leg.bearingMagneticDeg.map { "\(PadFormat.course($0)) magnetic, \(trueCourse)" } ?? trueCourse
        return "From \(leg.ident), \(Self.number(leg.legLengthNm)) NM to \(target.ident) on \(course)."
    }

    @ViewBuilder
    private var buttons: some View {
        Button { add(isDirectTo: false) } label: {
            Text("Add to route").fixedSize().frame(maxWidth: .infinity)
        }
        .buttonStyle(.borderedProminent)
        Button { add(isDirectTo: true) } label: {
            Text("Direct to").fixedSize().frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .accessibilityHint("Adds the leg and flies to its start now")
    }

    // MARK: - Doing

    private var place: MagneticPlace? {
        controller.magneticPlace(latitudeDeg: target.latitudeDeg, longitudeDeg: target.longitudeDeg)
    }

    private var legNm: Double? {
        switch leg {
        case let .preset(miles): miles
        case .other: Self.typed(otherLeg)
        }
    }

    /// Nil until both numbers are typed. Whether they can be flown is not decided here.
    private var edit: CrossPointEdit? { edit(isDirectTo: false) }

    private func edit(isDirectTo: Bool) -> CrossPointEdit? {
        guard let degrees = Self.typed(bearing), let legNm else { return nil }
        return controller.crossPointEdit(
            target: target, inboundId: inboundId, bearingDeg: degrees,
            reference: isMagnetic && place != nil ? .magnetic : .true, legLengthNm: legNm, isDirectTo: isDirectTo
        )
    }

    private var planned: CrossBearingLeg? { preview.flatMap { try? $0.get() } }

    private func begin() {
        if let first = Self.lengths.presetsNm.last(where: { $0 <= 5 }) { leg = .preset(first) }
        bearing = proposedBearing
    }

    /// Nil until the card is laid out, and for a leg that cannot be flown.
    private var framedLegNm: Double? {
        guard !cardFrame.isEmpty, planned != nil || preview == nil else { return nil }
        return legNm
    }

    /// The course on which the route or the aircraft gets there now, as a start for typing another.
    private var proposedBearing: String {
        let route = controller.flightPlanWaypoints
        let from: (Double, Double)
        if let index = route.firstIndex(where: { $0.id == target.id }), index > 0 {
            from = (route[index - 1].latitudeDeg, route[index - 1].longitudeDeg)
        } else if let own = controller.latestFrame?.ownship, let lat = own.latitudeDeg, let lon = own.longitudeDeg {
            from = (lat, lon)
        } else {
            return ""
        }
        let leg = RouteLegMetrics.between(
            lat1Deg: from.0, lon1Deg: from.1, lat2Deg: target.latitudeDeg, lon2Deg: target.longitudeDeg,
            radiusMeters: controller.bodyParameters.renderRadiusMeters
        )
        guard leg.distanceNauticalMiles > 0.1 else { return "" }
        let trueDeg = leg.initialBearingTrueDeg
        return String(PadFormat.course(place?.magneticDeg(fromTrue: trueDeg) ?? trueDeg).dropLast())
    }

    private func add(isDirectTo: Bool) {
        guard let edit = edit(isDirectTo: isDirectTo), let leg = planned else { return }
        guard controller.addCrossing(edit) else {
            refusal = "\(target.ident) is where the route starts, so no leg can lead to it."
            return
        }
        onDone(
            isDirectTo ? "Flying direct to \(leg.ident), then over \(target.ident)"
                : "Added \(leg.ident) before \(target.ident)"
        )
    }

    private static func typed(_ text: String) -> Double? {
        Double(text.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: ",", with: "."))
    }

    private static func number(_ value: Double) -> String { value.formatted(.number.precision(.fractionLength(0...1))) }
}
