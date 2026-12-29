import SwiftUI

extension View {
    /// The heights that a sheet can have.
    func padSheetHeights(_ heights: Set<PresentationDetent>, selection: Binding<PresentationDetent>? = nil) -> some View {
        padReadableGrey().modifier(PadSheetHeights(heights: heights, selection: selection))
    }

    /// Gives secondary text the grey of a page at every height of a sheet.
    ///
    /// A sheet that is not full height is glass to the system, which then draws secondary text at a contrast of
    /// 3:1. Our sheets have a dark ground of their own. A page in a `NavigationStack` does not take this over from
    /// the sheet around it, so it needs this itself.
    func padReadableGrey() -> some View { environment(\.backgroundMaterial, nil) }
}

private struct PadSheetHeights: ViewModifier {
    let heights: Set<PresentationDetent>
    let selection: Binding<PresentationDetent>?

    func body(content: Content) -> some View {
        if let selection {
            content.presentationDetents(heights, selection: selection)
        } else {
            content.presentationDetents(heights)
        }
    }
}
