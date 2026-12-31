import FlightDeckKit
import UIKit

/// Fonts and sizes of the route field. Everything follows from the reader's text size, so a new
/// instance has to be made when that setting changes.
struct PadRouteChipMetrics {
    /// Between the edge of the card and the first chip.
    static let insetX: CGFloat = PadStyle.Space.medium
    static let insetY: CGFloat = PadStyle.Space.small
    static let spacing: CGFloat = PadStyle.Space.small
    /// Rows touch each other so that no tap falls between them; the chip is drawn smaller than its row.
    static let chipInsetY: CGFloat = PadStyle.Space.tight
    static let chipPaddingX: CGFloat = PadStyle.Space.medium
    static let symbolGap: CGFloat = 6

    let identFont = UIFont.pad(.body, weight: .medium)
    let limitFont = UIFont.pad(.subheadline)
    let entryFont = UIFont.pad(.body)
    let symbolConfiguration: UIImage.SymbolConfiguration
    let removeConfiguration: UIImage.SymbolConfiguration
    let symbolSide: CGFloat
    /// Room for the remove symbol, including the padding at the end of the chip.
    let removeWidth: CGFloat
    let rowHeight: CGFloat

    init() {
        let symbolFont = UIFont.pad(.footnote)
        symbolConfiguration = UIImage.SymbolConfiguration(font: symbolFont)
        removeConfiguration = UIImage.SymbolConfiguration(font: UIFont.pad(.footnote, weight: .semibold))
        symbolSide = ceil(symbolFont.lineHeight)
        removeWidth = symbolSide + Self.symbolGap + Self.chipPaddingX
        rowHeight = max(
            PadStyle.target,
            ceil(identFont.lineHeight) + PadStyle.Space.small * 2 + Self.chipInsetY * 2
        )
    }

    /// Identifier followed by what is special about crossing the point.
    func text(for waypoint: FlightPlanWaypoint, ink: UIColor, limitInk: UIColor) -> NSAttributedString {
        let text = NSMutableAttributedString(
            string: waypoint.ident, attributes: [.font: identFont, .foregroundColor: ink]
        )
        var extras = [PadRouteWords.shortLimit(waypoint.altitudeConstraint)]
        if waypoint.altitudeConstraint.isAssigned { extras.append("EFB only") }
        if waypoint.turnType == .flyOver { extras.append("fly over") }
        let extra = extras.filter { !$0.isEmpty }.joined(separator: ", ")
        if !extra.isEmpty {
            text.append(
                NSAttributedString(
                    string: "  \(extra)", attributes: [.font: limitFont, .foregroundColor: limitInk]
                )
            )
        }
        if let utcS = waypoint.totUtcS {
            let clock = NSTextAttachment()
            clock.image = UIImage(systemName: "clock", withConfiguration: symbolConfiguration)?
                .withTintColor(limitInk, renderingMode: .alwaysOriginal)
            text.append(NSAttributedString(string: "  ", attributes: [.font: limitFont]))
            text.append(NSAttributedString(attachment: clock))
            text.append(
                NSAttributedString(
                    string: " \(FlightDeckController.clock(utcS: utcS, isLocal: false))",
                    attributes: [.font: limitFont, .foregroundColor: limitInk]
                )
            )
        }
        return text
    }

    func chipWidth(for waypoint: FlightPlanWaypoint, showsRemove: Bool) -> CGFloat {
        let textWidth = text(for: waypoint, ink: .label, limitInk: .label).size().width
        let trailing = showsRemove ? removeWidth : Self.chipPaddingX
        return ceil(Self.chipPaddingX + symbolSide + Self.symbolGap + textWidth + trailing)
    }

    func entryWidth(of string: String) -> CGFloat {
        ceil((string as NSString).size(withAttributes: [.font: entryFont]).width)
    }
}

/// Places the chips and the text field in rows, with the field at the insertion index.
///
/// The field is a sibling of the chips and never a cell, so emptying the route cannot destroy the
/// view that holds the keyboard.
struct PadRouteInputGeometry {
    let chipFrames: [CGRect]
    let fieldFrame: CGRect
    let totalHeight: CGFloat

    init(
        containerWidth: CGFloat,
        chipWidths: [CGFloat],
        insertionIndex: Int,
        entryWidth: CGFloat,
        placeholderWidth: CGFloat,
        rowHeight: CGFloat
    ) {
        let insetX = PadRouteChipMetrics.insetX
        let insetY = PadRouteChipMetrics.insetY
        let spacing = PadRouteChipMetrics.spacing
        // Room for the caret and the next letter, so that the field grows before the text scrolls.
        let caretRoom = rowHeight / 2
        let innerWidth = max((containerWidth.isFinite ? containerWidth : 420) - insetX * 2, 140)
        let entryIndex = min(max(insertionIndex, 0), chipWidths.count)
        var x: CGFloat = 0
        var y: CGFloat = 0
        var frames: [CGRect] = []
        frames.reserveCapacity(chipWidths.count)
        var field = CGRect.zero

        func startRow(ifNeededFor width: CGFloat) {
            guard x > 0, x + width > innerWidth else { return }
            x = 0
            y += rowHeight
        }

        func place(_ width: CGFloat) -> CGRect {
            CGRect(x: insetX + x, y: insetY + y, width: width, height: rowHeight)
        }

        for (index, chipWidth) in chipWidths.enumerated() {
            if index == entryIndex {
                let width = entryWidth > 0.5 ? min(innerWidth, max(entryWidth + caretRoom, PadStyle.target)) : 10
                startRow(ifNeededFor: width)
                field = place(width)
                x += width + spacing
            }
            let width = min(max(chipWidth, PadStyle.target), innerWidth)
            startRow(ifNeededFor: width)
            frames.append(place(width))
            x += width + spacing
        }

        if entryIndex == chipWidths.count {
            let needed = min(innerWidth, max(placeholderWidth, entryWidth) + caretRoom)
            startRow(ifNeededFor: needed)
            field = place(max(innerWidth - x, 40))
        }
        // Lines the typed text up with the text of the rows below.
        let nudge = PadStyle.Space.tight
        field.origin.x += nudge
        field.size.width = max(field.width - nudge, 6)

        chipFrames = frames
        fieldFrame = field
        totalHeight = insetY * 2 + y + rowHeight
    }
}

/// Collection view layout that shows the frames computed by ``PadRouteInputGeometry``.
final class PadRouteChipLayout: UICollectionViewLayout {
    var frames: [CGRect] = []
    var contentSize: CGSize = .zero

    override var collectionViewContentSize: CGSize { contentSize }

    override func layoutAttributesForElements(in rect: CGRect) -> [UICollectionViewLayoutAttributes]? {
        frames.indices.compactMap { index in
            guard frames[index].intersects(rect) else { return nil }
            return layoutAttributesForItem(at: IndexPath(item: index, section: 0))
        }
    }

    override func layoutAttributesForItem(at indexPath: IndexPath) -> UICollectionViewLayoutAttributes? {
        guard frames.indices.contains(indexPath.item) else { return nil }
        let attributes = UICollectionViewLayoutAttributes(forCellWith: indexPath)
        attributes.frame = frames[indexPath.item]
        return attributes
    }
}
