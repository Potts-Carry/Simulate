import FlightDeckKit
import UIKit

/// Holds the chips and, as their sibling, the text field. A route that is higher than the field scrolls in it.
final class PadRouteInputContainerView: UIView {
    /// What stays in sight until the pilot scrolls to something else.
    enum Kept: Equatable {
        case entry
        case chip(Int)
    }

    let chipLayout = PadRouteChipLayout()
    private(set) lazy var collectionView: UICollectionView = {
        let view = UICollectionView(frame: .zero, collectionViewLayout: chipLayout)
        view.backgroundColor = .clear
        // It is as high as the route. The view around it scrolls, together with the text field.
        view.isScrollEnabled = false
        view.showsHorizontalScrollIndicator = false
        view.showsVerticalScrollIndicator = false
        view.keyboardDismissMode = .none
        view.dragInteractionEnabled = false
        view.allowsFocus = false
        view.remembersLastFocusedIndexPath = false
        return view
    }()

    let rows = UIScrollView()
    let textField = PadAsciiBackspaceTextField()
    var autoFocusOnAppear = true
    var didDismissInitialFocus = false
    var kept: Kept?
    /// Lifts a chip.
    weak var reorderPress: UILongPressGestureRecognizer?
    private var didPerformInitialFocus = false
    var measureGeometry: ((CGFloat) -> PadRouteInputGeometry)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .clear
        clipsToBounds = true

        rows.backgroundColor = .clear
        rows.contentInsetAdjustmentBehavior = .never
        rows.keyboardDismissMode = .none
        rows.scrollsToTop = false
        rows.showsHorizontalScrollIndicator = false
        rows.indicatorStyle = .white
        rows.delegate = self

        textField.textColor = PadTheme.uiValue
        textField.tintColor = PadTheme.uiAccent
        textField.keyboardType = .asciiCapable
        textField.autocapitalizationType = .allCharacters
        textField.autocorrectionType = .no
        textField.spellCheckingType = .no
        textField.smartQuotesType = .no
        textField.smartDashesType = .no
        textField.smartInsertDeleteType = .no
        textField.returnKeyType = .done

        rows.addSubview(collectionView)
        rows.addSubview(textField)
        addSubview(rows)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        return nil
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window != nil, autoFocusOnAppear, !didPerformInitialFocus else { return }
        didPerformInitialFocus = true
        DispatchQueue.main.async { [weak self] in
            self?.focusTextFieldAtEnd()
        }
        // The sheet that hosts the field can take the keyboard away while it is still arriving.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { [weak self] in
            self?.focusTextFieldAtEnd()
        }
    }

    private func focusTextFieldAtEnd() {
        guard window != nil, autoFocusOnAppear, !didDismissInitialFocus else { return }
        if !textField.isFirstResponder {
            textField.becomeFirstResponder()
        }
        let end = textField.endOfDocument
        textField.selectedTextRange = textField.textRange(from: end, to: end)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let geometry = measureGeometry?(bounds.width) else { return }
        let isResized = rows.frame != bounds
        rows.frame = bounds
        place(geometry)
        textField.frame = geometry.fieldFrame
        keepInSight(geometry, animated: !isResized && window != nil)
        if isResized, rows.isScrollEnabled { rows.flashScrollIndicators() }
    }

    /// Gives the chips their places. A change that is animated tells the chips itself.
    func place(_ geometry: PadRouteInputGeometry, isAnimated: Bool = false) {
        let size = CGSize(width: bounds.width, height: max(geometry.totalHeight, bounds.height))
        if rows.contentSize != size { rows.contentSize = size }
        rows.isScrollEnabled = geometry.totalHeight > bounds.height + 1
        // A swipe that scrolls often begins with the finger at rest. Where nothing scrolls, a swipe that begins on a
        // chip moves the sheet, so that a chip has to come up at once.
        reorderPress?.minimumPressDuration = rows.isScrollEnabled ? 0.25 : 0.16
        collectionView.frame = CGRect(origin: .zero, size: size)
        if chipLayout.frames != geometry.chipFrames || chipLayout.contentSize != size {
            chipLayout.frames = geometry.chipFrames
            chipLayout.contentSize = size
            if !isAnimated { chipLayout.invalidateLayout() }
        }
    }

    private func keepInSight(_ geometry: PadRouteInputGeometry, animated: Bool) {
        let row: CGRect
        switch kept {
        case .entry: row = geometry.fieldFrame
        case let .chip(index) where geometry.chipFrames.indices.contains(index): row = geometry.chipFrames[index]
        case .chip, nil: return
        }
        let offset = RouteFieldScroll.offset(
            showing: Double(row.minY) ... Double(row.maxY), from: rows.contentOffset.y,
            height: rows.bounds.height, total: rows.contentSize.height
        )
        guard abs(offset - rows.contentOffset.y) > 0.5 else { return }
        rows.setContentOffset(CGPoint(x: 0, y: offset), animated: animated)
    }
}

extension PadRouteInputContainerView: UIScrollViewDelegate {
    func scrollViewWillBeginDragging(_ scrollView: UIScrollView) {
        kept = nil
    }
}

extension PadRouteInputCoordinator {
    /// Decides what of a long route has to be in sight once the field shows `next`: what the pilot has just worked on.
    func follow(_ next: PadRouteInputField, in container: PadRouteInputContainerView) {
        let count = next.waypoints.count
        let entry = min(max(next.insertionIndex, 0), count)
        if let selected = next.selectedIndex, selected != shownSelectedIndex {
            container.kept = .chip(selected)
        } else if next.insertionIndex != shownInsertionIndex || next.draft != parent.draft
            || next.draft != container.textField.text {
            container.kept = .entry
        } else if let changed = RouteFieldScroll.firstChange(
            from: shownWaypoints.map(\.ident), to: next.waypoints.map(\.ident)
        ) {
            container.kept = changed == entry ? .entry : .chip(min(changed, count - 1))
        }
    }
}
