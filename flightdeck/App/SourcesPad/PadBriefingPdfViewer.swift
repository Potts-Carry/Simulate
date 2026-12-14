import FlightDeckKit
import PDFKit
import SwiftUI

/// Full-screen viewer for the official Leidos briefing PDF (design-briefing-map §5.5, steps E1/E2).
/// Opened from the panel ("PDF" in the header, or "View in PDF" on an item); with an item it
/// jumps to that item and highlights it. A miss opens page 1 and says so — it never fails silently.
struct PadBriefingPdfViewer: View {
    let pdfData: Data
    /// Item to locate, or nil to open at the start.
    let item: BriefingAttentionItem?
    let onClose: () -> Void

    @State private var notice: String?
    @State private var document: PDFDocument?

    var body: some View {
        NavigationStack {
            ZStack(alignment: .top) {
                if let document {
                    BriefingPdfKitView(document: document, item: item, onLocate: { notice = $0 })
                        .ignoresSafeArea(edges: .bottom)
                } else {
                    ProgressView()
                }
                if let notice {
                    Text(notice)
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(PadTheme.value)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .cockpitFloatingCapsule(borderTint: PadTheme.caution.opacity(0.6))
                        .padding(.top, 8)
                }
            }
            .navigationTitle(item.map { "Briefing PDF · \($0.title)" } ?? "Briefing PDF")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done", action: onClose)
                }
            }
        }
        .task {
            // PDFDocument is not Sendable, so it is built here; PDFKit parses pages lazily.
            document = PDFDocument(data: pdfData)
            if document == nil { notice = "Could not open the briefing PDF." }
        }
    }
}

private struct BriefingPdfKitView: UIViewRepresentable {
    let document: PDFDocument
    let item: BriefingAttentionItem?
    let onLocate: (String?) -> Void

    func makeUIView(context: Context) -> PDFView {
        let view = PDFView()
        view.displayMode = .singlePageContinuous
        view.displayDirection = .vertical
        view.autoScales = true
        view.backgroundColor = UIColor(PadTheme.background)
        view.document = document
        DispatchQueue.main.async { locate(in: view) }
        return view
    }

    func updateUIView(_ view: PDFView, context: Context) {}

    private func locate(in view: PDFView) {
        guard let item else { return }
        let target = BriefingPdfTarget.of(item)
        let frontMatterEnd = Self.frontMatterEnd(document)
        for term in target.terms {
            let hits = document.findString(term, withOptions: [])
            let pages = hits.map { $0.pages.first.map { document.index(for: $0) } ?? -1 }
            guard let i = target.choose(hitPages: pages, frontMatterEnd: frontMatterEnd) else { continue }
            let hit = hits[i]
            if target.highlight {
                hit.color = UIColor.systemYellow.withAlphaComponent(0.55)
                view.highlightedSelections = [hit]
                view.setCurrentSelection(hit, animate: false)
            }
            // Scroll so the hit sits below the navigation bar with some context above it
            // (page coordinates grow upward).
            if let page = hit.pages.first {
                var rect = hit.bounds(for: page)
                rect.origin.y = min(rect.origin.y + 160, page.bounds(for: view.displayBox).maxY)
                rect.size.height = 1
                view.go(to: rect, on: page)
            } else {
                view.go(to: hit)
            }
            onLocate(nil)
            return
        }
        onLocate("This item was not found in the PDF; showing page 1.")
    }

    /// Index of the table-of-contents page; it and every page before it are front matter whose
    /// summaries repeat section names. -1 when there is no contents page in the first six.
    static func frontMatterEnd(_ document: PDFDocument) -> Int {
        (0..<min(document.pageCount, 6)).last {
            document.page(at: $0)?.string?.hasPrefix("Table of Contents") == true
        } ?? -1
    }
}
