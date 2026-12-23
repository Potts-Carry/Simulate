import FlightDeckKit
import UIKit

/// How a route point stands in the flight.
struct PadRouteChipState: Equatable {
    let isActive: Bool
    let isPassed: Bool
    var isSelected: Bool

    /// The first leg starts at the first point, so no point is passed before the second leg.
    init(index: Int, activeIndex: Int, selectedIndex: Int?, count: Int) {
        let target = count >= 2 ? min(max(activeIndex, 1), count - 1) : max(activeIndex, 0)
        isActive = index == activeIndex
        isPassed = count >= 2 && index + 1 < target && index != activeIndex
        isSelected = index == selectedIndex
    }
}

/// Drawing of one route point: a line symbol, the identifier and its altitude limit.
///
/// Selection changes the fill; progress along the route changes the ink. The active point also
/// swaps its symbol for an arrow, so it can be told apart without seeing magenta.
final class PadRouteChipView: UIView {
    private let body = UIView()
    private let symbol = UIImageView()
    private let label = UILabel()
    private let removeButton = UIButton(type: .system)
    private var metrics = PadRouteChipMetrics()
    var onRemove: (() -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        body.layer.cornerRadius = PadStyle.controlRadius
        body.layer.cornerCurve = .continuous
        body.isUserInteractionEnabled = false
        symbol.contentMode = .center
        label.adjustsFontSizeToFitWidth = true
        label.minimumScaleFactor = 0.6
        label.lineBreakMode = .byTruncatingMiddle
        removeButton.contentHorizontalAlignment = .trailing
        removeButton.addTarget(self, action: #selector(handleRemove), for: .touchUpInside)
        addSubview(body)
        body.addSubview(symbol)
        body.addSubview(label)
        addSubview(removeButton)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        return nil
    }

    func apply(
        waypoint: FlightPlanWaypoint, state: PadRouteChipState, metrics: PadRouteChipMetrics, showsRemove: Bool
    ) {
        self.metrics = metrics
        let ink: UIColor
        let quietInk: UIColor
        if state.isSelected {
            body.backgroundColor = PadTheme.uiAccent
            ink = PadTheme.uiBackground
            quietInk = PadTheme.uiBackground
        } else if state.isActive {
            body.backgroundColor = PadTheme.uiPlan.withAlphaComponent(0.18)
            ink = PadTheme.uiPlan
            quietInk = PadTheme.uiPlan
        } else if state.isPassed {
            body.backgroundColor = PadTheme.uiControl.withAlphaComponent(0.45)
            ink = PadTheme.uiLabel
            quietInk = PadTheme.uiLabel
        } else {
            body.backgroundColor = PadTheme.uiControl
            ink = PadTheme.uiValue
            quietInk = PadTheme.uiLabel
        }
        symbol.image = UIImage(
            systemName: state.isActive ? "arrow.right" : waypoint.kind.routeSymbol,
            withConfiguration: metrics.symbolConfiguration
        )
        symbol.tintColor = quietInk
        label.attributedText = metrics.text(for: waypoint, ink: ink, limitInk: quietInk)
        removeButton.isHidden = !showsRemove
        removeButton.setImage(
            UIImage(systemName: "xmark", withConfiguration: metrics.removeConfiguration), for: .normal
        )
        removeButton.tintColor = ink
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        body.frame = bounds.insetBy(dx: 0, dy: PadRouteChipMetrics.chipInsetY)
        let padding = PadRouteChipMetrics.chipPaddingX
        let side = metrics.symbolSide
        symbol.frame = CGRect(x: padding, y: (body.bounds.height - side) / 2, width: side, height: side)
        let textX = symbol.frame.maxX + PadRouteChipMetrics.symbolGap
        let trailing = removeButton.isHidden ? padding : metrics.removeWidth
        label.frame = CGRect(
            x: textX, y: 0, width: max(body.bounds.width - textX - trailing, 0), height: body.bounds.height
        )
        // Full-height target that is wider than the symbol it shows.
        let removeTarget = max(PadStyle.target, metrics.removeWidth)
        removeButton.frame = CGRect(
            x: bounds.width - removeTarget, y: 0, width: removeTarget - padding, height: bounds.height
        )
    }

    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        if isPointInRemoveButton(point) { return removeButton }
        return super.hitTest(point, with: event)
    }

