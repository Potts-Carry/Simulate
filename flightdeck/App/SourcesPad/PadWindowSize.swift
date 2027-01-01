import SwiftUI
import UIKit

extension View {
    /// Tells the size of the window that this view is in. A sheet needs it for its own place: iPadOS leaves
    /// what a sheet covers at the size it had, also when the phone is folded meanwhile.
    func onWindowSizeChange(_ action: @escaping (CGSize) -> Void) -> some View {
        background { PadWindowSizeReader(action: action).accessibilityHidden(true) }
    }
}

private struct PadWindowSizeReader: UIViewRepresentable {
    let action: (CGSize) -> Void

    func makeUIView(context: Context) -> PadWindowSizeView { PadWindowSizeView() }

    func updateUIView(_ view: PadWindowSizeView, context: Context) { view.action = action }
}

private final class PadWindowSizeView: UIView {
    var action: ((CGSize) -> Void)?
    private var told: CGSize?

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        tell()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        tell()
    }

    private func tell() {
        guard let size = window?.bounds.size, size != told else { return }
        told = size
        // Layout can run while SwiftUI updates its views, when no state may change.
        Task { [action] in action?(size) }
    }
}
