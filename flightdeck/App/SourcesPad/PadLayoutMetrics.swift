import SwiftUI
import UIKit

/// Shared layout metrics, reactive windowing context, and safe-area-aware floating control placement
/// for iPadOS / iOS (including iPadOS 26 resizable windows and iPhone compact widths).
enum PadMetrics {
    static let edgeInset: CGFloat = 14
    static let compactEdgeInset: CGFloat = 10
    static let buttonSize: CGFloat = 44
    /// The buttons at the side of the map, as large as in Apple Maps.
    static let mapButtonSize: CGFloat = 48
    static let cornerRadius: CGFloat = 14
    static let pillCornerRadius: CGFloat = 22
    static let controlSpacing: CGFloat = 8
    /// Bottom clearance so bottom dock pills stay well clear of the iPadOS window resize grabber.
    static let windowBottomClearance: CGFloat = 22
    /// Bottom-trailing clearance so bottom-right pills stay clear of the curved window resize corner.
    static let windowBottomTrailingClearance: CGFloat = 24
}

/// Responsive horizontal layout tier derived from window width.
enum PadLayoutTier: Equatable, Sendable {
    /// Width `< 580` pt (iPhone portrait, Slide Over, narrow iPadOS windows).
    case compact
    /// Width `580..<880` pt (iPad Split View, portrait iPad, iPhone landscape, medium windows).
    case medium
    /// Width `>= 880` pt (full-screen landscape iPad, wide iPadOS windows).
    case regular
}

/// Reactive layout metrics injected from `PadCockpitView` into all HUD chrome and floating panels.
struct PadLayoutContext: Equatable, Sendable {
    var size: CGSize = CGSize(width: 1194, height: 834)
    var safeAreaInsets: EdgeInsets = EdgeInsets()
    var isWindowed: Bool = false
    /// Room the close, minimize and resize buttons of a window take in the top leading corner of the safe area.
    var windowControls: CGSize = .zero
    /// Where the buttons of the map stand when there is room for them below the status at the side.
    var sideColumn: PadSideColumn?

    var tier: PadLayoutTier {
        if size.width < 580 {
            return .compact
        } else if size.width < 880 {
            return .medium
        } else {
            return .regular
        }
    }

    var isCompact: Bool { tier == .compact }
    var isShortHeight: Bool { size.height < 520 }
    /// Whether the plan stands at the side of the map. Above the short plan and a keyboard, a window that is
    /// lower than both would show nothing of the map.
    var isPlanBesideMap: Bool {
        guard #available(iOS 27.0, *) else { return false }
        return !isCompact && !isShortHeight && size.height < 700 && size.width > size.height
    }
    var availableWidth: CGFloat { max(size.width - safeAreaInsets.leading - safeAreaInsets.trailing, 280) }
    var availableHeight: CGFloat { max(size.height - safeAreaInsets.top - safeAreaInsets.bottom, 320) }

    /// Top inset to apply inside a safe-area-respecting container (never double-adds `safeAreaInsets.top`).
    var topChromePadding: CGFloat {
        let margin: CGFloat = if safeAreaInsets.top > 0 {
            isCompact ? 4 : 6
        } else {
            isCompact ? PadMetrics.compactEdgeInset : PadMetrics.edgeInset
        }
        return isCompact ? max(margin, windowControls.height) : margin
    }

    /// Extra leading padding on Row 1: beside the window controls where the row is wide enough, below them where not.
    var topRowLeadingExtraPadding: CGFloat {
        isCompact ? 0 : max(0, windowControls.width - leadingChromePadding)
    }

    /// Leading inset to apply inside a safe-area-respecting container.
    var leadingChromePadding: CGFloat {
        if safeAreaInsets.leading > 20 {
            return 8
        }
        return isCompact ? PadMetrics.compactEdgeInset : PadMetrics.edgeInset
    }

    /// Trailing inset to apply inside a safe-area-respecting container.
    var trailingChromePadding: CGFloat {
        if safeAreaInsets.trailing > 20 {
            return 8
        }
        return isCompact ? PadMetrics.compactEdgeInset : PadMetrics.edgeInset
    }

    /// Bottom inset to apply inside a safe-area-respecting container (clears home indicator & window resize grabber).
    var bottomChromePadding: CGFloat {
        let base: CGFloat = safeAreaInsets.bottom > 0
            ? (isCompact ? 4 : 6)
            : (isCompact ? PadMetrics.compactEdgeInset : PadMetrics.edgeInset)
        if isWindowed {
            return max(base, max(PadMetrics.windowBottomClearance - safeAreaInsets.bottom, 8))
        }
        return base
    }

    /// Bottom-trailing inset so bottom pills never touch the iPadOS bottom-right window resize grabber. The
    /// status at the side ends high above them, so there they reach as far as the buttons do.
    var bottomTrailingChromePadding: CGFloat {
        if let sideColumn { return sideColumn.trailing - safeAreaInsets.trailing }
        if isWindowed {
            return max(
                trailingChromePadding,
                max(PadMetrics.windowBottomTrailingClearance - safeAreaInsets.trailing, 12)
            )
        }
        return trailingChromePadding
    }

