import FlightDeckKit
import SwiftUI

/// Chooses the arrival runway, which sets where the route ends.
struct PadPlanRunwaySection: View {
    let controller: FlightDeckController
    let onShow: (OrbitCameraState) -> Void

    var body: some View {
        if let airport = controller.destinationAirportWaypoint, !airport.runways.isEmpty {
            PadSection("Arrival runway") {
                HStack {
                    Text(airport.ident).font(.padBody)
                    Spacer()
                    Picker("Runway at \(airport.ident)", selection: Binding {
                        controller.destinationRunway ?? ""
                    } set: {
                        controller.selectDestinationRunway($0)
                    }) {
                        if controller.destinationRunway == nil { Text("Not chosen").tag("") }
                        ForEach(airport.runways, id: \.self) { Text($0).tag($0) }
                    }
                    .pickerStyle(.menu)
                    .tint(PadTheme.accent)
                }
                .padRow()
                PadDivider()
                Button {
                    onShow(OrbitCameraState(
                        latitude: airport.latitudeDeg, longitude: airport.longitudeDeg, zoom: 13.6, pitchDeg: 66,
                        bearingDeg: 0
                    ))
                } label: {
                    Text("Look at the airport in 3D").font(.padBody).foregroundStyle(PadTheme.accent).padRow()
                }
                .buttonStyle(.plain)
            }
        }
    }
}

/// Routes that come with the app.
struct PadPlanSavedRoutesSection: View {
    let controller: FlightDeckController
    let camera: PadMapCamera
    @Binding var primaryMode: PadPrimaryViewMode
    @State private var isOpen = false
    @State private var chosen: NavigationBookmark?

    var body: some View {
        PadSection {
            Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
                HStack {
                    Text("Example routes").font(.padBody)
                    Spacer()
                    PadDisclosure(isOpen: isOpen)
                }
                .padRow()
            }
            .buttonStyle(.plain)
            .accessibilityValue(isOpen ? "Expanded" : "Collapsed")
            if isOpen {
                ForEach(NavigationBookmark.forPrimaryBody(controller.primaryBody)) { route in
                    PadDivider()
                    Button { choose(route) } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(route.title).font(.padBody)
                            Text(route.subtitle).font(.padNote).foregroundStyle(.secondary)
                        }
                        .padRow()
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .alert(
            chosen.map { "Open \($0.title)?" } ?? "",
            isPresented: Binding { chosen != nil } set: { if !$0 { chosen = nil } }, presenting: chosen
        ) { route in
            Button("Put in standby") { stage(route) }
            Button("Replace the active route", role: .destructive) { activate(route) }
            Button("Cancel", role: .cancel) {}
        } message: { _ in
            Text("There is an active route already.")
        }
    }

    private func choose(_ route: NavigationBookmark) {
        if controller.flightPlanWaypoints.isEmpty || route.routeCodes.isEmpty {
            activate(route)
        } else {
            chosen = route
        }
    }

    private func stage(_ route: NavigationBookmark) {
        let codes = route.routeCodes
        controller.stageStandbyRoute(
            departure: codes.first,
            routeRaw: codes.count > 2 ? codes.dropFirst().dropLast().joined(separator: " ") : "DCT",
            destination: codes.count >= 2 ? codes.last : nil,
            source: .pilotDraft, label: route.title, note: route.subtitle
        )
        controller.activeFplEditingSlot = .standby
    }

    private func activate(_ route: NavigationBookmark) {
        if !route.routeCodes.isEmpty { controller.setFlightPlanCodes(route.routeCodes) }
        if route.id == "kjac_ils_z_19" { loadJacksonApproach() }
        primaryMode = .map
        // The map shows a new route by itself.
        if route.routeCodes.isEmpty || controller.primaryBody != .earth {
            camera.move(to: PadMapCameraMove(to: route.state))
        }
    }

    private func loadJacksonApproach() {
        let approach = controller.availableCifpProcedures(forAirport: "KJAC", kind: .approach).first {
            ["I19-Z", "I19Z"].contains($0.procedureIdent) || $0.humanTitle.contains("ILS Z")
        }
        guard let approach else { return }
        let transitions = approach.enrouteOrFeederTransitions.map(\.ident)
        let via = ["MOSSS", "TOCUD"].first(where: transitions.contains) ?? transitions.first
        _ = controller.applyCifpProcedure(
            approach, enrouteOrFeederTransitionIdent: via, includeMissedApproach: true
        )
        if let plate = controller.resolvePlateDescriptor(for: approach) {
            _ = controller.pinPlateToMap(plate, procedure: approach, enrouteOrFeederTransitionIdent: via)
        } else {
            controller.clearPinnedMapPlate()
        }
    }
}
