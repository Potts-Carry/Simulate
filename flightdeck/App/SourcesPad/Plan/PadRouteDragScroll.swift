import FlightDeckKit
import UIKit

/// Brings the rest of the route into view while a chip is held at the edge of what is seen of it.
@MainActor
final class PadRouteDragScroll: NSObject {
    private weak var finger: UIGestureRecognizer?
    private weak var container: PadRouteInputContainerView?
    /// The page that the field stands on.
    private weak var page: UIScrollView?
    private let onScroll: (CGPoint) -> Void
    private var link: CADisplayLink?
    /// Where the chip was lifted, until it has clearly been moved. Chips of the last row stand at the edge already.
    private var start: CGPoint?

    init(
        finger: UIGestureRecognizer, container: PadRouteInputContainerView, onScroll: @escaping (CGPoint) -> Void
    ) {
        self.finger = finger
        self.container = container
        self.onScroll = onScroll
        start = finger.location(in: container)
        page = sequence(first: container.superview, next: { $0?.superview })
            .lazy.compactMap { $0 as? UIScrollView }.first
        super.init()
        let link = CADisplayLink(target: self, selector: #selector(step(_:)))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    /// The display link holds on to this object until then.
    func stop() {
        link?.invalidate()
        link = nil
    }

    /// The part of the field that is seen, in its own coordinates.
    var seen: CGRect {
        guard let container else { return .zero }
        guard let page else { return container.bounds }
        let part = container.bounds.intersection(container.convert(seenPage(page), from: page))
        return part.isNull ? container.bounds : part
    }

    private func seenPage(_ page: UIScrollView) -> CGRect {
        var covered = page.adjustedContentInset
        // Rows are seen beside the home indicator as well. Only the keyboard covers them.
        if covered.bottom <= (page.window?.safeAreaInsets.bottom ?? 0) { covered.bottom = 0 }
        return page.bounds.inset(by: covered)
    }

    @objc private func step(_ link: CADisplayLink) {
        guard let finger, let container, container.window != nil else { return stop() }
        let point = finger.location(in: container)
        if let start {
            guard hypot(point.x - start.x, point.y - start.y) > Self.leastMove else { return }
            self.start = nil
        }
        let seen = seen
        let speed = RouteFieldScroll.speed(finger: point.y, seen: seen.minY ... max(seen.maxY, seen.minY))
        guard speed != 0 else { return }
        let rows = container.rows
        let move = RouteFieldScroll.move(
            by: speed * (link.targetTimestamp - link.timestamp),
            hidden: RouteFieldScroll.Hidden(
                pageAbove: seen.minY - container.bounds.minY, pageBelow: container.bounds.maxY - seen.maxY,
                rowsAbove: rows.contentOffset.y,
                rowsBelow: rows.contentSize.height - rows.bounds.height - rows.contentOffset.y
            )
        )
        guard move.page != 0 || move.rows != 0 else { return }
        page?.contentOffset.y += move.page
        rows.contentOffset.y += move.rows
        onScroll(finger.location(in: container))
    }

    private static let leastMove: CGFloat = 10
}
