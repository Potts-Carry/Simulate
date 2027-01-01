import SwiftUI
import UIKit
import FlightDeckKit

extension AvionicsRgb {
    /// SwiftUI sRGB color matching this exact `brand.toml [ui.*]` token.
    var swiftUIColor: Color {
        Color(.sRGB, red: redUnit, green: greenUnit, blue: blueUnit, opacity: 1.0)
    }

    /// UIKit sRGB color matching this exact `brand.toml [ui.*]` token.
    var uiColor: UIColor {
        UIColor(red: CGFloat(redUnit), green: CGFloat(greenUnit), blue: CGFloat(blueUnit), alpha: 1.0)
    }

    /// This color, and `light` where the controls over a bright map are light.
    func swiftUIColor(onLight light: AvionicsRgb) -> Color {
        Color(uiColor: UIColor { $0.userInterfaceStyle == .light ? light.uiColor : uiColor })
    }
}

/// Single-source-of-truth iPadOS EFB & `Sokoly` GCS human-factors theme backed by `AvionicsColorSystem`
/// (`14 CFR § 25.1322`, `FAA AC 25-11B §5.4`, `DOT/FAA/AM-06/15 & AM-07/24`, `Sokoly PRODUCT-UI.md`).
enum PadTheme {
    // MARK: - Neutral Dark Cockpit Surfaces (`[ui.neutral]`)

    /// Floating cockpit bar & modal chrome (`#0B0D11`).
    static let background = AvionicsColorSystem.background.swiftUIColor
    static let uiBackground = AvionicsColorSystem.background.uiColor

    /// Raised card, input well, & row surface (`#16191F`).
    static let surface = AvionicsColorSystem.surface.swiftUIColor

    /// Interactive button, neutral route chip, & unselected pill fill (`#262B33`).
    static let control = AvionicsColorSystem.control.swiftUIColor(onLight: AvionicsColorSystem.OnLight.control)
    static let uiControl = AvionicsColorSystem.control.uiColor

    /// `1 pt` structural rule & border stroke (`#30363F`).
    static let separator = AvionicsColorSystem.separator.swiftUIColor

    // MARK: - Neutral Ink (`[ui.neutral]`)

    /// Nominal measured & computed flight values (`GS`, `ALT`, `TRK`, `DIST`, `ETE`, `FUEL`, `#ECF0F3`, `16.97:1`).
    static let value = AvionicsColorSystem.value.swiftUIColor(onLight: AvionicsColorSystem.OnLight.value)
    static let uiValue = AvionicsColorSystem.value.uiColor

    /// Field headers, units, nominal `SIM`/`OBS` status, & published `MEA`/`V3` metadata (`#8A94A0`, `6.32:1`).
    static let label = AvionicsColorSystem.label.swiftUIColor(onLight: AvionicsColorSystem.OnLight.label)
    static let uiLabel = AvionicsColorSystem.label.uiColor

    /// Unavailable controls & sequenced (`past_leg`) route waypoints (`#68707C`).
    static let disabled = AvionicsColorSystem.disabled.swiftUIColor
    static let uiDisabled = AvionicsColorSystem.disabled.uiColor

    // MARK: - 5 Chromatic Operational State Tokens (`[ui.state]`)

    /// Calm Apple/aviation sky-blue accent for Liquid Glass UI chrome, selections, and toggles (`#3B9EFF`).
    static let accent = AvionicsRgb(59, 158, 255).swiftUIColor(onLight: AvionicsColorSystem.OnLight.accent)
    static let uiAccent = UIColor(red: 0.23, green: 0.62, blue: 1.00, alpha: 1.0)

    /// Operator-selected / armed target, `Next` waypoint, planned legs, selected tab/runway/plate (`#00FFFF`).
    static let commanded = AvionicsColorSystem.commanded.swiftUIColor(onLight: AvionicsColorSystem.OnLight.commanded)
    static let uiCommanded = AvionicsColorSystem.commanded.uiColor

    /// Active GPS fly-to `TO` waypoint (`▸`), active route leg, active bearing, `Direct-To` (`#E850E8`).
    static let plan = AvionicsColorSystem.plan.swiftUIColor(onLight: AvionicsColorSystem.OnLight.plan)
    static let uiPlan = AvionicsColorSystem.plan.uiColor

    /// Confirmed automation mode, active GCS `LEASE`, live receiver link, `VALID` AIRAC pack (`#48CE88`).
    static let active = AvionicsColorSystem.active.swiftUIColor(onLight: AvionicsColorSystem.OnLight.active)
    static let uiActive = AvionicsColorSystem.active.uiColor

    /// Caution / degraded / waiting link, `ARM` telegraph, `Track Up` / `ALIGN` / non-Earth notice (`#FFB020`).
    static let caution = AvionicsColorSystem.caution.swiftUIColor(onLight: AvionicsColorSystem.OnLight.caution)
    static let uiCaution = AvionicsColorSystem.caution.uiColor

    /// Warning / `EXPIRED · INVALID` navdata or chart, lost link, prohibited airspace (`#FF453A`).
    static let warning = AvionicsColorSystem.warning.swiftUIColor(onLight: AvionicsColorSystem.OnLight.warning)
    static let uiWarning = AvionicsColorSystem.warning.uiColor
}

extension View {
    /// Associates a Liquid Glass identity for smooth container morphing on iOS 26+.
    @ViewBuilder
    func padGlassEffectID(_ id: String, in namespace: Namespace.ID) -> some View {
        if #available(iOS 26.0, *) {
            self.glassEffectID(id, in: namespace)
        } else {
            self
        }
    }

    /// The bar over the map keeps its height, since everything below is placed by it, and larger text does
    /// not fit in it.
    func padMapBarText() -> some View { dynamicTypeSize(...DynamicTypeSize.xxxLarge) }

    /// A button in the bar over the map. Holding it shows it large, as in the bars of the system.
    func padMapBarButton() -> some View { padMapBarText().accessibilityShowsLargeContentViewer() }

    /// A map button keeps its size, and larger text does not fit in it.
    func padMapButtonSize() -> some View {
        padMapBarText()
            .frame(width: PadMetrics.mapButtonSize, height: PadMetrics.mapButtonSize)
            .contentShape(Rectangle())
    }
}

/// Unified FAA Human-Factors & `Sokoly` semantic color system for iPad FPL bar, sheet, chips, and hold cards.
enum PadFplPalette {
    /// Nominal planned enroute / terminal fixes & waypoints (Quiet Dark Cockpit White `#ECF0F3`).
    static let waypoint = PadTheme.value

    /// Caution / degraded / waiting status, tailwind/procedure advisory (FAA Amber `#FFB020`).
    static let caution = PadTheme.caution
    static let uiCaution = PadTheme.uiCaution

    /// Confirmed mode / live link / assigned constraint (FAA Green `#48CE88`).
    static let confirmed = PadTheme.active

    /// Warning / invalid navdata / destructive action (FAA Red `#FF453A`).
    static let destructive = PadTheme.warning
}

/// Hosts grouped Liquid Glass controls on iOS 26+ while rendering cleanly on earlier iPadOS versions.
struct PadGlassContainer<Content: View>: View {
    var spacing: CGFloat = 10
    @ViewBuilder let content: () -> Content

    var body: some View {
        if #available(iOS 26.0, *) {
            GlassEffectContainer(spacing: spacing) {
                content()
            }
        } else {
            content()
        }
    }
}
