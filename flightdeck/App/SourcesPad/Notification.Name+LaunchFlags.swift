import Foundation

/// Screens that launch flags open, for checks on a device.
extension Notification.Name {
    /// Opens the account page (`--open-credential`).
    static let openBriefingCredentialPage = Notification.Name("openBriefingCredentialPage")
    /// Opens the briefing panel (`--open-briefing-panel`).
    static let openBriefingPanel = Notification.Name("openBriefingPanel")
    /// Selects the first item listed in the panel (`--select-first-briefing-item`).
    static let selectFirstBriefingItem = Notification.Name("selectFirstBriefingItem")
    /// Opens the briefing PDF at the first listed item (`--open-briefing-pdf`).
    static let openBriefingPdfFirstItem = Notification.Name("openBriefingPdfFirstItem")
    /// Taps the first briefing badge in the synthetic view (`--tap-first-svs-badge`).
    static let tapFirstSvsBriefingBadge = Notification.Name("tapFirstSvsBriefingBadge")
}