    /// Quantizes `size` downwards to `step` pt (default 8 pt) while preserving exact `tier` and
    /// `isShortHeight` thresholds so interactive window resizing avoids per-pixel SwiftUI diff storms.
    func quantized(step: CGFloat = 8) -> PadLayoutContext {
        guard step > 1 else { return self }
        let flooredW = floor(size.width / step) * step
        let flooredH = floor(size.height / step) * step
        let safeW: CGFloat = if size.width < 580 {
            min(flooredW, 576)
        } else if size.width < 880 {
            min(max(flooredW, 580), 872)
        } else {
            max(flooredW, 880)
        }
        let safeH: CGFloat = size.height < 520 ? min(flooredH, 512) : max(flooredH, 520)
        return PadLayoutContext(
            size: CGSize(width: safeW, height: safeH),
            safeAreaInsets: EdgeInsets(
                top: safeAreaInsets.top.rounded(),
                leading: safeAreaInsets.leading.rounded(),
                bottom: safeAreaInsets.bottom.rounded(),
                trailing: safeAreaInsets.trailing.rounded()
            ),
            isWindowed: isWindowed,
            windowControls: windowControls
        )
    }

    /// Detects whether the current window is running in iPadOS windowed mode (Stage Manager, Split View,
    /// Slide Over, or iPadOS 26 freeform resizable window) rather than full-screen.
    @MainActor
    static func detectWindowed(fullSize: CGSize) -> Bool {
        guard UIDevice.current.userInterfaceIdiom == .pad,
              fullSize.width > 0, fullSize.height > 0 else {
            return false
        }
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first(where: { $0.activationState == .foregroundActive }) ?? scenes.first
        guard let screenBounds = scene?.screen.bounds else {
            return false
        }
        let screenMax = max(screenBounds.width, screenBounds.height)
        let screenMin = min(screenBounds.width, screenBounds.height)
        let winMax = max(fullSize.width, fullSize.height)
        let winMin = min(fullSize.width, fullSize.height)
        return (winMax + 24 < screenMax) || (winMin + 24 < screenMin)
    }
}

extension PadLayoutContext {
    /// Reads the window from a geometry that respects the safe area.
    @MainActor
    init(_ proxy: GeometryProxy) {
        let safe = proxy.safeAreaInsets
        size = CGSize(
            width: proxy.size.width + safe.leading + safe.trailing,
            height: proxy.size.height + safe.top + safe.bottom
        )
        safeAreaInsets = safe
        isWindowed = Self.detectWindowed(fullSize: size)
        if #available(iOS 26.0, *), isWindowed {
            windowControls = proxy.containerCornerInsets.topLeading
        }
    }
}

private struct PadLayoutContextKey: EnvironmentKey {
    static let defaultValue = PadLayoutContext()
}

extension EnvironmentValues {
    /// Reactive cockpit layout metrics injected by `PadCockpitView`.
    var padLayoutContext: PadLayoutContext {
        get { self[PadLayoutContextKey.self] }
        set { self[PadLayoutContextKey.self] = newValue }
    }

    /// How much of the map, from its bottom edge, is covered by what stands there: the plan, or the dock and
    /// what is above it.
    @Entry var padCoveredBottom: CGFloat = PadMetrics.buttonSize

    /// How much of the map, from its left edge, the plan covers when it stands beside the map.
    @Entry var padCoveredLeft: CGFloat = 0
}

/// Safe-area-respecting floating control placement helper.
///
/// Never wraps `GeometryReader` in `.ignoresSafeArea()`, so `proxy.safeAreaInsets` always reports
/// real reactive SwiftUI safe-area insets and never double-adds safe areas.
private struct FloatingControlPlacementModifier: ViewModifier {
    let alignment: Alignment

    func body(content: Content) -> some View {
        GeometryReader { proxy in
            let ctx = PadLayoutContext(proxy)

            let topPad = ctx.topChromePadding
            let bottomPad = ctx.bottomChromePadding
            let baseLeading = ctx.leadingChromePadding
            let leadingPad = (alignment == .topLeading)
                ? baseLeading + ctx.topRowLeadingExtraPadding
                : baseLeading
            let trailingPad = (alignment == .bottom || alignment == .bottomTrailing)
                ? ctx.bottomTrailingChromePadding
                : ctx.trailingChromePadding

            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: alignment)
                .padding(.top, topPad)
                .padding(.bottom, bottomPad)
                .padding(.leading, leadingPad)
                .padding(.trailing, trailingPad)
        }
    }
}

extension View {
    /// Places a floating control cluster at `alignment` inside safe areas with iPadOS window clearance.
    func floatingControlPlacement(_ alignment: Alignment) -> some View {
        modifier(FloatingControlPlacementModifier(alignment: alignment))
    }
}
