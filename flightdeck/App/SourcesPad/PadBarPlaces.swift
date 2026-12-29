import FlightDeckKit
import SwiftUI
import UIKit

/// From the edges of the window to where the system puts bars, which may lie outside of the safe area.
struct PadBarPlaces: Equatable, Sendable {
    var top: CGFloat
    var left: CGFloat
    var bottom: CGFloat
    var right: CGFloat
    /// Where the buttons of the map stand when there is room for them below the status at the side.
    var sideColumn: PadSideColumn?
}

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
    /// Tells where the system puts bars in this view, which has to fill the window.
    func onBarPlacesChange(_ action: @escaping (PadBarPlaces?) -> Void) -> some View {
        background { PadBarPlacesReader(action: action).accessibilityHidden(true) }
    }
}

private struct PadBarPlacesReader: UIViewRepresentable {
    let action: (PadBarPlaces?) -> Void

    func makeUIView(context: Context) -> PadBarPlacesView { PadBarPlacesView() }

    func updateUIView(_ view: PadBarPlacesView, context: Context) { view.action = action }
}

/// Follows the places that the system gives to bars at the edges.
private final class PadBarPlacesView: UIView {
    var action: ((PadBarPlaces?) -> Void)?
    private var told: PadBarPlaces?
    /// Stand where bars would. When the system moves a bar, this view is laid out again.
    private let top = UIView()
    private let left = UIView()
    private let bottom = UIView()
    private let right = UIView()

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        guard #available(iOS 27.1, *) else { return }
        for (edge, bar) in [(UIRectEdge.top, top), (.left, left), (.bottom, bottom), (.right, right)] {
            bar.isHidden = true
            bar.translatesAutoresizingMaskIntoConstraints = false
            addSubview(bar)
            let place = layoutGuide(for: .bar(onEdge: edge, extent: PadMetrics.mapButtonSize))
            NSLayoutConstraint.activate([
                bar.topAnchor.constraint(equalTo: place.topAnchor),
                bar.bottomAnchor.constraint(equalTo: place.bottomAnchor),
                bar.leftAnchor.constraint(equalTo: place.leftAnchor),
                bar.rightAnchor.constraint(equalTo: place.rightAnchor),
            ])
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        let places = places
        guard places != told else { return }
        told = places
        // Layout can run while SwiftUI updates its views, when no state may change.
        Task { [action] in action?(places) }
    }

    private var places: PadBarPlaces? {
        guard bounds.width > 0, right.frame.width > 0 else { return nil }
        return PadBarPlaces(
            top: top.frame.minY, left: left.frame.minX, bottom: bounds.maxY - bottom.frame.maxY,
            right: bounds.maxX - right.frame.maxX, sideColumn: sideColumn
        )
    }

    /// The bar at the right, where it fits beside the safe area. Elsewhere it would take room from the map. The
    /// buttons keep the margin from the status above them, as in Apple Maps.
    private var sideColumn: PadSideColumn? {
        guard right.frame.minX >= bounds.maxX - safeAreaInsets.right else { return nil }
        return PadSideColumn(
            top: right.frame.minY + MapControlMargin.standard, trailing: bounds.maxX - right.frame.maxX
        )
    }
}
