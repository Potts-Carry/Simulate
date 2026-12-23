import FlightDeckKit
import SwiftUI

/// Controls above a full-screen plate: the way back, the choice of plate, and what to do with it.
struct PadPlateBar: View {
    let controller: FlightDeckController
    let shown: PresentedPlateRequest
    @Binding var isDark: Bool
    let onBack: () -> Void
    /// Called with the plate and the airport it was listed under.
    let onChoose: (ProcedurePlateDescriptor, String) -> Void
    let onShowOnMap: () -> Void
    let onAddToRoute: (CifpProcedureSummary) -> Void

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.medium) {
                place.fixedSize()
                Spacer(minLength: 0)
                actions.labelStyle(.titleAndIcon).fixedSize()
            }
            HStack(spacing: PadStyle.Space.medium) {
                place.fixedSize()
                Spacer(minLength: 0)
                actions.labelStyle(.iconOnly).fixedSize()
            }
            VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                place
                actions.labelStyle(.iconOnly).fixedSize()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .font(.padDetail.weight(.semibold))
        .lineLimit(1)
        .buttonStyle(.plain)
    }

    // MARK: - Which plate

    private var place: some View {
        HStack(spacing: 0) {
            Button(action: onBack) {
                Label("Map", systemImage: "chevron.left").labelStyle(.titleAndIcon).padBarButton()
            }
            let airports = airportsWithPlates
            let title = "\(shown.descriptor.airportIdent) \(shown.descriptor.title)"
            if airports.isEmpty {
                Text(title).padBarButton(isTappable: false)
            } else {
                Menu {
                    ForEach(airports, id: \.ident) { airport in
                        Section(airport.ident) {
                            ForEach(airport.plates) { choice($0, ofAirport: airport.ident) }
                        }
                    }
                } label: {
                    HStack(spacing: PadStyle.Space.tight) {
                        Text(title)
                        Image(systemName: "chevron.down").font(.footnote.weight(.semibold))
                    }
                    .padBarButton()
                }
                .accessibilityLabel("\(title). Choose another plate")
            }
        }
        .padClearGlassRounded(cornerRadius: PadStyle.target / 2)
    }

    private func choice(_ plate: ProcedurePlateDescriptor, ofAirport airport: String) -> some View {
        Button { onChoose(plate, airport) } label: {
            if plate.id == shown.descriptor.id {
                Label(plate.title, systemImage: "checkmark")
            } else {
                Text(plate.title)
            }
        }
    }

    /// The airport of this plate first, then those of the route.
    private var airportsWithPlates: [(ident: String, plates: [ProcedurePlateDescriptor])] {
        var idents = [shown.descriptor.airportIdent]
        for point in controller.flightPlanWaypoints where point.kind == .airport && !idents.contains(point.ident) {
            idents.append(point.ident)
        }
        return idents.map { ($0, controller.availablePlates(forAirport: $0)) }.filter { !$0.1.isEmpty }
    }

    // MARK: - What to do with it

    private var actions: some View {
        HStack(spacing: 0) {
            Button { isDark.toggle() } label: {
                Image(systemName: isDark ? "sun.max" : "moon").padBarButton()
            }
            .accessibilityLabel(isDark ? "Show the plate light" : "Show the plate dark")
            if shown.descriptor.supportsMapOverlay {
                Button(action: onShowOnMap) {
                    Label(mapTitle, systemImage: "map").padBarButton()
                }
            }
            if let procedure = shown.procedure {
                Button { onAddToRoute(procedure) } label: {
                    Label("Add to route", systemImage: "plus").padBarButton()
                }
            }
        }
        .padClearGlassRounded(cornerRadius: PadStyle.target / 2)
    }

    private var mapTitle: String {
        guard let pinned = controller.pinnedMapPlate, pinned.descriptor.id != shown.descriptor.id else {
            return "Show on map"
        }
        return "Replace the plate on the map"
    }
}

private extension View {
    /// Size and color of an entry in the bar.
    func padBarButton(isTappable: Bool = true) -> some View {
        foregroundStyle(isTappable ? PadTheme.accent : PadTheme.value)
            .padding(.horizontal, PadStyle.Space.medium)
            .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            .contentShape(Rectangle())
    }
}
