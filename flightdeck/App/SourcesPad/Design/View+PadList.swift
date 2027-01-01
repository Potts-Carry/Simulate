import SwiftUI

extension View {
    /// Look of a system list, for screens that need its swipe actions.
    func padList() -> some View {
        listStyle(.insetGrouped)
            .scrollContentBackground(.hidden)
            .background(PadTheme.background)
            .padReadableGrey()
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

    /// Offers to remove the row when it is swiped aside. The red has to be given, because the accent
    /// colour of the app also reaches this button.
    func padSwipeToRemove(isOn: Bool = true, action: @escaping () -> Void) -> some View {
        swipeActions(edge: .trailing, allowsFullSwipe: false) {
            if isOn { Button("Remove", role: .destructive, action: action).tint(PadTheme.warning) }
        }
    }
}
