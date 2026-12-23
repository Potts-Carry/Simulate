import SwiftUI

extension View {
    /// Look of a system list, for screens that need its swipe actions.
    func padList() -> some View {
        listStyle(.insetGrouped)
            .scrollContentBackground(.hidden)
            .background(PadTheme.background)
    }

    /// Row of such a list with the margins of `padRow`, unless the row brings them itself.
    func padListRow(padded: Bool = true) -> some View {
        Group {
            if padded { padRow() } else { self }
        }
        .listRowInsets(EdgeInsets())
        .listRowBackground(Color.padCard)
        .listRowSeparatorTint(Color.padLine)
        .alignmentGuide(.listRowSeparatorLeading) { _ in PadStyle.Space.large }
    }
}
