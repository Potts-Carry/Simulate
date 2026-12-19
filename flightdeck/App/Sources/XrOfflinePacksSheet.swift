import FlightDeckKit
import SwiftUI

/// Offline aeronautical data pack manager for `FlightDeckXR`.
/// Reuses `FlightDeckKit`'s `AeroDataPackStore` to inspect and pre-download SHA-256-verified
/// airspace, NAV/runways, procedures, and 3D terrain DEM packs over Wi-Fi before flight.
struct XrOfflinePacksSheet: View {
    @Bindable var controller: FlightDeckController
    @Environment(\.dismiss) private var dismiss

    private var store: AeroDataPackStore { controller.dataPackStore }

    var body: some View {
        NavigationStack {
            List {
                statusSection
                navigationAndAirspaceSection
                terrainSection
            }
            .navigationTitle("Offline Packs")
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .refreshable {
                await store.refreshRemoteCatalog()
            }
            .task {
                await store.refreshRemoteCatalog()
            }
        }
        .frame(minWidth: 560, minHeight: 540)
    }

    private var statusSection: some View {
        let storage = formattedSize(totalStorageBytes)
        let pending = pendingSubscribedCount
        return Section {
            HStack(spacing: 12) {
                Image(systemName: pending == 0 ? "checkmark.circle.fill" : "arrow.down.circle.fill")
                    .font(.title2)
                    .foregroundStyle(pending == 0 ? .green : .orange)
                VStack(alignment: .leading, spacing: 2) {
                    Text(pending == 0 ? "Packs Ready" : "\(pending) \(pending == 1 ? "Pack" : "Packs") Pending Update")
                        .font(.headline)
                    Text(statusSubtitle(storage: storage))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if pending == 0 {
                    Button("Check Now") {
                        Task {
                            await store.refreshRemoteCatalog()
                            store.updateAllSubscriptions()
                        }
                    }
                    .buttonStyle(.bordered)
                    .disabled(store.activity.isBusy)
                } else {
                    Button("Update All") {
                        store.updateAllSubscriptions()
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(store.activity.isBusy)
                }
            }

            if store.activity.isBusy {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text("Downloading · \(Int(store.activity.overallFraction * 100))%")
                            .font(.caption.monospaced().bold())
                        Spacer()
                        Button("Stop All", role: .cancel) {
                            store.stopAllDownloads()
                        }
                        .font(.caption)
                        .buttonStyle(.bordered)
                        .controlSize(.mini)
                    }
                    ProgressView(value: store.activity.overallFraction)
                }
            }
        }
    }

    private var navigationAndAirspaceSection: some View {
        Section {
            nasrBundleRow
            productRow(.faaCifp)
        } header: {
            Text("Airspace, NAV & Runways")
        } footer: {
            Text("Every pack is SHA-256 verified before activation. Expired cycles are never rendered.")
        }
    }

    private var terrainSection: some View {
        Section {
            NavigationLink {
                XrTerrainSheetListView(store: store, set: .terrainGlobal, title: "World Terrain DEM")
            } label: {
                terrainSetRow(.terrainGlobal, title: "World Terrain DEM", symbol: "globe.americas.fill")
            }

            NavigationLink {
                XrTerrainSheetListView(store: store, set: .terrainRegions, title: "Regional Terrain DEM")
            } label: {
                terrainSetRow(.terrainRegions, title: "Detailed Regional DEM", symbol: "mountain.2.fill")
            }
        } header: {
            Text("3D Terrain Elevation (DEM)")
        } footer: {
            Text("Pre-download terrain DEM packs over Wi-Fi so 3D Synthetic Vision terrain works offline with zero cockpit connectivity.")
        }
    }

    private var nasrBundleRow: some View {
        let authorities = AeroDataPackStore.nasrBundleAuthorities
        let phase = store.bundleDownloadPhase(for: authorities)
        let installed = authorities.allSatisfy(isCurrent) && store.isProductBundleSubscribed(authorities)
        let detail = nasrBundleSubtitle(authorities, phase: phase)
        return HStack(spacing: 12) {
            Image(systemName: "square.stack.3d.up.fill")
                .font(.title3)
                .foregroundStyle(.indigo)
                .frame(width: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text("FAA NASR Bundle (Airspace, Waypoints & Surfaces)")
                    .font(.subheadline.bold())
                Text(detail.text)
                    .font(.caption)
                    .foregroundStyle(detail.color)
            }
            Spacer()
            packControl(
                phase: phase,
                isInstalled: installed,
                onDownload: { store.downloadProductBundle(authorities) },
                onCancel: { store.stopProductBundleDownload(authorities) },
                onRemove: store.hasInstalledEdition(in: authorities) ? { store.removeProductBundle(authorities) } : nil
            )
        }
    }

