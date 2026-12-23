import FlightDeckKit
import SwiftUI

/// Asks for the time at which to cross a point.
struct PadTimeOnTargetEditor: View {
    let ident: String
    /// The time the point has now.
    let utcS: Int64?
    /// Says that the point will join the route.
    var isNewToRoute = false
    let onCancel: () -> Void
    /// Without a time, the point loses the one it has.
    let onSet: (Int64?) -> Void

    @AppStorage("sokoly.efb.timeOnTargetIsLocal") private var isLocal = false
    @State private var entry = ""

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            Text("Time on target at \(ident)")
                .font(.padSection)
                .accessibilityAddTraits(.isHeader)
            HStack(spacing: PadStyle.Space.medium) {
                TextField("HH:MM:SS", text: $entry)
                    .keyboardType(.numbersAndPunctuation)
                    .autocorrectionDisabled()
                    .submitLabel(.done)
                    .onSubmit(set)
                    .font(.padValue)
                    .padding(.horizontal, PadStyle.Space.medium)
                    .frame(minWidth: 128, minHeight: PadStyle.target)
                    .padField()
                    .accessibilityLabel("Time, hours, minutes and seconds")
                Picker("Clock", selection: $isLocal) {
                    Text("Zulu").tag(false)
                    Text("Local").tag(true)
                }
                .pickerStyle(.segmented)
                .fixedSize()
            }
            // The clock moves on while the pilot thinks, and with it the day that is meant.
            TimelineView(.periodic(from: .now, by: 1)) { timeline in
                summary(at: timeline.date)
            }
            HStack {
                Button(action: onCancel) { label("Cancel") }
                Spacer(minLength: PadStyle.Space.large)
                if utcS != nil {
                    Button { onSet(nil) } label: { label("Clear") }
                    Spacer(minLength: PadStyle.Space.large)
                }
                Button(action: set) { label("Set").fontWeight(.semibold) }.disabled(typed(at: .now) == nil)
            }
            .tint(PadTheme.accent)
        }
        .padding(PadStyle.Space.large)
        .frame(minWidth: 300, maxWidth: 380)
        .modifier(PadFittedSheet())
        .onAppear(perform: showSetTime)
        .onChange(of: isLocal) { _, _ in showSetTime() }
    }

    private func label(_ title: String) -> some View {
        Text(title).font(.padBody).frame(minHeight: PadStyle.target).contentShape(Rectangle())
    }

    @ViewBuilder
    private func summary(at now: Date) -> some View {
        Group {
            if entry.isEmpty {
                Text(isNewToRoute ? "The point also joins the route." : "A time already past today means tomorrow.")
                    .foregroundStyle(.secondary)
            } else {
                switch FlightDeckController.timeOnTarget(from: entry, isLocal: isLocal, now: now) {
                case let .success(utcS): Text(words(utcS, now)).foregroundStyle(.secondary)
                case let .failure(problem): PadStatusLabel(status: .caution, text: problem.message)
                }
            }
        }
        .font(.padDetail)
        .fixedSize(horizontal: false, vertical: true)
    }

    private func words(_ utcS: Int64, _ now: Date) -> String {
        let zulu = FlightDeckController.clock(utcS: utcS, isLocal: false)
        let local = FlightDeckController.clock(utcS: utcS, isLocal: true)
        return "\(zulu), \(local) local time, in \(PadFormat.duration(Double(utcS) - now.timeIntervalSince1970))"
    }

    private func typed(at now: Date) -> Int64? {
        try? FlightDeckController.timeOnTarget(from: entry, isLocal: isLocal, now: now).get()
    }

    /// Only for a time that was set. A time being typed keeps its digits when the clock changes.
    private func showSetTime() {
        guard let utcS else { return }
        entry = String(FlightDeckController.clock(utcS: utcS, isLocal: isLocal).prefix(8))
    }

    private func set() {
        if let utcS = typed(at: .now) { onSet(utcS) }
    }
}

/// A popover that is a sheet of its own height on a phone, where the keyboard leaves a popover too little room.
private struct PadFittedSheet: ViewModifier {
    @State private var height: CGFloat = 240

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
            .presentationCompactAdaptation(.sheet)
            .presentationDetents([.height(height)])
    }
}

/// Row with the time on target of a point, which opens the editor.
struct PadTimeOnTargetRow: View {
    let ident: String
    let utcS: Int64?
    /// Replaces the time alone, for a point the aircraft is on its way to.
    var value: String?
    var isNewToRoute = false
    let onSet: (Int64?) -> Void

    @State private var isEditing = false

    var body: some View {
        Button { isEditing = true } label: {
            PadRouteOpenerRow(
                label: "Time on target",
                value: value ?? utcS.map { FlightDeckController.clock(utcS: $0, isLocal: false) } ?? "None"
            )
        }
        .buttonStyle(.plain)
        .popover(isPresented: $isEditing) {
            PadTimeOnTargetEditor(
                ident: ident, utcS: utcS, isNewToRoute: isNewToRoute, onCancel: { isEditing = false }
            ) { utcS in
                onSet(utcS)
                isEditing = false
            }
        }
    }
}

/// The row for a point of the active route, with how early or late the aircraft will be there.
///
/// Follows the aircraft, so it is a view of its own.
struct PadLiveTimeOnTargetRow: View {
    let controller: FlightDeckController
    let waypoint: FlightPlanWaypoint

    var body: some View {
        PadTimeOnTargetRow(
            ident: waypoint.ident, utcS: waypoint.totUtcS, value: controller.timeOnTargetWords(for: waypoint)
        ) { controller.setTimeOnTarget(waypointId: waypoint.id, utcS: $0) }
    }
}

extension FlightDeckController {
    /// Time at a point of the active route and how early or late it will be, or nil without a time.
    func timeOnTargetWords(for waypoint: FlightPlanWaypoint) -> String? {
        guard waypoint.totUtcS != nil, let point = timeOnTarget.point(for: waypoint.id) else { return nil }
        return [point.clock, point.deviation].compactMap { $0 }.joined(separator: ", ")
    }
}

/// The time on target of a route point, and how early or late the aircraft will be there.
///
/// Follows the aircraft, so it is a view of its own.
struct PadTimeOnTargetLabel: View {
    let controller: FlightDeckController
    let waypoint: FlightPlanWaypoint

    var body: some View {
        if let words = controller.timeOnTargetWords(for: waypoint) {
            Label(words, systemImage: "clock").labelStyle(.titleAndIcon)
                .accessibilityLabel("Time on target \(words)")
        }
    }
}
