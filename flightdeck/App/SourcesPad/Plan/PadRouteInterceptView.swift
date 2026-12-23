import FlightDeckKit
import SwiftUI

extension FlightDeckController {
    /// Nil where there is no magnetic north to fly by.
    func eastVariationDeg(latitudeDeg: Double, longitudeDeg: Double) -> Double? {
        guard primaryBody == .earth else { return nil }
        return FlightPlanRustBridge.approxMagneticVariationDeg(latDeg: latitudeDeg, lonDeg: longitudeDeg)
    }
}

/// Asks for the course on which to join a direct leg to a point.
struct PadRouteInterceptView: View {
    let ident: String
    /// Without it only true courses can be typed.
    let eastVariationDeg: Double?
    @Binding var course: String
    @Binding var isMagnetic: Bool
    let onCancel: () -> Void
    /// The true course, and the course in the words to report it with.
    let onGo: (_ trueDeg: Double, _ words: String) -> Void

    private var typed: Double? {
        guard let typed = Double(course.trimmingCharacters(in: .whitespacesAndNewlines)),
              (0...360).contains(typed) else { return nil }
        return typed
    }

    private var trueDeg: Double? {
        typed.map { Self.normalized(isMagnetic ? $0 + (eastVariationDeg ?? 0) : $0) }
    }

    private var magneticDeg: Double? {
        guard let trueDeg, let eastVariationDeg else { return nil }
        return Self.normalized(trueDeg - eastVariationDeg)
    }

    private static func normalized(_ degrees: Double) -> Double {
        let rest = degrees.truncatingRemainder(dividingBy: 360)
        return rest < 0 ? rest + 360 : rest
    }

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            Text("Course to \(ident)")
                .font(.padSection)
                .accessibilityAddTraits(.isHeader)
            HStack(spacing: PadStyle.Space.medium) {
                TextField("000 to 359", text: $course)
                    .keyboardType(.numberPad)
                    .font(.padValue)
                    .padding(.horizontal, PadStyle.Space.medium)
                    .frame(minWidth: 110, minHeight: PadStyle.target)
                    .padField()
                    .accessibilityLabel("Course in degrees")
                if eastVariationDeg == nil {
                    Text("true").font(.padBody)
                } else {
                    Picker("North reference", selection: $isMagnetic) {
                        Text("Magnetic").tag(true)
                        Text("True").tag(false)
                    }
                    .pickerStyle(.segmented)
                    .fixedSize()
                }
            }
            Text(summary)
                .font(.padDetail)
                .foregroundStyle(.secondary)
            HStack {
                Button(action: onCancel) { label("Cancel") }
                Spacer(minLength: PadStyle.Space.large)
                Button {
                    if let trueDeg { onGo(trueDeg, words(trueDeg)) }
                } label: {
                    label("Go direct").fontWeight(.semibold)
                }
                .disabled(trueDeg == nil)
            }
            .tint(PadTheme.accent)
        }
        .padding(PadStyle.Space.large)
        .frame(minWidth: 300)
        .presentationCompactAdaptation(.popover)
    }

    private func label(_ title: String) -> some View {
        Text(title)
            .font(.padBody)
            .frame(minHeight: PadStyle.target)
            .contentShape(Rectangle())
    }

    private var summary: String {
        guard let trueDeg else { return "Type the inbound course, 0 to 360 degrees." }
        guard let magneticDeg else { return "Inbound \(PadFormat.course(trueDeg)) true" }
        return "Inbound \(PadFormat.course(magneticDeg)) magnetic, \(PadFormat.course(trueDeg)) true"
    }

    private func words(_ trueDeg: Double) -> String {
        magneticDeg.map { "\(PadFormat.course($0)) magnetic" } ?? "\(PadFormat.course(trueDeg)) true"
    }
}
