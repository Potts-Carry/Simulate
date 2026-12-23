import FlightDeckKit
import PDFKit
import SwiftUI

/// The official briefing as Flight Service issued it. With an item it opens there and marks it.
/// When the item cannot be found it opens the first page and says so.
struct PadBriefingPdfViewer: View {
    let pdfData: Data
    /// Item to find, or `nil` to open at the start.
    let item: BriefingAttentionItem?
    let onClose: () -> Void

    private enum Content {
        case opening, failed
        case pages(PDFDocument)
    }

    @State private var content = Content.opening
    @State private var isItemMissing = false

    var body: some View {
        NavigationStack {
            Group {
                switch content {
                case .opening:
                    ProgressView("Opening the PDF")
                case .failed:
                    PadPlaceholder(
                        kind: .failed, title: "The PDF cannot be opened",
                        message: "The briefing itself is complete without it. Update the briefing to get the PDF again."
                    )
                    .padCard()
                    .padding(PadStyle.Space.large)
                case let .pages(document):
                    BriefingPdfPages(document: document, item: item, onSearched: { isItemMissing = !$0 })
                        .ignoresSafeArea(edges: .bottom)
                        .overlay(alignment: .top) {
                            if isItemMissing {
                                PadMapNotice {
                                    PadStatusLabel(status: .caution, text: "This item is not in the PDF. This is its first page.")
                                }
                                .padding(PadStyle.Space.small)
                            }
                        }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(PadTheme.background.ignoresSafeArea())
            .navigationTitle("Briefing PDF")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done", action: onClose)
                        .keyboardShortcut(.cancelAction)
                }
            }
        }
        .preferredColorScheme(.dark)
        .task {
            // A PDFDocument cannot be passed between threads. PDFKit reads its pages only when they are shown.
            content = PDFDocument(data: pdfData).map(Content.pages) ?? .failed
        }
    }
}

private struct BriefingPdfPages: UIViewRepresentable {
    let document: PDFDocument
    let item: BriefingAttentionItem?
    /// Tells whether the item was found.
    let onSearched: (Bool) -> Void

    func makeUIView(context: Context) -> PDFView {
        let view = PDFView()
        view.displayMode = .singlePageContinuous
        view.displayDirection = .vertical
        view.autoScales = true
        view.backgroundColor = PadTheme.uiBackground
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
            onSearched(true)
            return
        }
        onSearched(false)
    }

    /// Index of the table-of-contents page; it and every page before it are front matter whose
    /// summaries repeat section names. -1 when there is no contents page in the first six.
    static func frontMatterEnd(_ document: PDFDocument) -> Int {
        (0..<min(document.pageCount, 6)).last {
            document.page(at: $0)?.string?.hasPrefix("Table of Contents") == true
        } ?? -1
    }
}
