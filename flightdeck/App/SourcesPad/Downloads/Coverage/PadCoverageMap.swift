import FlightDeckKit
import SwiftUI

/// How a published item stands on this iPad, for colouring its coverage.
typealias PadCoverageState = CoverageMapState

/// One item drawn on a coverage map.
typealias PadCoverageItem = CoverageMapItem

/// Asks the map to frame some areas. Two requests for the same areas are different ones.
struct CoverageFocusRequest: Equatable {
    let token: UUID
    let areas: [CoverageArea]

    init(areas: [CoverageArea]) {
        self.token = UUID()
        self.areas = areas
    }
}

/// Globe showing where each item of a set is, coloured by what this iPad holds. A tap on an area
/// adds it to the selection or takes it out.
struct PadCoverageMap: View {
    let items: [PadCoverageItem]
    @Binding var selectedIds: Set<String>
    var focusRequest: CoverageFocusRequest?

    @State private var camera: OrbitCameraState
    @State private var size = CGSize.zero

    init(
        items: [PadCoverageItem],
        selectedIds: Binding<Set<String>>,
        focusRequest: CoverageFocusRequest? = nil
    ) {
        self.items = items
        self._selectedIds = selectedIds
        self.focusRequest = focusRequest
        let fitted = CoverageMapModel.orbitCamera(fitting: items.map(\.area))
        self._camera = State(
            initialValue: OrbitCameraState(
                latitude: fitted.latitude,
                longitude: fitted.longitude,
                zoom: fitted.zoom,
                pitchDeg: 0.0,
                bearingDeg: 0.0
            )
        )
    }

    var body: some View {
        MaplibreCoverageMetalView(items: items, selectedIds: $selectedIds, camera: $camera)
            .clipShape(RoundedRectangle(cornerRadius: PadStyle.controlRadius, style: .continuous))
            .accessibilityElement()
            .accessibilityLabel("Map of the areas. The list below has the same entries.")
            .onGeometryChange(for: CGSize.self) { $0.size } action: { size in
                let isFirst = self.size == .zero
                self.size = size
                if isFirst { fitAreas(focusRequest?.areas ?? items.map(\.area)) }
            }
            .onChange(of: focusRequest?.token) { _, _ in
                guard let focusRequest, !focusRequest.areas.isEmpty else { return }
                fitAreas(focusRequest.areas)
            }
    }

    private func fitAreas(_ areas: [CoverageArea]) {
        let fitted = CoverageMapModel.orbitCamera(fitting: areas, in: size)
        camera.latitude = fitted.latitude
        camera.longitude = fitted.longitude
        camera.zoom = fitted.zoom
        camera.bearingDeg = 0.0
        camera.pitchDeg = 0.0
    }
}
