import FlightDeckKit
import SwiftUI
import UIKit

/// Holds the chips and, as their sibling, the text field.
final class PadRouteInputContainerView: UIView {
    let chipLayout = PadRouteChipLayout()
    private(set) lazy var collectionView: UICollectionView = {
        let view = UICollectionView(frame: .zero, collectionViewLayout: chipLayout)
        view.backgroundColor = .clear
        view.isScrollEnabled = false
        view.showsHorizontalScrollIndicator = false
        view.showsVerticalScrollIndicator = false
        view.keyboardDismissMode = .none
        view.dragInteractionEnabled = false
        view.allowsFocus = false
        view.remembersLastFocusedIndexPath = false
        return view
    }()

    let textField = PadAsciiBackspaceTextField()
    var autoFocusOnAppear = true
    var didDismissInitialFocus = false
    private var didPerformInitialFocus = false
    var measureGeometry: ((CGFloat) -> PadRouteInputGeometry)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .clear
        clipsToBounds = true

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

        addSubview(collectionView)
        addSubview(textField)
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
        collectionView.frame = bounds
        if chipLayout.frames != geometry.chipFrames || chipLayout.contentSize != bounds.size {
            chipLayout.frames = geometry.chipFrames
            chipLayout.contentSize = bounds.size
            chipLayout.invalidateLayout()
        }
        textField.frame = geometry.fieldFrame
    }
}

/// Route points as chips with a text field between or after them.
struct PadRouteInputField: UIViewRepresentable {
    let waypoints: [FlightPlanWaypoint]
    let activeWaypointIndex: Int
    let autoFocusOnAppear: Bool
    /// Part of the value so that a change of text size reaches the UIKit fonts.
    let typeSize: DynamicTypeSize
    let placeholder: String
    @Binding var selectedIndex: Int?
    @Binding var insertionIndex: Int
    @Binding var draft: String
    let onReorder: ([FlightPlanWaypoint]) -> Void
    let onDeleteAt: (Int) -> Void
    let onCommitTokens: ([String]) -> Void
    let onArrowUp: () -> Bool
    let onArrowDown: () -> Bool
    let onTabComplete: () -> Void
    let onReturnKey: () -> Bool
    let onEscapeKey: () -> Bool
    let onUndoRoute: () -> Void
    let onRedoRoute: () -> Void
    let onRejectNonAscii: () -> Void

    func makeCoordinator() -> PadRouteInputCoordinator {
        PadRouteInputCoordinator(parent: self)
    }

    func makeUIView(context: Context) -> PadRouteInputContainerView {
        let container = PadRouteInputContainerView()
        let coordinator = context.coordinator
        coordinator.attach(to: container)
        container.autoFocusOnAppear = autoFocusOnAppear
        coordinator.describeEntry()
        return container
    }

    func updateUIView(_ container: PadRouteInputContainerView, context: Context) {
        let coordinator = context.coordinator
        container.autoFocusOnAppear = autoFocusOnAppear
        let sizeChanged = coordinator.parent.typeSize != typeSize
        let chipsChanged = sizeChanged
            || coordinator.shownWaypoints != waypoints
            || coordinator.shownActiveIndex != activeWaypointIndex
            || coordinator.shownSelectedIndex != selectedIndex
        let insertionChanged = coordinator.shownInsertionIndex != insertionIndex
        coordinator.parent = self
        coordinator.shownInsertionIndex = insertionIndex
        if sizeChanged { coordinator.refreshMetrics() }

        if container.textField.text != draft {
            container.textField.text = draft
            let end = container.textField.endOfDocument
            container.textField.selectedTextRange = container.textField.textRange(from: end, to: end)
        }

        if chipsChanged && !coordinator.isDragging {
            coordinator.showRoute(in: container)
        } else if insertionChanged && !coordinator.isDragging {
            container.setNeedsLayout()
            container.layoutIfNeeded()
        } else {
            container.setNeedsLayout()
        }
        coordinator.describeEntry()
    }

