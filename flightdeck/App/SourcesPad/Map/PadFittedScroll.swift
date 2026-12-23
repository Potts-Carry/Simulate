import SwiftUI

/// Takes the height of its content up to a limit and the space there is, and scrolls beyond that.
struct PadFittedScroll<Content: View>: View {
    var limit = CGFloat.infinity
    @ViewBuilder let content: Content

    var body: some View {
        FittedHeight(limit: limit) {
            ScrollView { content.frame(maxWidth: .infinity, alignment: .leading) }
                .scrollBounceBehavior(.basedOnSize)
        }
    }

    private struct FittedHeight: Layout {
        let limit: CGFloat

        func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache _: inout ()) -> CGSize {
            guard let scroll = subviews.first else { return .zero }
            let ideal = scroll.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
            return CGSize(
                width: proposal.width ?? ideal.width, height: min(ideal.height, limit, proposal.height ?? .infinity)
            )
        }

        func placeSubviews(in bounds: CGRect, proposal _: ProposedViewSize, subviews: Subviews, cache _: inout ()) {
            subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
        }
    }
}
