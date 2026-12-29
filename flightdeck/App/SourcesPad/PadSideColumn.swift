import SwiftUI
import UIKit

/// Room at the right edge of the window for a column of round buttons, below the clock and the signal that the
/// system shows there on a screen that is about as wide as it is high.
struct PadSideColumn: Equatable, Sendable {
    /// From the top of the window to the first button.
    var top: CGFloat
    /// From the right edge of the window to the buttons.
    var trailing: CGFloat

    /// How far the column reaches into the window.
    var width: CGFloat { trailing + PadMetrics.mapButtonSize }
}

extension View {
    /// Tells where the system leaves room for a side column in this view, which has to fill the window.
    func onSideColumnChange(_ action: @escaping (PadSideColumn?) -> Void) -> some View {
        background { PadSideColumnReader(action: action).accessibilityHidden(true) }
    }
}

private struct PadSideColumnReader: UIViewRepresentable {
    let action: (PadSideColumn?) -> Void

    func makeUIView(context: Context) -> PadSideColumnView { PadSideColumnView() }

    func updateUIView(_ view: PadSideColumnView, context: Context) { view.action = action }
}

/// Follows the place that the system gives to a bar at the right edge.
private final class PadSideColumnView: UIView {
    var action: ((PadSideColumn?) -> Void)?
    private var told: PadSideColumn?
    /// Stands where the bar would. When the system moves the bar, this view is laid out again.
    private let bar = UIView()

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        guard #available(iOS 27.1, *) else { return }
        bar.isHidden = true
        bar.translatesAutoresizingMaskIntoConstraints = false
        addSubview(bar)
        let place = layoutGuide(for: .bar(onEdge: UIRectEdge.right, extent: PadMetrics.mapButtonSize))
        NSLayoutConstraint.activate([
            bar.topAnchor.constraint(equalTo: place.topAnchor),
            bar.bottomAnchor.constraint(equalTo: place.bottomAnchor),
            bar.leftAnchor.constraint(equalTo: place.leftAnchor),
            bar.rightAnchor.constraint(equalTo: place.rightAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        let column = column
        guard column != told else { return }
        told = column
        // Layout can run while SwiftUI updates its views, when no state may change.
        Task { [action] in action?(column) }
    }

    /// The bar, where it fits beside the safe area. Elsewhere it would take room from the map.
    private var column: PadSideColumn? {
        guard bar.frame.width > 0, bar.frame.minX >= bounds.maxX - safeAreaInsets.right else { return nil }
        return PadSideColumn(top: bar.frame.minY, trailing: bounds.maxX - bar.frame.maxX)
    }
}
