import FlightDeckKit
import UIKit

/// One drag of a chip to another place in the route.
@MainActor
final class PadRouteChipDrag {
    let startIndex: Int
    /// Route when the chip was lifted. The panel or another device can change it during the drag.
    let startIdents: [String]
    /// Place the chip would get if it were dropped.
    var index: Int
    let touchOffset: CGPoint
    /// Copy of the chip that follows the finger.
    let floatingChip: PadRouteChipView
    let scroll: PadRouteDragScroll
    var lastMoveAt: CFTimeInterval

    init(
        index: Int, idents: [String], touchOffset: CGPoint, floatingChip: PadRouteChipView,
        scroll: PadRouteDragScroll
    ) {
        startIndex = index
        startIdents = idents
        self.index = index
        self.touchOffset = touchOffset
        self.floatingChip = floatingChip
        self.scroll = scroll
        lastMoveAt = CACurrentMediaTime()
    }
}

extension PadRouteInputCoordinator: UIGestureRecognizerDelegate {
    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        guard let collectionView = container?.collectionView,
              let indexPath = collectionView.indexPathForItem(at: touch.location(in: collectionView)),
              let cell = collectionView.cellForItem(at: indexPath) as? PadRouteChipCell else {
            return false
        }
        return !cell.isPointInRemoveButton(touch.location(in: cell))
    }

    @objc func handleReorder(_ recognizer: UILongPressGestureRecognizer) {
        guard let container else { return }
        let point = recognizer.location(in: container)
        switch recognizer.state {
        case .began: beginDrag(at: point, of: recognizer, in: container)
        case .changed: continueDrag(at: point, in: container)
        case .ended, .cancelled, .failed: endDrag(in: container)
        default: break
        }
    }

    private func beginDrag(
        at point: CGPoint, of recognizer: UIGestureRecognizer, in container: PadRouteInputContainerView
    ) {
        let place = container.convert(point, to: container.collectionView)
        guard drag == nil,
              let index = container.collectionView.indexPathForItem(at: place)?.item,
              shownWaypoints.indices.contains(index),
              container.chipLayout.frames.indices.contains(index) else {
            return
        }
        let frame = container.convert(container.chipLayout.frames[index], from: container.collectionView)
        container.kept = nil
        container.clipsToBounds = false

        var lifted = state(at: index)
        lifted.isSelected = true
        let chip = PadRouteChipView(frame: frame)
        chip.apply(waypoint: shownWaypoints[index], state: lifted, metrics: metrics, showsRemove: false)
        container.addSubview(chip)
        drag = PadRouteChipDrag(
            index: index,
            idents: shownWaypoints.map(\.ident),
            touchOffset: CGPoint(x: point.x - frame.midX, y: point.y - frame.midY),
            floatingChip: chip,
            scroll: PadRouteDragScroll(finger: recognizer, container: container) { [weak self, weak container] point in
                guard let self, let container else { return }
                continueDrag(at: point, in: container)
            }
        )
        cell(at: index, in: container)?.setGapVisible(true)

        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        animate(duration: 0.20, damping: 0.84) {
            chip.transform = CGAffineTransform(scaleX: 1.045, y: 1.045)
        }
    }

    private func continueDrag(at point: CGPoint, in container: PadRouteInputContainerView) {
        guard let drag else { return }
        // All of the chip stays where the route is seen, also with the finger on the keyboard.
        let halfHeight = drag.floatingChip.bounds.height / 2
        let seen = drag.scroll.seen.insetBy(dx: 0, dy: halfHeight)
        guard !seen.isNull else { return }
        let center = CGPoint(
            x: point.x - drag.touchOffset.x,
            y: min(max(point.y - drag.touchOffset.y, seen.minY), seen.maxY)
        )
        drag.floatingChip.center = center

        // Chips that are still moving would otherwise swap back and forth under the finger.
        let now = CACurrentMediaTime()
        guard now - drag.lastMoveAt > 0.06 else { return }
        let source = drag.index
        let place = container.convert(center, to: container.collectionView)
        let target = dropIndex(for: place, from: source, frames: container.chipLayout.frames)
        guard target != source else { return }
        drag.lastMoveAt = now
        drag.index = target

        let moved = shownWaypoints.remove(at: source)
        shownWaypoints.insert(moved, at: target)
        if let selected = shownSelectedIndex {
            if selected == source {
                shownSelectedIndex = target
            } else if source < selected && selected <= target {
                shownSelectedIndex = selected - 1
            } else if target <= selected && selected < source {
                shownSelectedIndex = selected + 1
            }
        }

        let updated = geometry(forWidth: container.bounds.width)
        container.place(updated, isAnimated: true)
        UISelectionFeedbackGenerator().selectionChanged()
        animate(duration: 0.28, damping: 0.84) {
            container.collectionView.performBatchUpdates {
                container.collectionView.moveItem(
                    at: IndexPath(item: source, section: 0), to: IndexPath(item: target, section: 0)
                )
            }
            container.textField.frame = updated.fieldFrame
        }
    }

    private func endDrag(in container: PadRouteInputContainerView) {
        guard let drag else { return }
        drag.scroll.stop()
        let index = drag.index
        let reordered = shownWaypoints
        let chip = drag.floatingChip

        let settle = { [weak self, weak container] in
            chip.removeFromSuperview()
            guard let self, let container else { return }
            self.drag = nil
            container.clipsToBounds = true
            container.kept = .chip(index)
            cell(at: index, in: container)?.setGapVisible(false)
            if index != drag.startIndex, parent.waypoints.map(\.ident) == drag.startIdents {
                UIImpactFeedbackGenerator(style: .soft).impactOccurred()
                parent.onReorder(reordered)
                // The chips keep their place in the route for the remove and move actions.
                container.collectionView.reloadData()
            } else {
                showRoute(in: container)
            }
        }

        guard container.chipLayout.frames.indices.contains(index) else {
            settle()
            return
        }
        let frame = container.convert(container.chipLayout.frames[index], from: container.collectionView)
        animate(duration: 0.22, damping: 0.88) {
            chip.transform = .identity
            chip.frame = frame
        } completion: {
            settle()
        }
    }

    private func animate(
        duration: TimeInterval, damping: CGFloat,
        _ changes: @escaping () -> Void, completion: (() -> Void)? = nil
    ) {
        UIView.animate(
            withDuration: duration,
            delay: 0,
            usingSpringWithDamping: damping,
            initialSpringVelocity: 0.2,
            options: [.beginFromCurrentState, .allowUserInteraction],
            animations: changes,
            completion: { _ in completion?() }
        )
    }

    private func cell(at index: Int, in container: PadRouteInputContainerView) -> PadRouteChipCell? {
        container.collectionView.cellForItem(at: IndexPath(item: index, section: 0)) as? PadRouteChipCell
    }

    /// Nearest place in the row under the chip, the end below all rows, or the nearest place at all.
    private func dropIndex(for point: CGPoint, from source: Int, frames: [CGRect]) -> Int {
        if let last = frames.last, point.y >= last.maxY { return frames.count - 1 }
        let row = frames.enumerated().filter { $0.element.minY <= point.y && point.y < $0.element.maxY }
        if !row.isEmpty {
            // The present place wins a near tie, or the chip would flicker between two places.
            let nearest = row.min { first, second in
                distance(from: point, to: first, source: source) < distance(from: point, to: second, source: source)
            }
            return nearest?.offset ?? source
        }
        let nearest = frames.enumerated().min { first, second in
            spread(from: point, to: first.element) < spread(from: point, to: second.element)
        }
        return nearest?.offset ?? source
    }

    private func distance(
        from point: CGPoint, to place: (offset: Int, element: CGRect), source: Int
    ) -> CGFloat {
        abs(point.x - place.element.midX) + (place.offset == source ? 0 : 8)
    }

    /// Weighs height more, so that a chip dropped beside the rows goes to the row it is level with.
    private func spread(from point: CGPoint, to frame: CGRect) -> CGFloat {
        abs(point.y - frame.midY) * 2.2 + abs(point.x - frame.midX)
    }
}
