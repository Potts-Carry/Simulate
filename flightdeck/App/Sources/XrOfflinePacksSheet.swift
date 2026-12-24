import FlightDeckKit
import SwiftUI

/// Offline aeronautical data pack manager for `FlightDeckXR`.
/// Reuses `FlightDeckKit`'s `AeroDataPackStore` and an interactive `maplibre-rs` coverage globe
/// matching iPad's terrain region-selector and Download All workflow.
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
        .frame(minWidth: 620, minHeight: 620)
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
        Section("Airspace, NAV & Runways") {
            nasrBundleRow
            productRow(.faaCifp)
        }
    }

    private var terrainSection: some View {
        Section {
            NavigationLink {
                XrTerrainSheetListView(store: store, set: .terrainGlobal, title: "World Terrain")
            } label: {
                terrainSetRow(.terrainGlobal, title: "World Terrain", symbol: "globe.americas.fill")
            }

            NavigationLink {
                XrTerrainSheetListView(store: store, set: .terrainRegions, title: "Detailed Terrain")
            } label: {
                terrainSetRow(.terrainRegions, title: "Detailed Terrain", symbol: "mountain.2.fill")
            }
        } header: {
            Text("3D Terrain Elevation (DEM)")
        } footer: {
            Text("World Terrain gives 3D terrain anywhere offline. Detailed Terrain adds full resolution for regions you select on the globe or via Download All.")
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
                return "\(listed.count) available · choose regions or Download All"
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
        case .verifying: return ("Verifying…", .secondary)
        case let .failed(msg): return ("Download failed: \(msg)", .red)
        case nil: break
        }
        let validities = authorities.map { store.validity(for: $0) }
        for v in validities {
            if case let .expiredInvalid(last, _) = v {
                return ("Expired \(formattedDate(last.effectiveUntilUtc)) · update required", .red)
            }
        }
        if validities.allSatisfy({ $0.activePack != nil }) {
            let validPacks = validities.compactMap(\.activePack)
            let earliest = validPacks.map(\.effectiveUntilUtc).min() ?? Date()
            let allBundled = validPacks.allSatisfy(\.isBundledSeed)
            var text = (allBundled ? "Built-in, valid until " : "Valid until ") + formattedDate(earliest)
            text += validPacks.compactMap(\.correction).map { " · \($0.note)" }.joined()
            if !store.isProductBundleSubscribed(authorities) {
                text += " · download to keep updated"
            }
            return (text, .secondary)
        }
        let bytes = authorities.compactMap { store.availableCycles(for: $0).first?.bytes }.reduce(Int64(0), +)
        return (bytes > 0 ? formattedSize(bytes) : "Checking catalog…", .secondary)
    }

    private func productSubtitle(_ authority: AeroDataAuthority, phase: AeroDownloadPhase?) -> (text: String, color: Color) {
        switch phase {
        case .queued: return ("Queued…", .secondary)
        case let .downloading(f): return ("Downloading… \(Int(f * 100))%", .secondary)
        case .verifying: return ("Verifying…", .secondary)
        case let .failed(msg): return ("Download failed: \(msg)", .red)
        case nil: break
        }
        switch store.validity(for: authority) {
        case let .valid(pack, _, hasNext):
            var text = (pack.isBundledSeed ? "Built-in, valid until " : "Valid until ") + formattedDate(pack.effectiveUntilUtc)
            text += pack.correction.map { " · \($0.note)" } ?? ""
            if !store.subscriptions.products.contains(authority) {
                text += " · download to keep updated"
            } else if hasNext {
                text += " · next edition ready"
            }
            return (text, .secondary)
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

/// Interactive terrain pack selector matching iPad's `PadChartSetView`:
/// `maplibre-rs` coverage globe + tap-to-multi-select + `Download All` + batch action bar.
private struct XrTerrainSheetListView: View {
    let store: AeroDataPackStore
    let set: ChartSet
    let title: String

    @State private var query = ""
    @State private var selectedIds: Set<String> = []
    @State private var confirmingRemoveAll = false
    @State private var confirmingRemoveSelected = false
    @State private var mapFocusRequest: XrCoverageFocusRequest?

    private var listedIds: [String] { store.listedSheetIds(in: set) }
    private var supportsMultiSelect: Bool { listedIds.count > 1 }
    private var singularLabel: String { self.set == .terrainGlobal ? "pack" : "region" }
    private var pluralLabel: String { self.set == .terrainGlobal ? "packs" : "regions" }

    var body: some View {
        List {
            if listedIds.isEmpty {
                ContentUnavailableView(
                    "No \(pluralLabel.capitalized) Listed",
                    systemImage: "mountain.2",
                    description: Text("Pull down or check the catalog while connected to Wi-Fi.")
                )
            } else {
                summarySection
                coverageSection
                let kept = filtered.filter { store.isSubscribed($0, in: set) }
                let other = filtered.filter { !store.isSubscribed($0, in: set) }
                if !kept.isEmpty {
                    Section {
                        ForEach(kept, id: \.self, content: row)
                    } header: {
                        sectionHeader(title: "On This Vision Pro", ids: kept)
                    }
                }
                if !other.isEmpty {
                    Section {
                        ForEach(other, id: \.self, content: row)
                    } header: {
                        sectionHeader(title: "Available", ids: other)
                    }
                }
            }
        }
        .navigationTitle(title)
        .searchable(text: $query, prompt: "Search \(pluralLabel)")
        .refreshable {
            await store.refreshRemoteCatalog()
        }
        .safeAreaInset(edge: .bottom) {
            if supportsMultiSelect, !selectedIds.isEmpty {
                batchActionBar
            }
        }
        .onChange(of: listedIds) { _, currentIds in
            selectedIds = selectedIds.intersection(Set(currentIds))
        }
        .confirmationDialog(
            "Remove all \(title) from this Vision Pro?",
            isPresented: $confirmingRemoveAll,
            titleVisibility: .visible
        ) {
            Button("Remove All", role: .destructive) { store.removeAllSheets(in: set) }
        }
        .confirmationDialog(
            "Remove \(installedSelectedIds.count) selected \(installedSelectedIds.count == 1 ? singularLabel : pluralLabel)?",
            isPresented: $confirmingRemoveSelected,
            titleVisibility: .visible
        ) {
            Button("Remove Selected", role: .destructive) { removeSelected() }
        }
    }

    private var summarySection: some View {
        let current = store.currentSheets(of: set)
        let installed = current.filter(store.isSheetInstalled)
        let missing = current.filter { !store.isSheetInstalled($0) }
        let missingBytes = missing.reduce(Int64(0)) { $0 + $1.bytes }
        let busyHere = store.isDownloading(in: set)
        return Section {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(installed.count) of \(current.count) \(pluralLabel) downloaded")
                            .font(.headline)
                        Text(validityLine)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    if busyHere {
                        Button("Stop", role: .cancel) { store.stopSheetDownloads(in: set) }
                            .buttonStyle(.bordered)
                    } else if !missing.isEmpty {
                        Button("Download All") { store.downloadAllSheets(in: set) }
                            .buttonStyle(.borderedProminent)
                    }
                }
                if store.activity.isBusy {
                    ProgressView(value: store.activity.overallFraction)
                } else if !missing.isEmpty {
                    Text("Download All fetches the remaining \(missing.count) \(pluralLabel) (\(formattedSize(missingBytes))).")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .padding(.vertical, 2)
        } footer: {
            if !installed.isEmpty {
                Button("Remove All \(pluralLabel.capitalized)…", role: .destructive) { confirmingRemoveAll = true }
                    .font(.footnote)
            }
        }
    }

    @ViewBuilder
    private var coverageSection: some View {
        let items = coverageItems
        if items.count == 1 || CoverageArea.distinguish(items.map(\.area)) {
            Section {
                XrCoverageMap(
                    items: items,
                    selectedIds: $selectedIds,
                    focusRequest: mapFocusRequest
                )
                .frame(height: 320)
                .listRowInsets(EdgeInsets())
            } footer: {
                HStack(spacing: 12) {
                    legend("Downloaded", .installed)
                    legend("Downloading", .downloading)
                    legend("Available", .available)
                    if items.count > 1 {
                        selectedLegend
                        Spacer()
                        Text("Tap regions to multi-select")
                    } else {
                        Spacer()
                    }
                }
                .font(.footnote)
            }
        }
    }

    private var coverageItems: [CoverageMapItem] {
        store.listedSheetIds(in: set).compactMap { id in
            guard let sheet = listed(id),
                  let area = CoverageArea(id: id, bounds: sheet.bounds, coverage: sheet.coverage) else { return nil }
            let state: CoverageMapState = switch store.activity.phase(of: .sheet(sheet.key)) {
            case .failed: .failed
            case .some: .downloading
            case nil: store.isSubscribed(id, in: set) && store.isSheetInstalled(sheet) ? .installed : .available
            }
            return CoverageMapItem(area: area, title: sheet.title, state: state)
        }
    }

    private func row(_ id: String) -> some View {
        let current = store.currentSheet(id: id, in: set)
        let upcoming = store.upcomingSheet(id: id, in: set)
        let sheet = current ?? upcoming
        let installed = store.isSubscribed(id, in: set)
            && (current.map(store.isSheetInstalled) ?? true)
            && (upcoming.map(store.isSheetInstalled) ?? true)
        let phase = store.activity.phase(of: .sheet(set.keyPrefix + id))
        let isSelected = supportsMultiSelect && selectedIds.contains(id)
        return HStack(spacing: 12) {
            if supportsMultiSelect {
                Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                    .font(.title3)
                    .foregroundStyle(isSelected ? Color.yellow : Color.secondary.opacity(0.45))
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(sheet?.title ?? id)
                    .font(.subheadline.bold())
                if let states = sheet?.states, !states.isEmpty {
                    Text(states.joined(separator: ", "))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                Text(rowSubtitle(phase: phase, bytes: sheet?.bytes ?? 0))
                    .font(.caption.monospaced())
                    .foregroundStyle(isFailure(phase) ? .red : .secondary)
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
                        store.stopSheetDownload(id: id, in: set)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                }
            } else if installed {
                HStack(spacing: 6) {
                    Image(systemName: "checkmark.circle.fill")
                        .foregroundStyle(.green)
                    Button(role: .destructive) {
                        store.removeSheet(id: id, in: set)
                    } label: {
                        Image(systemName: "trash")
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.mini)
                }
            } else {
                Button("Download") {
                    store.downloadSheets(ids: [id], in: set)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.small)
            }
        }
        .listRowBackground(isSelected ? Color.yellow.opacity(0.08) : nil)
        .contentShape(Rectangle())
        .onTapGesture { toggleSelection(id) }
        .contextMenu {
            if let sheet,
               let area = CoverageArea(id: id, bounds: sheet.bounds, coverage: sheet.coverage),
               area.isLocalized {
                Button("Show on Map", systemImage: "scope") {
                    mapFocusRequest = XrCoverageFocusRequest(areas: [area])
                }
            }
            if installed {
                Button("Remove Download", systemImage: "trash", role: .destructive) {
                    store.removeSheet(id: id, in: set)
                }
            } else {
                Button("Download", systemImage: "arrow.down.circle") {
                    store.downloadSheets(ids: [id], in: set)
                }
            }
        }
    }

    @ViewBuilder
    private func sectionHeader(title: String, ids: [String]) -> some View {
        HStack {
            Text(title)
            Spacer()
            if supportsMultiSelect, ids.count > 1 {
                let allPicked = ids.allSatisfy { selectedIds.contains($0) }
                Button(allPicked ? "Deselect \(query.isEmpty ? "All" : "Visible")" : "Select \(query.isEmpty ? "All" : "Visible") (\(ids.count))") {
                    if allPicked {
                        selectedIds.subtract(ids)
                    } else {
                        selectedIds.formUnion(ids)
                    }
                }
                .font(.caption.weight(.medium))
                .textCase(nil)
            }
        }
    }

    private var batchActionBar: some View {
        let missing = missingSelectedIds
        let active = activeSelectedIds
        let installed = installedSelectedIds
        return VStack(spacing: 0) {
            Divider()
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(selectedIds.count) selected")
                        .font(.subheadline.weight(.semibold))
                        .monospacedDigit()
                    Text(missing.isEmpty ? "Already downloaded" : "\(missing.count) to download · \(formattedSize(missingSelectedBytes))")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                }
                Spacer()
                if !active.isEmpty {
                    Button("Stop (\(active.count))", role: .cancel) {
                        for id in active { store.stopSheetDownload(id: id, in: set) }
                    }
                    .buttonStyle(.bordered)
                }
                if !installed.isEmpty && active.isEmpty {
                    Button("Remove (\(installed.count))", role: .destructive) {
                        if installed.count > 1 {
                            confirmingRemoveSelected = true
                        } else {
                            removeSelected()
                        }
                    }
                    .buttonStyle(.bordered)
                }
                if !missing.isEmpty {
                    Button("Download (\(missing.count))") {
                        store.downloadSheets(ids: missing, in: set)
                        selectedIds.subtract(missing)
                    }
                    .buttonStyle(.borderedProminent)
                }
                Button("Clear") { selectedIds.removeAll() }
                    .buttonStyle(.borderless)
                    .font(.subheadline)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 12)
        }
        .background(.ultraThinMaterial)
    }

    private func legend(_ label: String, _ state: CoverageMapState) -> some View {
        HStack(spacing: 5) {
            RoundedRectangle(cornerRadius: 2)
                .fill(state.xrFill)
                .overlay(RoundedRectangle(cornerRadius: 2).strokeBorder(state.xrStroke, lineWidth: 1))
                .frame(width: 12, height: 9)
            Text(label)
        }
    }

    private var selectedLegend: some View {
        HStack(spacing: 5) {
            RoundedRectangle(cornerRadius: 2)
                .fill(Color.yellow.opacity(0.35))
                .overlay(RoundedRectangle(cornerRadius: 2).strokeBorder(Color.yellow, lineWidth: 1.4))
                .frame(width: 12, height: 9)
            Text("Selected")
        }
    }

    private var filtered: [String] {
        guard !query.isEmpty else { return listedIds }
        return listedIds.filter { id in
            let sheet = listed(id)
            return (sheet?.title ?? id).localizedCaseInsensitiveContains(query)
                || (sheet?.states ?? []).contains { $0.caseInsensitiveCompare(query) == .orderedSame }
        }
    }

    private var selectedOrderedIds: [String] { listedIds.filter { selectedIds.contains($0) } }

    private var missingSelectedIds: [String] {
        selectedOrderedIds.filter { id in
            if store.activity.phase(of: .sheet(set.keyPrefix + id))?.isActive == true { return false }
            let subscribed = store.isSubscribed(id, in: set)
            let curReady = store.currentSheet(id: id, in: set).map(store.isSheetInstalled) ?? true
            let nextReady = store.upcomingSheet(id: id, in: set).map(store.isSheetInstalled) ?? true
            return !(subscribed && curReady && nextReady)
        }
    }

    private var activeSelectedIds: [String] {
        selectedOrderedIds.filter { store.activity.phase(of: .sheet(set.keyPrefix + $0))?.isActive == true }
    }

    private var installedSelectedIds: [String] {
        selectedOrderedIds.filter { store.isSubscribed($0, in: set) }
    }

    private var missingSelectedBytes: Int64 {
        missingSelectedIds.reduce(Int64(0)) { total, id in
            let cur = store.currentSheet(id: id, in: set).flatMap { store.isSheetInstalled($0) ? nil : $0.bytes } ?? 0
            let next = store.upcomingSheet(id: id, in: set).flatMap { store.isSheetInstalled($0) ? nil : $0.bytes } ?? 0
            return total + (cur > 0 ? cur : (listed(id)?.bytes ?? 0)) + next
        }
    }

    private var validityLine: String {
        guard let first = store.currentSheets(of: set).first else { return "Next edition published" }
        var line = "Valid until \(first.effectiveUntilUtc.formatted(date: .abbreviated, time: .omitted))"
        if let next = store.upcomingSheets(of: set).first {
            line += " · next \(next.effectiveFromUtc.formatted(date: .abbreviated, time: .omitted)) published"
        }
        return line
    }

    private func listed(_ id: String) -> ChartSheets.Sheet? {
        store.currentSheet(id: id, in: set) ?? store.upcomingSheet(id: id, in: set)
    }

    private func toggleSelection(_ id: String) {
        guard supportsMultiSelect else { return }
        if selectedIds.contains(id) {
            selectedIds.remove(id)
        } else {
            selectedIds.insert(id)
        }
    }

    private func removeSelected() {
        for id in installedSelectedIds {
            store.removeSheet(id: id, in: set)
            selectedIds.remove(id)
        }
    }

    private func isFailure(_ phase: AeroDownloadPhase?) -> Bool {
        if case .failed = phase { return true }
        return false
    }

    private func rowSubtitle(phase: AeroDownloadPhase?, bytes: Int64) -> String {
        let size = formattedSize(bytes)
        switch phase {
        case .queued: return "Waiting · \(size)"
        case let .downloading(frac): return "\(formattedSize(Int64(Double(bytes) * frac))) of \(size)"
        case .verifying: return "Verifying…"
        case let .failed(msg): return "Failed: \(msg)"
        case nil: return size
        }
    }

    private func formattedSize(_ bytes: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
    }
}
