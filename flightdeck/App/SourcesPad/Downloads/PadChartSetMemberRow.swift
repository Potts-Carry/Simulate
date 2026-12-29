import FlightDeckKit
import SwiftUI

/// Member of a chart set. A tap selects it, when the set has more than one.
struct PadChartSetMemberRow: View {
    let store: AeroDataPackStore
    let member: PadChartSetMember
    /// Absent when there is nothing to select from.
    let isSelected: Bool?
    let onSelect: () -> Void
    let onShowOnMap: (CoverageArea) -> Void

    private var phase: AeroDownloadPhase? { store.activity.phase(of: member.item) }

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            if let isSelected {
                Button(action: onSelect) {
                    HStack(spacing: PadStyle.Space.medium) {
                        Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                            .font(.title3)
                            .foregroundStyle(isSelected ? AnyShapeStyle(PadTheme.accent) : AnyShapeStyle(.tertiary))
                        label
                    }
                    .frame(minHeight: PadStyle.target)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isSelected ? .isSelected : [])
            } else {
                label
            }
            PadDownloadControl(
                name: member.title, phase: phase, isInstalled: member.isComplete, download: download,
                cancel: { store.stopSheetDownload(id: member.id, in: member.set) }
            )
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.small)
        .padListRow(padded: false)
        .swipeActions(edge: .trailing) {
            if member.isOwn { Button("Remove", role: .destructive, action: remove) }
        }
        .contextMenu {
            if let isSelected {
                Button(
                    isSelected ? "Deselect" : "Select", systemImage: isSelected ? "circle" : "checkmark.circle",
                    action: onSelect
                )
            }
            if let area = member.area, area.isLocalized {
                Button("Show on map", systemImage: "scope") { onShowOnMap(area) }
            }
            if member.isOwn {
                Button("Remove", systemImage: "trash", role: .destructive, action: remove)
            } else if !member.isKept {
                Button("Download", systemImage: "arrow.down.circle", action: download)
            }
        }
    }

    private var label: some View {
        let status = member.status(phase)
        return VStack(alignment: .leading, spacing: 2) {
            Text(member.title).font(.padBody)
            if !member.places.isEmpty {
                Text(member.places).font(.padNote).foregroundStyle(.secondary).lineLimit(1)
            }
            if let level = status.level {
                PadStatusLabel(status: level, text: status.text)
            } else {
                Text(status.text).font(.padNote).foregroundStyle(.secondary)
            }
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func download() { store.downloadSheets(ids: [member.id], in: member.set) }

    private func remove() { store.removeSheet(id: member.id, in: member.set) }
}
