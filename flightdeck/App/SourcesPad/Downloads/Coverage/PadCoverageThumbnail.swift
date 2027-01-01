import FlightDeckKit
import SwiftUI
import UIKit

/// Small still of the globe with the area of a product, for its row. Shows a symbol until it is
/// drawn, and for products that do not say where they are.
struct PadCoverageThumbnail: View {
    let items: [PadCoverageItem]
    let symbol: String

    @State private var image: UIImage?

    private static let size = CGSize(width: 54, height: 38)

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image).resizable()
            } else {
                Image(systemName: symbol)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color.padWell)
            }
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .clipShape(RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous))
        .accessibilityHidden(true)
        .task(id: items) {
            let telling = items.count == 1 || CoverageArea.distinguish(items.map(\.area))
            guard telling && items.contains(where: { $0.area.isLocalized }) else {
                image = nil
                return
            }
            image = await MaplibreCoverageThumbnailRenderer.shared.snapshot(items: items.filter(\.area.isLocalized))
        }
    }
}
