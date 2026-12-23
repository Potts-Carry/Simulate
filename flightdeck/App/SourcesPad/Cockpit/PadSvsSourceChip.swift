import FlightDeckKit
import SwiftUI

/// Where position and attitude come from in synthetic vision.
///
/// A view of its own, so that frequent sensor updates do not redraw the whole cockpit.
struct PadSvsSourceChip: View {
    let controller: FlightDeckController
    let onOpenReceivers: () -> Void

    var body: some View {
        let sources = controller.panelStatus.svsSources
        Button(action: onOpenReceivers) {
            HStack(spacing: PadStyle.Space.small) {
                Image(systemName: sources.isIncomplete ? "location.slash" : "checkmark.circle")
                    .foregroundStyle(sources.isIncomplete ? PadTheme.caution : PadTheme.active)
                VStack(alignment: .leading, spacing: 2) {
                    Text(sources.text).font(.padDetail.weight(.semibold))
                    // The pilot must not take a substitute view for what is ahead of the aircraft.
                    if let substitute = controller.svsViewpoint?.substituteWords {
                        Text(substitute).font(.padNote).foregroundStyle(PadTheme.caution)
                    }
                }
                .lineLimit(1)
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.small)
            .frame(minHeight: PadStyle.target)
            .padClearGlassRounded(cornerRadius: PadStyle.target / 2)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
        .accessibilityHint("Opens the receiver settings")
    }
}
