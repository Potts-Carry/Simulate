import FlightDeckKit
import SwiftUI

/// Chooses what the map shows: a panel beside it, or a sheet where there is no room for one.
struct PadLayersPanelCard: View {
    @Environment(\.padLayoutContext) private var layoutContext
    @Bindable var controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration
    @Binding var activeSubmenu: LayersSubmenuPage?
    var isPresentedInSheet = false
    let onSelectPrimaryBody: (PrimaryCelestialBody) -> Void
    let onOpenDownloads: () -> Void
    let onClose: () -> Void

    var body: some View {
        if isPresentedInSheet {
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .padCardStrip(strip) {
                    PadCloseButton(diameter: PadMetrics.mapButtonSize, action: onClose)
                    if activeSubmenu == nil { more }
                }
        } else {
            content
                .frame(width: min(380, layoutContext.availableWidth - 28))
                .frame(maxHeight: min(980, layoutContext.availableHeight - 160))
                .fixedSize(horizontal: false, vertical: true)
                .padFloatingPanel()
        }
    }

    /// Where its buttons stand on a sheet that comes from below.
    private var strip: PadSideColumn? { isPresentedInSheet ? layoutContext.cardStrip : nil }

    private var content: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            // Without this the panel takes the full height even when a page has two rows.
            ViewThatFits(in: .vertical) {
                page
                ScrollView { page }
            }
        }
    }

    private var header: some View {
        HStack(spacing: PadStyle.Space.small) {
            if let activeSubmenu {
                Button {
                    withAnimation(.snappy) { self.activeSubmenu = nil }
                } label: {
                    Image(systemName: "chevron.left")
                        .font(.headline)
                        .frame(width: PadStyle.target, height: PadStyle.target)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .foregroundStyle(PadTheme.accent)
                .accessibilityLabel("Back to all layers")
                Text(activeSubmenu.title).font(.padSection).accessibilityAddTraits(.isHeader)
            } else {
                Text("Layers")
                    .font(.padTitle)
                    .padding(.leading, PadStyle.Space.medium)
                    .accessibilityAddTraits(.isHeader)
            }
            Spacer(minLength: PadStyle.Space.small)
            if strip == nil {
                if activeSubmenu == nil { more }
                PadCloseButton(action: onClose)
            }
        }
        .frame(minHeight: PadStyle.target)
        .padding(.horizontal, PadStyle.Space.small)
        .padding(.vertical, PadStyle.Space.small)
    }

    /// Settings that are changed once and then left alone.
    private var more: some View {
        Menu {
            if controller.primaryBody == .earth {
                Button("Downloads", systemImage: "arrow.down.circle", action: onOpenDownloads)
                Picker("Altitudes measured from", selection: Binding {
                    controller.earthVerticalDatum
                } set: { controller.setEarthVerticalDatum($0) }) {
                    ForEach(EarthVerticalDatum.allCases) { Text($0.words).tag($0) }
                }
                .pickerStyle(.menu)
            }
            Picker("Planet", selection: Binding { controller.primaryBody } set: { onSelectPrimaryBody($0) }) {
                ForEach(PrimaryCelestialBody.allCases) { Label($0.rawValue, systemImage: $0.symbolName).tag($0) }
            }
            .pickerStyle(.menu)
        } label: {
            Image(systemName: "ellipsis").padRoundButton(diameter: strip == nil ? 32 : PadMetrics.mapButtonSize)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("More map settings")
    }

    private var page: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.section) {
            if controller.primaryBody != .earth {
                PadPlaceholder(
                    kind: .empty, title: "Map of \(controller.primaryBody.rawValue)",
                    message: "Charts, airspace, weather and traffic exist for Earth only."
                )
            } else {
                switch activeSubmenu {
                case nil: PadLayersOverview(controller: controller, layers: $layers, page: $activeSubmenu, onOpenDownloads: onOpenDownloads)
                case .aeronautical: PadAeronauticalLayerPage(controller: controller, layers: $layers)
                case .airspace: PadAirspaceLayerPage(layers: $layers)
                case .weather: PadWeatherLayerOptions(controller: controller, layers: $layers)
                case .traffic: PadTrafficLayerPage(controller: controller, layers: $layers)
                case .terrain: PadTerrainLayerPage(layers: $layers)
                }
            }
        }
        .padding(.horizontal, PadStyle.Space.medium)
        .padding(.bottom, PadStyle.Space.large)
    }
}

private extension EarthVerticalDatum {
    var words: String {
        switch self {
        case .egm96Msl: "Mean sea level"
        case .wgs84Hae: "GPS ellipsoid"
        }
    }
}
