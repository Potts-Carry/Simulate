import PDFKit
import SwiftUI
import UIKit

private final class SingleTapGestureDelegate: NSObject, UIGestureRecognizerDelegate {
    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        true
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRequireFailureOf otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        if let otherTap = otherGestureRecognizer as? UITapGestureRecognizer,
           otherTap.numberOfTapsRequired >= 2 {
            return true
        }
        return false
    }
}

final class AutoFitPdfView: PDFView {
    var loadedPlateKey: String = ""
    var onSingleTap: (() -> Void)?
    private var lastFittedSize: CGSize = .zero
    private var singleTapInstalled: Bool = false
    private let tapDelegate = SingleTapGestureDelegate()

    func installSingleTapIfNeeded() {
        guard !singleTapInstalled else { return }
        singleTapInstalled = true
        let tap = UITapGestureRecognizer(target: self, action: #selector(handleSingleTap(_:)))
        tap.numberOfTapsRequired = 1
        tap.numberOfTouchesRequired = 1
        tap.cancelsTouchesInView = false
        tap.delegate = tapDelegate
        addGestureRecognizer(tap)
    }

    func resetScaleFit() {
        lastFittedSize = .zero
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 120, bounds.height > 120 else { return }
        if abs(bounds.width - lastFittedSize.width) > 4.0 || abs(bounds.height - lastFittedSize.height) > 4.0 {
            lastFittedSize = bounds.size
            let fit = scaleFactorForSizeToFit
            if fit > 0.05 {
                minScaleFactor = fit * 0.70
                maxScaleFactor = fit * 6.5
                scaleFactor = fit
                autoScales = true
            }
        }
    }

    @objc private func handleSingleTap(_ gesture: UITapGestureRecognizer) {
        if gesture.state == .ended {
            onSingleTap?()
        }
    }
}

/// Page of a plate, fitted to the screen, that can be zoomed and moved.
struct PlatePdfKitView: UIViewRepresentable {
    let pdfData: Data
    let plateKey: String
    let onSingleTap: () -> Void

    func makeUIView(context: Context) -> AutoFitPdfView {
        let view = AutoFitPdfView()
        view.displayMode = .singlePageContinuous
        view.displayDirection = .vertical
        view.displaysPageBreaks = false
        view.backgroundColor = .clear
        view.loadedPlateKey = plateKey
        view.onSingleTap = onSingleTap
        view.document = PDFDocument(data: pdfData)
        view.autoScales = true
        view.installSingleTapIfNeeded()
        return view
    }

    func updateUIView(_ view: AutoFitPdfView, context: Context) {
        view.onSingleTap = onSingleTap
        if view.document == nil || view.loadedPlateKey != plateKey {
            view.loadedPlateKey = plateKey
            view.document = PDFDocument(data: pdfData)
            view.resetScaleFit()
        }
    }
}
