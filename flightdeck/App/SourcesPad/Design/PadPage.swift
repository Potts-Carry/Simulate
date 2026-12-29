import SwiftUI

/// Scrolling page of sections, with the same margins on every sheet.
struct PadPage<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.section) { content }
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.vertical, PadStyle.Space.medium)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(PadTheme.background)
    }
}

extension View {
    /// Appearance of a sheet, which does not follow the light or dark setting of the iPad.
    func padSheet() -> some View {
        presentationBackground(PadTheme.background)
            .preferredColorScheme(.dark)
            .tint(PadTheme.accent)
    }

    /// Keeps Cancel and Save in sight on a page that is filled in. On a small screen iOS lets the bar of a page
    /// scroll away with it.
    @ViewBuilder
    func padFormBar() -> some View {
        if #available(iOS 27.0, *) {
            toolbarMinimizationBehavior(.never, for: .navigationBar)
        } else {
            self
        }
    }
}