    func sizeThatFits(
        _ proposal: ProposedViewSize, uiView: PadRouteInputContainerView, context: Context
    ) -> CGSize? {
        let proposed = proposal.width ?? max(uiView.bounds.width, 460)
        let width = proposed.isFinite && proposed > 80 ? proposed : 460
        let geometry = context.coordinator.geometry(
            forWidth: width,
            waypoints: waypoints,
            selectedIndex: selectedIndex,
            insertionIndex: insertionIndex,
            draft: draft
        )
        // The field does not scroll, so it has to be as high as the whole route.
        return CGSize(width: width, height: geometry.totalHeight)
    }
}

/// Connects the UIKit chips and text field with ``PadRouteFlowEditor``.
@MainActor
final class PadRouteInputCoordinator: NSObject {
    var parent: PadRouteInputField
    weak var container: PadRouteInputContainerView?
    /// What the chips show. Differs from the parent while a chip is dragged.
    var shownWaypoints: [FlightPlanWaypoint]
    var shownActiveIndex: Int
    var shownSelectedIndex: Int?
    var shownInsertionIndex: Int
    private(set) var metrics = PadRouteChipMetrics()
    var drag: PadRouteChipDrag?

    var isDragging: Bool { drag != nil }

    var clampedInsertionIndex: Int {
        min(max(parent.insertionIndex, 0), shownWaypoints.count)
    }

    init(parent: PadRouteInputField) {
        self.parent = parent
        shownWaypoints = parent.waypoints
        shownActiveIndex = parent.activeWaypointIndex
        shownSelectedIndex = parent.selectedIndex
        shownInsertionIndex = parent.insertionIndex
    }

