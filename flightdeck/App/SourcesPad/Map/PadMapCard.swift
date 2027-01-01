import FlightDeckKit
import SwiftUI

/// The frame of everything that is said about one thing on the map: its name, what can be done with it, and
/// below that the rest, which scrolls.
///
/// On the folded iPhone Duo the system keeps a strip at the right edge free for the clock. There the button
/// that closes the card stands below it, with what can be done as round buttons, in line with the map buttons.
struct PadMapCard<Title: View, More: View, Content: View>: View {
    /// The bar above has the way back to the plan, so nothing here closes the card.
    let isInPlan: Bool
    var actions: [PadCardAction] = []
    let onClose: () -> Void
    @ViewBuilder let title: Title
    /// What can be done less often, as a menu.
    @ViewBuilder let more: More
    @ViewBuilder let content: Content

    @Environment(\.padLayoutContext) private var layout

    var body: some View {
        let strip = isInPlan ? nil : layout.cardStrip
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: PadStyle.Space.small) {
                VStack(alignment: .leading, spacing: PadStyle.Space.tight) { title }
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(minHeight: PadStyle.target)
                Spacer(minLength: 0)
                if strip == nil, !isInPlan { PadCloseButton(action: onClose) }
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.top, isInPlan ? 0 : PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.small)
            ScrollView {
                VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                    if strip == nil { wideButtons }
                    content
                }
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.bottom, PadStyle.Space.large)
            }
            .scrollDismissesKeyboard(.immediately)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background {
            // iPadOS puts a lighter one under a page that comes after the first.
            if isInPlan { PadTheme.background.ignoresSafeArea() }
        }
        .padCardStrip(strip) {
            PadCloseButton(diameter: PadMetrics.mapButtonSize, action: onClose)
            ForEach(actions) { $0.roundButton }
            more.environment(\.isPadCardStrip, true)
        }
        .tint(PadTheme.accent)
        .padReadableGrey()
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder
    private var wideButtons: some View {
        if !actions.isEmpty {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.small) {
                    ForEach(actions) { $0.wideButton }
                    more
                }
                VStack(spacing: PadStyle.Space.small) {
                    ForEach(actions) { $0.wideButton }
                    more
                }
            }
            .controlSize(.large)
        }
    }
}

extension PadMapCard where More == EmptyView {
    init(
        isInPlan: Bool, actions: [PadCardAction] = [], onClose: @escaping () -> Void,
        @ViewBuilder title: () -> Title, @ViewBuilder content: () -> Content
    ) {
        self.init(isInPlan: isInPlan, actions: actions, onClose: onClose, title: title, more: { EmptyView() }, content: content)
    }
}

extension PadLayoutContext {
    /// Where the round buttons of a card from below stand, on a screen that keeps its right edge free for the clock.
    var cardStrip: PadSideColumn? { isCompact ? sideColumn : nil }
}

extension EnvironmentValues {
    /// Whether a button stands among the round ones at the edge of a card.
    @Entry var isPadCardStrip = false
}

extension View {
    /// Puts the buttons of a card into the strip at its right edge, below the clock and in line with the map
    /// buttons. The system keeps everything else on the card out of the strip.
    func padCardStrip(_ strip: PadSideColumn?, @ViewBuilder buttons: () -> some View) -> some View {
        modifier(PadCardStrip(strip: strip, buttons: buttons()))
    }
}

private struct PadCardStrip<Buttons: View>: ViewModifier {
    let strip: PadSideColumn?
    let buttons: Buttons
    /// The top left corner of the card in the window.
    @State private var corner = CGPoint.zero

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGPoint.self) { $0.frame(in: .global).origin } action: { corner = $0 }
            .overlay(alignment: .topTrailing) {
                if let strip {
                    VStack(spacing: PadMetrics.controlSpacing) { buttons }
                        .padding(.top, max(PadStyle.Space.large, strip.top - corner.y))
                        // The card is as far from the right edge of the window as from the left.
                        .padding(.trailing, strip.trailing - corner.x)
                        .ignoresSafeArea(edges: .trailing)
                }
            }
    }
}

/// One of the few things that are done most with what a card is about.
struct PadCardAction: Identifiable {
    let title: String
    let symbol: String
    /// For a pilot who does not see what the card is about.
    let label: String
    /// Goes first, and stands out.
    var isMain = false
    var isEnabled = true
    let run: () -> Void

    var id: String { symbol }

    @ViewBuilder
    fileprivate var wideButton: some View {
        let button = Button(action: run) { Text(title).fixedSize().frame(maxWidth: .infinity) }
            .disabled(!isEnabled)
            .accessibilityLabel(label)
        if isMain { button.buttonStyle(.borderedProminent) } else { button.buttonStyle(.bordered) }
    }

    fileprivate var roundButton: some View {
        Button(action: run) {
            Image(systemName: symbol).padRoundButton(diameter: PadMetrics.mapButtonSize, isMain: isMain)
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .opacity(isEnabled ? 1 : 0.4)
        .accessibilityLabel(label)
        .accessibilityShowsLargeContentViewer { Label(title, systemImage: symbol) }
    }
}

extension [PadCardAction] {
    /// Adding to the route and flying there, with the one that fits the phase of flight in front: on the ground
    /// a place is planned into the route, in flight the aircraft turns to it.
    static func route(
        for name: String, leadsDirect: Bool, addTitle: String = "Add to route", isEnabled: Bool = true,
        add: @escaping () -> Void, direct: @escaping () -> Void
    ) -> [PadCardAction] {
        let add = PadCardAction(
            title: addTitle, symbol: "plus", label: "\(addTitle), \(name)", isMain: !leadsDirect, isEnabled: isEnabled,
            run: add
        )
        let direct = PadCardAction(
            title: "Direct to", symbol: "arrow.turn.up.right", label: "Direct to, \(name)", isMain: leadsDirect,
            isEnabled: isEnabled, run: direct
        )
        return leadsDirect ? [direct, add] : [add, direct]
    }
}

/// What a card is about, on top of it: a sign, the name, and what kind of thing it is.
struct PadCardTitle: View {
    var symbol: String?
    let name: String
    var detail: String?
    /// Leads to what the pilot came from.
    var back: (name: String, action: () -> Void)?

    var body: some View {
        if let back {
            Button(action: back.action) {
                Label("Back to \(back.name)", systemImage: "chevron.left")
                    .font(.padBody)
                    .frame(minHeight: PadStyle.target)
                    .contentShape(Rectangle())
            }
            .padding(.top, -PadStyle.Space.small)
        }
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.small) {
            if let symbol {
                Image(systemName: symbol).font(.title3).foregroundStyle(.secondary).accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(name).font(.padTitle)
                if let detail { Text(detail).font(.padDetail).foregroundStyle(.secondary) }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// A symbol to tap, for a second thing that a row can do.
struct PadMapCardButton: View {
    let symbol: String
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.padBody)
                .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(PadTheme.accent)
        .accessibilityLabel(label)
    }
}
