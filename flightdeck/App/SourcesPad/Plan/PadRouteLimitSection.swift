import FlightDeckKit
import SwiftUI

/// Altitude limit of a point, adjusted in steps or typed.
struct PadRouteLimitSection: View {
    @Binding var draft: PadRoutePointDraft

    @State private var typed: WritableKeyPath<PadRoutePointDraft, Int>?
    @State private var text = ""

    var body: some View {
        PadSection("Altitude") {
            PadMenuRow(label: "Limit", selection: $draft.limit) {
                Text("None").tag(PadRoutePointDraft.Limit.none)
                Text("At").tag(PadRoutePointDraft.Limit.at)
                Text("At or above").tag(PadRoutePointDraft.Limit.atOrAbove)
                Text("At or below").tag(PadRoutePointDraft.Limit.atOrBelow)
                Text("Between").tag(PadRoutePointDraft.Limit.between)
            }
            switch draft.limit {
            case .none:
                EmptyView()
            case .at, .atOrAbove, .atOrBelow:
                row("Altitude", \.lowFeet)
            case .between:
                row("Lowest", \.lowFeet)
                row("Highest", \.highFeet)
            }
        }
        .alert(
            question, isPresented: Binding { typed != nil } set: { if !$0 { typed = nil } }, presenting: typed
        ) { altitude in
            TextField("Feet", text: $text).keyboardType(.numberPad)
            Button("Set") {
                if let feet = PadRouteFeet.feet(typed: text) { draft[keyPath: altitude] = feet }
            }
            Button("Cancel", role: .cancel) {}
        } message: { _ in
            Text("In feet, from 100 to 60,000")
        }
    }

    private var question: String {
        guard draft.limit == .between else { return "Altitude" }
        return typed == \.highFeet ? "Highest altitude" : "Lowest altitude"
    }

    @ViewBuilder
    private func row(_ label: String, _ feet: WritableKeyPath<PadRoutePointDraft, Int>) -> some View {
        PadDivider()
        PadAdjustRow(
            label: label, value: PadFormat.altitude(Double(draft[keyPath: feet])),
            onEdit: {
                text = ""
                typed = feet
            },
            onStep: { draft[keyPath: feet] = PadRouteFeet.stepped(draft[keyPath: feet], by: $0) }
        )
    }
}