    func isPointInRemoveButton(_ point: CGPoint) -> Bool {
        guard !removeButton.isHidden, bounds.contains(point) else { return false }
        return point.x >= removeButton.frame.minX
    }

    @objc private func handleRemove() {
        onRemove?()
    }
}

/// Cell around ``PadRouteChipView`` that also leaves a gap while its point is being dragged.
final class PadRouteChipCell: UICollectionViewCell {
    static let reuseId = "PadRouteChipCell"

    struct Actions {
        let remove: () -> Void
        let moveEarlier: (() -> Void)?
        let moveLater: (() -> Void)?
    }

    private let chip = PadRouteChipView()
    private let gap = UIView()

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundConfiguration = .clear()
        gap.isHidden = true
        gap.backgroundColor = PadTheme.uiControl.withAlphaComponent(0.4)
        gap.layer.cornerRadius = PadStyle.controlRadius
        gap.layer.cornerCurve = .continuous
        contentView.addSubview(gap)
        contentView.addSubview(chip)
        isAccessibilityElement = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        return nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        chip.frame = contentView.bounds
        gap.frame = contentView.bounds.insetBy(dx: 0, dy: PadRouteChipMetrics.chipInsetY)
    }

    func isPointInRemoveButton(_ point: CGPoint) -> Bool {
        chip.isPointInRemoveButton(point)
    }

    func setGapVisible(_ visible: Bool) {
        chip.isHidden = visible
        gap.isHidden = !visible
    }

    func configure(
        waypoint: FlightPlanWaypoint,
        state: PadRouteChipState,
        position: String,
        metrics: PadRouteChipMetrics,
        isDragged: Bool,
        actions: Actions
    ) {
        chip.apply(waypoint: waypoint, state: state, metrics: metrics, showsRemove: state.isSelected)
        chip.onRemove = actions.remove
        setGapVisible(isDragged)
        describe(waypoint, state: state, position: position, actions: actions)
    }

    private func describe(
        _ waypoint: FlightPlanWaypoint, state: PadRouteChipState, position: String, actions: Actions
    ) {
        let spoken = NSMutableAttributedString(
            string: waypoint.ident, attributes: [.accessibilitySpeechSpellOut: true]
        )
        let details = [
            PadRouteWords.name(of: waypoint),
            waypoint.kind.routeTitle,
            PadRouteWords.limit(waypoint.altitudeConstraint),
            waypoint.turnType == .flyOver ? "Fly over" : "",
            waypoint.totUtcS.map { "Time on target \(FlightDeckController.clock(utcS: $0, isLocal: false))" } ?? "",
        ].filter { !$0.isEmpty }
        spoken.append(NSAttributedString(string: ", " + details.joined(separator: ", ")))
        accessibilityAttributedLabel = spoken

        let progress = state.isActive ? "Flying to this point" : (state.isPassed ? "Passed" : "")
        accessibilityValue = [position, progress].filter { !$0.isEmpty }.joined(separator: ", ")
        accessibilityTraits = state.isSelected ? [.button, .selected] : .button
        accessibilityHint = state.isSelected ? "Closes its actions" : "Shows its actions"

        var spokenActions: [UIAccessibilityCustomAction] = []
        func add(_ name: String, _ action: (() -> Void)?) {
            guard let action else { return }
            spokenActions.append(
                UIAccessibilityCustomAction(name: name) { _ in
                    action()
                    return true
                }
            )
        }
        add("Remove", actions.remove)
        add("Move earlier", actions.moveEarlier)
        add("Move later", actions.moveLater)
        accessibilityCustomActions = spokenActions
    }
}
