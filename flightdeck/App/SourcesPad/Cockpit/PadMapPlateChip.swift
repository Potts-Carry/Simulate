import FlightDeckKit
import SwiftUI

/// The plate drawn on the map: what it is, how it is drawn, and which other one could be there.
struct PadMapPlateChip: View {
    @Bindable var controller: FlightDeckController
    let plate: PinnedMapPlate
    let onOpen: (PinnedMapPlate) -> Void
    /// Called with the plate that replaced this one, to move the map there.
    let onReplace: (PinnedMapPlate) -> Void
    let onProblem: (String) -> Void

    @State private var showsOptions = false

    var body: some View {
        HStack(spacing: 0) {
            Button { showsOptions = true } label: {
                HStack(spacing: PadStyle.Space.small) {
                    Image(systemName: "doc.richtext").foregroundStyle(PadTheme.accent)
                    Text("\(plate.descriptor.airportIdent) \(plate.descriptor.title)")
                        .lineLimit(1)
                        .frame(maxWidth: 240)
                        .fixedSize(horizontal: true, vertical: false)
                }
                .font(.padDetail.weight(.semibold))
                .padding(.leading, PadStyle.Space.medium)
                .frame(minHeight: PadStyle.target)
                .contentShape(Rectangle())
            }
            .popover(isPresented: $showsOptions, arrowEdge: .top) {
                options.presentationCompactAdaptation(.popover)
            }
            .accessibilityHint("Opacity, colors and other plates")
            Button { controller.clearPinnedMapPlate() } label: {
                Image(systemName: "xmark")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: PadStyle.target, height: PadStyle.target)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Remove the plate from the map")
        }
        .buttonStyle(.plain)
        .padGlass()
    }

    private var options: some View {
        ViewThatFits(in: .vertical) {
            sections
            ScrollView { sections }
        }
        .frame(width: 340)
        .background(PadTheme.background)
        // The chip turns light with the map, and hands that on to what it opens.
        .environment(\.colorScheme, .dark)
    }

    private var sections: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.section) {
            PadSection {
                HStack(spacing: PadStyle.Space.medium) {
                    Text("Opacity").font(.padBody)
                    Slider(value: $controller.pinnedPlateOpacity, in: 0.25...1) { Text("Plate opacity") }
                        .tint(PadTheme.accent)
                }
                .padRow()
                PadDivider()
                Toggle("Dark plate", isOn: $controller.pinnedPlateInverted)
                    .font(.padBody)
                    .tint(PadTheme.accent)
                    .padRow()
                PadDivider()
                Button("Open full screen") {
                    showsOptions = false
                    onOpen(plate)
                }
                .font(.padBody)
                .foregroundStyle(PadTheme.accent)
                .padRow()
            }
            let others = controller.availablePlates(forAirport: plate.descriptor.airportIdent).filter(\.supportsMapOverlay)
            if others.count > 1 {
                PadSection("Plates of \(plate.descriptor.airportIdent)") {
                    ForEach(Array(others.enumerated()), id: \.element.id) { index, other in
                        if index > 0 { PadDivider() }
                        choice(other)
                    }
                }
            }
        }
        .padding(PadStyle.Space.medium)
    }

    private func choice(_ other: ProcedurePlateDescriptor) -> some View {
        let isShown = other.id == plate.descriptor.id
        return Button {
            showsOptions = false
            if let replacement = controller.pinPlateToMap(other) {
                onReplace(replacement)
            } else {
                onProblem(controller.platePinProblem?.words ?? "\(other.title) cannot be placed on the map.")
            }
        } label: {
            HStack {
                Text(other.title).font(.padBody)
                Spacer(minLength: PadStyle.Space.small)
                if isShown { Image(systemName: "checkmark").font(.headline).foregroundStyle(PadTheme.accent) }
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isShown ? .isSelected : [])
    }
}