    func attach(to container: PadRouteInputContainerView) {
        self.container = container
        let collectionView = container.collectionView
        collectionView.dataSource = self
        collectionView.delegate = self
        collectionView.register(PadRouteChipCell.self, forCellWithReuseIdentifier: PadRouteChipCell.reuseId)

        let reorderPress = UILongPressGestureRecognizer(target: self, action: #selector(handleReorder(_:)))
        reorderPress.minimumPressDuration = 0.16
        reorderPress.allowableMovement = 12
        reorderPress.delegate = self
        collectionView.addGestureRecognizer(reorderPress)

        let backgroundTap = UITapGestureRecognizer(target: self, action: #selector(handleBackgroundTap(_:)))
        backgroundTap.cancelsTouchesInView = false
        container.addGestureRecognizer(backgroundTap)

        container.measureGeometry = { [weak self] width in
            self?.geometry(forWidth: width)
                ?? PadRouteInputGeometry(
                    containerWidth: width, chipWidths: [], insertionIndex: 0,
                    entryWidth: 0, placeholderWidth: 0, rowHeight: PadStyle.target
                )
        }
        connect(container.textField)
        refreshMetrics()
    }

    private func connect(_ field: PadAsciiBackspaceTextField) {
        field.delegate = self
        field.onDeleteWhenEmpty = { [weak self] in self?.handleEmptyBackspace() }
        field.onRejectNonAscii = { [weak self] in self?.parent.onRejectNonAscii() }
        field.onTextEdited = { [weak self] updated in self?.parent.draft = updated }
        field.onMoveArrowLeft = { [weak self] in self?.handleArrowLeft() ?? false }
        field.onMoveArrowRight = { [weak self] in self?.handleArrowRight() ?? false }
        field.onMoveArrowUp = { [weak self] in self?.parent.onArrowUp() ?? false }
        field.onMoveArrowDown = { [weak self] in self?.parent.onArrowDown() ?? false }
        field.onTabKey = { [weak self] in self?.parent.onTabComplete() }
        field.onEscapeKey = { [weak self, weak field] in
            if self?.parent.onEscapeKey() == false {
                field?.resignFirstResponder()
            }
        }
        field.onUndoRoute = { [weak self] in self?.parent.onUndoRoute() }
        field.onRedoRoute = { [weak self] in self?.parent.onRedoRoute() }
    }

    /// Shows the route as the parent has it.
    func showRoute(in container: PadRouteInputContainerView) {
        shownWaypoints = parent.waypoints
        shownActiveIndex = parent.activeWaypointIndex
        shownSelectedIndex = parent.selectedIndex
        container.setNeedsLayout()
        container.layoutIfNeeded()
        container.collectionView.reloadData()
    }

    func refreshMetrics() {
        metrics = PadRouteChipMetrics()
        container?.textField.font = metrics.entryFont
    }

    // MARK: - Geometry

    func geometry(forWidth width: CGFloat) -> PadRouteInputGeometry {
        geometry(
            forWidth: width,
            waypoints: shownWaypoints,
            selectedIndex: shownSelectedIndex,
            insertionIndex: parent.insertionIndex,
            draft: parent.draft
        )
    }

    func geometry(
        forWidth width: CGFloat,
        waypoints: [FlightPlanWaypoint],
        selectedIndex: Int?,
        insertionIndex: Int,
        draft: String
    ) -> PadRouteInputGeometry {
        PadRouteInputGeometry(
            containerWidth: width,
            chipWidths: waypoints.enumerated().map { index, waypoint in
                metrics.chipWidth(for: waypoint, showsRemove: index == selectedIndex)
            },
            insertionIndex: insertionIndex,
            entryWidth: metrics.entryWidth(of: draft),
            placeholderWidth: metrics.entryWidth(of: parent.placeholder),
            rowHeight: metrics.rowHeight
        )
    }

    // MARK: - Words

    /// Tells what typing does at the present insertion index.
    func describeEntry() {
        guard let field = container?.textField else { return }
        let waypoints = parent.waypoints
        let index = min(max(parent.insertionIndex, 0), waypoints.count)
        if index < waypoints.count {
            field.attributedPlaceholder = nil
            field.accessibilityLabel = "Add a point before \(waypoints[index].ident)"
        } else {
            field.attributedPlaceholder = NSAttributedString(
                string: parent.placeholder,
                attributes: [.foregroundColor: PadTheme.uiLabel, .font: metrics.entryFont]
            )
            field.accessibilityLabel = waypoints.isEmpty ? "Route" : "Add a point to the end of the route"
        }
        field.accessibilityHint = "Type identifiers with spaces between them. For an altitude, add @ and the feet."
    }

    // MARK: - Chips

    func state(at index: Int) -> PadRouteChipState {
        PadRouteChipState(
            index: index,
            activeIndex: shownActiveIndex,
            selectedIndex: shownSelectedIndex,
            count: shownWaypoints.count
        )
    }

    private func move(from index: Int, by offset: Int) -> (() -> Void)? {
        let target = index + offset
        guard shownWaypoints.indices.contains(target) else { return nil }
        return { [weak self] in
            guard let self, shownWaypoints.indices.contains(index), shownWaypoints.indices.contains(target) else {
                return
            }
            var reordered = shownWaypoints
            reordered.swapAt(index, target)
            parent.onReorder(reordered)
        }
    }

    @objc private func handleBackgroundTap(_ recognizer: UITapGestureRecognizer) {
        guard let container else { return }
        let point = recognizer.location(in: container.collectionView)
        guard container.collectionView.indexPathForItem(at: point) == nil else { return }
        parent.selectedIndex = nil
        parent.insertionIndex = insertionIndex(at: point, frames: container.chipLayout.frames)
        container.textField.becomeFirstResponder()
    }

    private func insertionIndex(at point: CGPoint, frames: [CGRect]) -> Int {
        guard let first = frames.first else { return Int.max }
        let row = frames.enumerated().filter { $0.element.minY <= point.y && point.y < $0.element.maxY }
        if let next = row.first(where: { point.x < $0.element.midX }) {
            return next.offset
        }
        if let last = row.last {
            return last.offset + 1 >= frames.count ? Int.max : last.offset + 1
        }
        return point.y < first.minY ? 0 : Int.max
    }

    // MARK: - Keys

    private func handleArrowLeft() -> Bool {
        parent.selectedIndex = nil
        guard (container?.textField.text ?? "").isEmpty else { return false }
        let current = clampedInsertionIndex
        if current > 0 {
            parent.insertionIndex = current - 1
        }
        return true
    }

    private func handleArrowRight() -> Bool {
        parent.selectedIndex = nil
        guard (container?.textField.text ?? "").isEmpty else { return false }
        let current = clampedInsertionIndex
        if current < shownWaypoints.count {
            let next = current + 1
            parent.insertionIndex = next >= shownWaypoints.count ? Int.max : next
        }
        return true
    }

    private func handleEmptyBackspace() {
        if let selected = parent.selectedIndex, shownWaypoints.indices.contains(selected) {
            parent.onDeleteAt(selected)
            return
        }
        let previous = clampedInsertionIndex - 1
        if shownWaypoints.indices.contains(previous) {
            parent.onDeleteAt(previous)
        }
    }
}

// MARK: - Collection view

extension PadRouteInputCoordinator: UICollectionViewDataSource, UICollectionViewDelegate {
    func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int {
        shownWaypoints.count
    }

    func collectionView(
        _ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath
    ) -> UICollectionViewCell {
        let cell = collectionView.dequeueReusableCell(
            withReuseIdentifier: PadRouteChipCell.reuseId, for: indexPath
        )
        let index = indexPath.item
        guard let chip = cell as? PadRouteChipCell, shownWaypoints.indices.contains(index) else { return cell }
        chip.configure(
            waypoint: shownWaypoints[index],
            state: state(at: index),
            position: "Point \(index + 1) of \(shownWaypoints.count)",
            metrics: metrics,
            isDragged: index == drag?.index,
            actions: PadRouteChipCell.Actions(
                remove: { [weak self] in
                    guard let self, !isDragging else { return }
                    parent.onDeleteAt(index)
                },
                moveEarlier: move(from: index, by: -1),
                moveLater: move(from: index, by: 1)
            )
        )
        return chip
    }

    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        guard shownWaypoints.indices.contains(indexPath.item) else { return }
        parent.selectedIndex = parent.selectedIndex == indexPath.item ? nil : indexPath.item
    }
}

// MARK: - Text field

extension PadRouteInputCoordinator: UITextFieldDelegate {
    func textField(
        _ textField: UITextField,
        shouldChangeCharactersIn range: NSRange,
        replacementString string: String
    ) -> Bool {
        let current = textField.text ?? ""
        guard let editedRange = Range(range, in: current) else { return false }
        guard let normalized = RouteAsciiInput.normalized(
            current.replacingCharacters(in: editedRange, with: string)
        ) else {
            parent.onRejectNonAscii()
            return false
        }
        defer { container?.setNeedsLayout() }

        if normalized.contains(" ") {
            commitFinishedWords(in: normalized, of: textField)
            return false
        }

        let inserted = RouteAsciiInput.normalized(string) ?? ""
        textField.text = normalized
        parent.draft = normalized
        let offset = min(range.location + inserted.utf16.count, normalized.utf16.count)
        if let caret = textField.position(from: textField.beginningOfDocument, offset: offset) {
            textField.selectedTextRange = textField.textRange(from: caret, to: caret)
        }
        return false
    }

    /// A space ends a word: every finished word is added to the route and the rest stays in the field.
    private func commitFinishedWords(in text: String, of textField: UITextField) {
        let words = RouteAsciiInput.words(from: text)
        let finished: [String]
        let rest: String
        if text.hasSuffix(" ") {
            finished = words
            rest = ""
        } else {
            finished = Array(words.dropLast())
            rest = words.last ?? ""
        }
        textField.text = rest
        parent.draft = rest
        if !finished.isEmpty {
            parent.onCommitTokens(finished)
        }
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        if !parent.onReturnKey() {
            container?.didDismissInitialFocus = true
            textField.resignFirstResponder()
        }
        return false
    }

    func textFieldDidEndEditing(_ textField: UITextField) {
        if container?.window != nil {
            container?.didDismissInitialFocus = true
        }
    }
}
