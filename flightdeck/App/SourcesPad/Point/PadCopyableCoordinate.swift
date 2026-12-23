import FlightDeckKit
import SwiftUI
import UIKit

/// The position of a point. A tap copies it as it is written, a long press shows every other way to
/// write it.
struct PadCopyableCoordinate: View {
    let controller: FlightDeckController
    /// What the position is called in the list of formats, such as `KEWR` or `This spot`.
    let name: String
    let latitudeDeg: Double
    let longitudeDeg: Double
    var weight = Font.Weight.regular

    @State private var isListShown = false
    @State private var copies = 0
    @State private var saysCopied = false

    var body: some View {
        let options = controller.coordinateOptions(latDeg: latitudeDeg, lonDeg: longitudeDeg)
        if let shown = options.first(where: \.isDefault) {
            HStack(spacing: PadStyle.Space.small) {
                Text(shown.value).font(.padCode.weight(weight)).fixedSize(horizontal: false, vertical: true)
                Image(systemName: saysCopied ? "checkmark" : "doc.on.doc")
                    .font(.padNote)
                    .foregroundStyle(saysCopied ? PadStatus.good.tint : PadTheme.accent)
                    .contentTransition(.symbolEffect(.replace))
                if saysCopied { Text("Copied").font(.padNote).foregroundStyle(.secondary) }
            }
            .frame(minHeight: PadStyle.target)
            .contentShape(Rectangle())
            .onTapGesture { copy(shown) }
            .onLongPressGesture { isListShown = true }
            .popover(isPresented: $isListShown) {
                PadCoordinateFormats(name: name, options: options) { option in
                    copy(option)
                    isListShown = false
                }
            }
            .sensoryFeedback(.success, trigger: copies)
            .sensoryFeedback(.impact, trigger: isListShown) { _, isShown in isShown }
            .task(id: copies) {
                guard copies > 0 else { return }
                saysCopied = true
                try? await Task.sleep(for: .seconds(1.6))
                if !Task.isCancelled { saysCopied = false }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Coordinates of \(name)")
            .accessibilityValue(shown.value)
            .accessibilityAddTraits(.isButton)
            .accessibilityHint("Copies them")
            .accessibilityAction { copy(shown) }
            .accessibilityAction(named: "Show all formats") { isListShown = true }
        }
    }

    private func copy(_ option: CoordinateOption) {
        UIPasteboard.general.string = option.value
        copies += 1
        AccessibilityNotification.Announcement("Copied \(option.title)").post()
    }
}

/// Every way to write one position, each of which can be copied.
private struct PadCoordinateFormats: View {
    let name: String
    let options: [CoordinateOption]
    let onCopy: (CoordinateOption) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Coordinate formats").font(.padSection)
                Text(name).font(.padDetail).foregroundStyle(.secondary)
            }
            .padRow()
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            PadFittedScroll {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(options) { option in
                        PadDivider()
                        row(option)
                    }
                }
            }
        }
        .frame(minWidth: 320, maxWidth: 420)
        .presentationCompactAdaptation(.popover)
    }

    private func row(_ option: CoordinateOption) -> some View {
        Button { onCopy(option) } label: {
            HStack(spacing: PadStyle.Space.medium) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(option.value).font(.padCode)
                    Text(option.title).font(.padNote).foregroundStyle(.secondary)
                }
                Spacer(minLength: PadStyle.Space.medium)
                Text("Copy").font(.padDetail.weight(.semibold)).foregroundStyle(PadTheme.accent)
            }
            .multilineTextAlignment(.leading)
            .padRow()
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Copy \(option.title)")
            .accessibilityValue(option.value)
        }
        .buttonStyle(.plain)
    }
}
