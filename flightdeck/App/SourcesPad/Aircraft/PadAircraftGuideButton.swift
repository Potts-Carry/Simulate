import SwiftUI

/// Opens the explanation of the codes in one part of the aircraft editor.
struct PadAircraftGuideButton: View {
    let section: PadIcaoReferenceSection
    @Binding var guide: PadIcaoReferenceSection?

    var body: some View {
        Button("Codes") { guide = section }
            .font(.padBody)
            .frame(minHeight: PadStyle.target)
            .accessibilityLabel("Explain the codes for \(section.title.lowercased())")
    }
}
