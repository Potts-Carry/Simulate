import FlightDeckKit
import SwiftUI

/// Looks the tail number up in the public registry and offers what it says.
struct PadAircraftRegistryRows: View {
    let editor: PadAircraftEditor

    var body: some View {
        switch editor.lookup {
        case .idle:
            if editor.classification?.supportsOnlineLookup == true {
                PadDivider()
                lookUp("Look up in the FAA registry")
            }
        case .running:
            PadDivider()
            PadPlaceholder(kind: .loading, title: "Looking up \(editor.tail)")
        case let .failed(reason):
            PadDivider()
            PadPlaceholder(kind: .failed, title: "\(editor.tail) could not be looked up", message: reason)
            PadDivider()
            lookUp("Try again")
        case let .found(record):
            PadDivider()
            found(record)
        }
    }

    private func lookUp(_ title: String) -> some View {
        PadActionRow(title: title) { Task { await editor.lookUp() } }
    }

    private func found(_ record: AircraftRegistryRecord) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            if record.isAirframe {
                PadRowLabel(text: name(of: record), detail: details(of: record))
                Text("Equipment and colors on this page stay as they are.")
                    .font(.padNote)
                    .foregroundStyle(.secondary)
            } else {
                PadStatusLabel(
                    status: .caution,
                    text: record.status == .reserved
                        ? "\(record.registration) is reserved, but no aircraft has it"
                        : "\(record.registration) is no longer registered to an aircraft"
                )
            }
            HStack(spacing: PadStyle.Space.medium) {
                if record.isAirframe {
                    Button("Use this") { editor.apply(record) }.padButton(isFirst: true)
                } else if let address = record.modeSHex {
                    Button("Use address \(address)") { editor.apply(record) }.padButton(isFirst: true)
                }
                Button("Not now") { editor.lookup = .idle }.padButton(isFirst: false)
            }
            .controlSize(.large)
        }
        .padRow()
    }

    private func name(of record: AircraftRegistryRecord) -> String {
        record.suggestedDisplayName
            ?? [record.mfrYear, record.manufacturer, record.model].compactMap { $0 }.joined(separator: " ")
    }

    private func details(of record: AircraftRegistryRecord) -> String {
        let wake = record.suggestedWake.flatMap(WakeTurbulenceCategory.init(rawValue:))
        return [
            record.aircraftTypeDesc, record.engineTypeDesc, record.classification,
            record.suggestedIcaoType.map { "type \($0)" },
            wake.map { "wake category \($0.words.lowercased())" },
            record.modeSHex.map { "transponder address \($0)" },
        ].compactMap { $0 }.joined(separator: ", ")
    }
}
