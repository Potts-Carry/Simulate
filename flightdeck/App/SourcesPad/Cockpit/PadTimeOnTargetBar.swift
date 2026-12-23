import FlightDeckKit
import SwiftUI

/// Leads to the next time on target: what to do about the speed on the left, and how early or late
/// the aircraft will be on the right.
///
/// Follows the aircraft, so it is a view of its own.
struct PadTimeOnTargetBar: View {
    let controller: FlightDeckController
    let tools: PadPointTools

    /// The target whose time is being changed. The aircraft can cross it and get another meanwhile.
    @State private var edited: TimeOnTargetSolution.Guidance?

    var body: some View {
        if let guidance = controller.timeOnTarget.guidance, guidance.wantsAttention, !tools.isClosed(guidance) {
            HStack(spacing: PadStyle.Space.medium) {
                Button { edited = guidance } label: { halves(guidance) }
                    .buttonStyle(.plain)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(guidance.words.spoken)
                    .accessibilityAddTraits([.isButton, .updatesFrequently])
                    .accessibilityHint("Changes the time")
                    .popover(isPresented: Binding { edited != nil } set: { if !$0 { edited = nil } }) {
                        if let edited { editor(edited) }
                    }
                Button { withAnimation(.snappy) { tools.close(guidance) } } label: {
                    Image(systemName: "xmark").frame(width: 32, height: PadStyle.target)
                }
                .font(.padDetail.weight(.semibold))
                .tint(PadTheme.accent)
                .accessibilityLabel("Close the time guidance")
            }
            .padding(.leading, PadStyle.Space.large)
            .padding(.trailing, PadStyle.Space.small)
            .background(
                .regularMaterial, in: RoundedRectangle(cornerRadius: PadStyle.cardRadius, style: .continuous)
            )
            .environment(\.colorScheme, .dark)
            .frame(maxWidth: 480)
        }
    }

    private func halves(_ guidance: TimeOnTargetSolution.Guidance) -> some View {
        let status = guidance.status
        return HStack(spacing: PadStyle.Space.medium) {
            half(title: guidance.words.speedTitle, value: guidance.words.speedValue, note: nil) {
                Image(systemName: guidance.symbol).foregroundStyle(status.tint)
            }
            Rectangle().fill(Color.padLine).frame(width: 1).padding(.vertical, PadStyle.Space.small)
            half(title: guidance.words.timeTitle, value: guidance.words.timeValue, note: guidance.words.target) {
                Image(systemName: "clock").foregroundStyle(.secondary)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .contentShape(Rectangle())
    }

    private func half(
        title: String, value: String, note: String?, @ViewBuilder symbol: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: PadStyle.Space.tight) {
                symbol()
                Text(title)
            }
            .font(.padDetail.weight(.semibold))
            Text(value).font(.padMetric)
            if let note { Text(note).font(.padNote).foregroundStyle(.secondary) }
        }
        .lineLimit(1)
        .minimumScaleFactor(0.7)
        .padding(.vertical, PadStyle.Space.small)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func editor(_ guidance: TimeOnTargetSolution.Guidance) -> some View {
        PadTimeOnTargetEditor(ident: guidance.ident, utcS: guidance.totUtcS, onCancel: { edited = nil }) { utcS in
            if let id = UUID(uuidString: guidance.waypointId) { controller.setTimeOnTarget(waypointId: id, utcS: utcS) }
            edited = nil
        }
    }
}

private extension TimeOnTargetSolution.Guidance {
    var status: PadStatus {
        if isUnable { return .stop }
        return switch phase {
        case .planning, .fixCrossed: .note
        case .onSpeed: .good
        case .speedUp, .slowDown: .caution
        case .missed: .stop
        }
    }

    /// Which way to change the speed has to be clear without reading.
    var symbol: String {
        if isUnable { return PadStatus.stop.symbol }
        return switch phase {
        case .speedUp: "arrow.up.circle.fill"
        case .slowDown: "arrow.down.circle.fill"
        case .planning: "gauge.with.needle"
        case .onSpeed, .fixCrossed, .missed: status.symbol
        }
    }
}
