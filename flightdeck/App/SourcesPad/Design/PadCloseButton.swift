import SwiftUI

/// Closes something that is only looked at. A page that is filled in ends with Cancel and Save instead.
struct PadCloseButton: View {
    /// Of the round button. The area to tap is never smaller than the design system asks for.
    var diameter: CGFloat = 32
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark").padRoundButton(diameter: diameter)
        }
        .buttonStyle(.plain)
        .keyboardShortcut(.cancelAction)
        .accessibilityLabel("Close")
    }
}

/// The same button in the bar of a sheet, always at the trailing end.
struct PadCloseItem: ToolbarContent {
    let action: () -> Void

    var body: some ToolbarContent {
        if #available(iOS 26.0, *) {
            // Apart from the buttons that do something with the content.
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
        }
        ToolbarItem(placement: .topBarTrailing) {
            Button("Close", systemImage: "xmark", action: action)
                .keyboardShortcut(.cancelAction)
                .tint(.primary)
        }
    }
}

extension Image {
    /// A symbol on a round surface, for buttons on a card. Glass is for controls over the map.
    func padRoundButton(diameter: CGFloat, isMain: Bool = false) -> some View {
        font(diameter < PadStyle.target ? .padDetail.weight(.semibold) : .headline)
            .foregroundStyle(isMain ? AnyShapeStyle(PadTheme.background) : AnyShapeStyle(.primary))
            .frame(width: diameter, height: diameter)
            .background(isMain ? PadTheme.accent : Color.padWell, in: Circle())
            .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            .contentShape(Rectangle())
            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }
}