    private func productRow(_ authority: AeroDataAuthority) -> some View {
        let phase = store.activity.phase(of: .product(authority))
        let installed = isCurrent(authority) && store.subscriptions.products.contains(authority)
        let detail = productSubtitle(authority, phase: phase)
        return HStack(spacing: 12) {
            Image(systemName: "point.topleft.down.curvedto.point.bottomright.up")
                .font(.title3)
                .foregroundStyle(.cyan)
                .frame(width: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(authority.title)
                    .font(.subheadline.bold())
                Text(detail.text)
                    .font(.caption)
                    .foregroundStyle(detail.color)
            }
            Spacer()
            packControl(
                phase: phase,
                isInstalled: installed,
                onDownload: { store.downloadProduct(authority) },
                onCancel: { store.stopProductDownload(authority) },
                onRemove: store.hasInstalledEdition(of: authority) ? { store.removeProduct(authority) } : nil
            )
        }
    }

    private func terrainSetRow(_ set: ChartSet, title: String, symbol: String) -> some View {
        let listed = store.currentSheets(of: set)
        let installed = listed.filter(store.isSheetInstalled)
        let detail: String = {
            if listed.isEmpty {
                return store.lastCatalogCheckUtc == nil ? "Checking catalog…" : "None published yet"
            }
            if installed.isEmpty {
                return "\(listed.count) available · tap to choose"
            }
            let bytes = installed.reduce(Int64(0)) { $0 + $1.bytes }
            return "\(installed.count) of \(listed.count) installed · \(formattedSize(bytes))"
        }()
        return HStack(spacing: 12) {
            Image(systemName: symbol)
                .font(.title3)
                .foregroundStyle(.teal)
                .frame(width: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.subheadline.bold())
                Text(detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func packControl(
        phase: AeroDownloadPhase?,
        isInstalled: Bool,
        onDownload: @escaping () -> Void,
        onCancel: @escaping () -> Void,
        onRemove: (() -> Void)?
    ) -> some View {
        if let phase, phase.isActive {
            HStack(spacing: 6) {
                if case let .downloading(frac) = phase {
                    Text("\(Int(frac * 100))%")
                        .font(.caption2.monospaced())
                        .foregroundStyle(.secondary)
                }
                ProgressView()
                    .controlSize(.small)
                Button("Stop", role: .cancel, action: onCancel)
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
            }
        } else if isInstalled {
            HStack(spacing: 6) {
                Image(systemName: "checkmark.circle.fill")
                    .foregroundStyle(.green)
                if let onRemove {
                    Button(role: .destructive, action: onRemove) {
                        Image(systemName: "trash")
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                }
            }
        } else {
            Button("Download", action: onDownload)
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
        }
    }

    private func isCurrent(_ authority: AeroDataAuthority) -> Bool {
        if case .valid = store.validity(for: authority) { return true }
        if case .notYetEffective = store.validity(for: authority) { return true }
        return false
    }

    private func statusSubtitle(storage: String) -> String {
        var parts: [String] = []
        if let checked = store.lastCatalogCheckUtc {
            parts.append("Checked \(checked.formatted(.relative(presentation: .named)))")
        }
        parts.append(totalStorageBytes > 0 ? "\(storage) installed" : "No downloaded packs yet")
        return parts.joined(separator: " · ")
    }

    private var pendingSubscribedCount: Int {
        let nasr = AeroDataPackStore.nasrBundleAuthorities
        let nasrPending = nasr.contains { store.subscriptions.products.contains($0) } && nasr.contains { !isCurrent($0) }
        let cifpPending = store.subscriptions.products.contains(.faaCifp) && !isCurrent(.faaCifp)
        let terrainPending = [ChartSet.terrainGlobal, ChartSet.terrainRegions]
            .flatMap { store.currentSheets(of: $0) }
            .filter { store.subscriptions.sheets.contains($0.key) && !store.isSheetInstalled($0) }
            .count
        return (nasrPending ? 1 : 0) + (cifpPending ? 1 : 0) + terrainPending
    }

    private var totalStorageBytes: Int64 {
        let packs = store.installedPacks.filter { !$0.isBundledSeed }.reduce(Int64(0)) { $0 + $1.sizeBytes }
        let sheets = [ChartSet.terrainGlobal, ChartSet.terrainRegions]
            .flatMap { store.currentSheets(of: $0) + store.upcomingSheets(of: $0) }
            .filter(store.isSheetInstalled)
            .reduce(Int64(0)) { $0 + $1.bytes }
        return packs + sheets
    }

    private func nasrBundleSubtitle(_ authorities: [AeroDataAuthority], phase: AeroDownloadPhase?) -> (text: String, color: Color) {
        switch phase {
        case .queued: return ("Queued…", .secondary)
        case let .downloading(f): return ("Downloading… \(Int(f * 100))%", .secondary)
        case .verifying: return ("Verifying SHA-256…", .secondary)
        case let .failed(msg): return ("Failed: \(msg)", .red)
        case nil: break
        }
        let validities = authorities.map { store.validity(for: $0) }
        for v in validities {
            if case let .expiredInvalid(last, _) = v {
                return ("Expired \(formattedDate(last.effectiveUntilUtc)) · update required", .red)
            }
        }
        if validities.allSatisfy({ $0.activePack != nil }) {
            let earliest = validities.compactMap { $0.activePack?.effectiveUntilUtc }.min() ?? Date()
            return ("Valid until \(formattedDate(earliest))", .secondary)
        }
        let bytes = authorities.compactMap { store.availableCycles(for: $0).first?.bytes }.reduce(Int64(0), +)
        return (bytes > 0 ? formattedSize(bytes) : "Checking catalog…", .secondary)
    }

    private func productSubtitle(_ authority: AeroDataAuthority, phase: AeroDownloadPhase?) -> (text: String, color: Color) {
        switch phase {
        case .queued: return ("Queued…", .secondary)
        case let .downloading(f): return ("Downloading… \(Int(f * 100))%", .secondary)
        case .verifying: return ("Verifying SHA-256…", .secondary)
        case let .failed(msg): return ("Failed: \(msg)", .red)
        case nil: break
        }
        switch store.validity(for: authority) {
        case let .valid(pack, _, hasNext):
            return ("Valid until \(formattedDate(pack.effectiveUntilUtc))\(hasNext ? " · next ready" : "")", .secondary)
        case let .expiredInvalid(last, _):
            return ("Expired \(formattedDate(last.effectiveUntilUtc)) · update required", .red)
        case let .notYetEffective(next, _):
            return ("Starts \(formattedDate(next.effectiveFromUtc))", .orange)
        case .notDownloaded:
            if let entry = store.availableCycles(for: authority).first {
                return (formattedSize(entry.bytes), .secondary)
            }
            return ("Not published yet", .secondary)
        }
    }

    private func formattedDate(_ date: Date) -> String {
        date.formatted(date: .abbreviated, time: .omitted)
    }

    private func formattedSize(_ bytes: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
    }
}

private struct XrTerrainSheetListView: View {
    let store: AeroDataPackStore
    let set: ChartSet
    let title: String

    var body: some View {
        let sheets = store.currentSheets(of: set)
        List {
            if sheets.isEmpty {
                ContentUnavailableView(
                    "No Packs Listed",
                    systemImage: "mountain.2",
                    description: Text("Pull down or check the catalog while connected to Wi-Fi.")
                )
            } else {
                ForEach(sheets) { sheet in
                    let installed = store.isSheetInstalled(sheet)
                    let phase = store.activity.phase(of: .sheet(sheet.key))
                    HStack(spacing: 12) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(sheet.title)
                                .font(.subheadline.bold())
                            Text(ByteCountFormatter.string(fromByteCount: sheet.bytes, countStyle: .file))
                                .font(.caption.monospaced())
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        if let phase, phase.isActive {
                            HStack(spacing: 6) {
                                if case let .downloading(frac) = phase {
                                    Text("\(Int(frac * 100))%")
                                        .font(.caption2.monospaced())
                                        .foregroundStyle(.secondary)
                                }
                                ProgressView().controlSize(.small)
                                Button("Stop", role: .cancel) {
                                    store.stopSheetDownload(id: sheet.id, in: set)
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.mini)
                            }
                        } else if installed {
                            HStack(spacing: 6) {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(.green)
                                Button(role: .destructive) {
                                    store.removeSheet(id: sheet.id, in: set)
                                } label: {
                                    Image(systemName: "trash")
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.mini)
                            }
                        } else {
                            Button("Download") {
                                store.downloadSheets(ids: [sheet.id], in: set)
                            }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.small)
                        }
                    }
                }
            }
        }
        .navigationTitle(title)
        .refreshable {
            await store.refreshRemoteCatalog()
        }
    }
}
