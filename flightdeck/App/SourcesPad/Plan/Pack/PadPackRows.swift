import FlightDeckKit
import SwiftUI

/// Something the flight needs, how it stands, and a control at the end.
private struct PadPackRow<Control: View>: View {
    let title: String
    let status: PadDownloadStatus
    /// A control with words goes below the text when that is large.
    var hasWords = false
    @ViewBuilder let control: Control
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let isStacked = hasWords && textSize.isAccessibilitySize
        let layout = isStacked
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: PadStyle.Space.medium))
            : AnyLayout(HStackLayout(spacing: PadStyle.Space.medium))
        layout {
            PadRowLabel(text: title, detail: status.text, status: status.level)
                .monospacedDigit()
            if !isStacked { Spacer(minLength: PadStyle.Space.small) }
            control
        }
        .padListRow()
    }
}

/// Charts, plates or terrain of the flight.
struct PadPackFilesRow: View {
    let controller: FlightDeckController
    let part: FlightPack.Part
    /// The flight in the list of areas, when it is there.
    let kept: OfflineArea?

    private var store: AeroDataPackStore { controller.dataPackStore }

    var body: some View {
        let phase = AeroDownloadPhase(kept.flatMap { store.progress(of: part.product, for: $0) })
        PadPackRow(title: part.product.title, status: PadDownloadStatus(phase, bytes: 0) ?? status) {
            if part.files != .unpublished {
                PadDownloadControl(
                    name: part.product.noun, phase: phase, isInstalled: part.files == .here,
                    download: { controller.keepFlightPack(only: part.product) },
                    cancel: { if let kept { store.stopFetching(for: kept, only: part.product) } }
                )
                .disabled(store.isOffline && !part.isHere)
            }
        }
    }

    private var status: PadDownloadStatus {
        switch part.files {
        case .unpublished: return PadDownloadStatus(text: "Not published here")
        case .here: return PadDownloadStatus(text: "On this \(PadDevice.name)")
        case .missing(let names, let bytes):
            let size = bytes > 0 ? PadDownloadWords.size(bytes) : nil
            guard !names.isEmpty else { return PadDownloadStatus(text: size.map { "\($0) to download" } ?? "Not here yet") }
            return PadDownloadStatus(text: Self.shortened(names) + (size.map { ": \($0)" } ?? ""))
        }
    }

    /// A long flight crosses more charts than a line has room for.
    private static func shortened(_ names: [String]) -> String {
        guard names.count > 4 else { return names.joined(separator: ", ") }
        return names.prefix(3).joined(separator: ", ") + " and \(names.count - 3) more"
    }
}

/// Navigation data, which is kept for the whole country.
struct PadPackNavigationRow: View {
    let store: AeroDataPackStore
    let product: PadDownloadProduct

    private var editions: [AeroPackValidity] { product.authorities.map { store.validity(for: $0) } }

    private var isHere: Bool { editions.allSatisfy(\.isValidForUse) }

    /// Where nothing is to be done, the flight only needs to know how long that lasts.
    private var status: PadDownloadStatus {
        let status = product.status(in: store)
        guard isHere, status.level == nil, product.phase(in: store) == nil,
              let end = editions.compactMap(\.activePack?.effectiveUntilUtc).min() else { return status }
        return PadDownloadStatus(text: "Valid until \(PadDownloadWords.day(end))")
    }

    var body: some View {
        PadPackRow(title: product.title, status: status) {
            PadDownloadControl(
                name: product.title, phase: product.phase(in: store), isInstalled: isHere,
                download: { store.downloadProductBundle(product.authorities) },
                cancel: { store.stopProductBundleDownload(product.authorities) }
            )
        }
    }
}

/// Weather along the route, with its age.
struct PadPackWeatherRow: View {
    let controller: FlightDeckController

    var body: some View {
        let planning = controller.planning
        let holdings = planning.holdings
        TimelineView(.everyMinute) { timeline in
            PadPackRow(title: "Weather and winds", status: status(holdings, now: timeline.date)) {
                if planning.isLoadingWeather {
                    PadPackSpinner(name: "Getting the weather")
                } else {
                    PadDownloadControl(
                        name: "weather", phase: nil, isInstalled: holdings.missing.isEmpty,
                        download: { Task { await controller.refreshPlan(forceWeather: true) } }, cancel: nil
                    )
                }
            }
        }
        .padListRow(padded: false)
    }

    private func status(_ holdings: WeatherHoldings, now: Date) -> PadDownloadStatus {
        guard let asOf = holdings.asOf else { return PadDownloadStatus(text: "Not here yet") }
        let age = PadFormat.time(asOf, now: now)
        guard !holdings.missing.isEmpty else { return PadDownloadStatus(text: age) }
        let names = holdings.missing.map(\.label).formatted(.list(type: .and))
        return PadDownloadStatus(text: "\(age). Not all of it is here: \(names).", level: .caution)
    }
}

/// NOTAMs and flight restrictions of the flight, with their age.
struct PadPackNoticesRow: View {
    /// `nil` until they were looked up.
    let notices: FlightNotices?
    let isAsking: Bool
    let ask: () -> Void
    let onSignIn: () -> Void

    @State private var isSignedIn = Self.readSignIn()

    var body: some View {
        let needsSignIn = !isAsking && !isSignedIn && notices?.notamsAsOfUtcS == nil
        TimelineView(.everyMinute) { timeline in
            PadPackRow(title: "NOTAMs and TFRs", status: status(now: timeline.date), hasWords: needsSignIn) {
                if isAsking {
                    PadPackSpinner(name: "Getting the NOTAMs")
                } else if needsSignIn {
                    Button("Sign in", action: onSignIn).padButton(isFirst: false)
                } else {
                    PadDownloadControl(
                        name: "NOTAMs", phase: nil, isInstalled: notices?.asOfUtcS != nil, download: ask, cancel: nil
                    )
                }
            }
        }
        .padListRow(padded: false)
        .onReceive(NotificationCenter.default.publisher(for: .oidcSessionDidChange)) { _ in
            isSignedIn = Self.readSignIn()
            if isSignedIn { ask() }
        }
    }

    private static func readSignIn() -> Bool { BriefingSettingsStore().oidcSession?.isSignedIn == true }

    private func status(now: Date) -> PadDownloadStatus {
        if let asOf = notices?.asOfUtcS { return PadDownloadStatus(text: PadFormat.time(Self.date(asOf), now: now)) }
        let restrictions = notices?.restrictionsAsOfUtcS.map { " TFRs are from \(PadFormat.zulu($0))." } ?? ""
        guard notices?.notamsAsOfUtcS == nil else { return PadDownloadStatus(text: "TFRs are not here yet") }
        return PadDownloadStatus(text: (isSignedIn ? "NOTAMs are not here yet." : "NOTAMs need an account.") + restrictions)
    }

    private static func date(_ unix: Int64) -> Date { Date(timeIntervalSince1970: TimeInterval(unix)) }
}

private struct PadPackSpinner: View {
    let name: String

    var body: some View {
        PadSpinner()
            .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            .accessibilityLabel(name)
    }
}

private extension FlightPack.Part {
    var isHere: Bool { files == .here }
}

private extension PadFormat {
    /// A time with its age, as in 01:41Z, 12 min ago.
    static func time(_ date: Date, now: Date) -> String { "\(zulu(date)), \(age(since: date, now: now))" }
}
