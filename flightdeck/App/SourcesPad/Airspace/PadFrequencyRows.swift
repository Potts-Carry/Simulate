import FlightDeckKit
import SwiftUI

/// Radio frequencies in the order in which a flight uses them. Military ones open on request.
struct PadFrequencyRows: View {
    let frequencies: [CommFrequencyItem]
    @State private var showsMilitary = false

    var body: some View {
        let civil = CommFrequencyBucket.allCases.flatMap { bucket in
            frequencies.filter { !$0.isUhf && $0.bucket == bucket }
        }
        let military = frequencies.filter(\.isUhf)
        rows(civil)
        if !military.isEmpty {
            if !civil.isEmpty { PadDivider() }
            Button { withAnimation(.snappy) { showsMilitary.toggle() } } label: {
                HStack {
                    Text("Military frequencies").font(.padBody)
                    Spacer(minLength: PadStyle.Space.medium)
                    Text("\(military.count)").font(.padValue).foregroundStyle(.secondary)
                    PadDisclosure(isOpen: showsMilitary)
                }
                .padRow()
                .accessibilityElement(children: .combine)
            }
            .buttonStyle(.plain)
            .accessibilityValue(showsMilitary ? "Expanded" : "Collapsed")
            if showsMilitary {
                PadDivider()
                rows(military)
            }
        }
    }

    private func rows(_ items: [CommFrequencyItem]) -> some View {
        ForEach(Array(items.enumerated()), id: \.offset) { index, item in
            if index > 0 { PadDivider() }
            PadFrequencyRow(frequency: item)
        }
    }
}

/// Who answers, when, and on which frequency or telephone number.
private struct PadFrequencyRow: View {
    let frequency: CommFrequencyItem

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.medium) {
                service.fixedSize(horizontal: true, vertical: false)
                Spacer(minLength: PadStyle.Space.medium)
                number
            }
            HStack(spacing: PadStyle.Space.medium) {
                service
                Spacer(minLength: PadStyle.Space.medium)
                number
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }

    private var service: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(frequency.displayTitle).font(.padBody)
            Group {
                if let hours = frequency.formattedHours { Text("Hours \(hours)") }
                ForEach(frequency.formattedPhones, id: \.self) { phone in
                    Text("Telephone \(phone)").textSelection(.enabled)
                }
                if let detail = frequency.detailSubtitle { Text(detail) }
            }
            .font(.padNote)
            .foregroundStyle(.secondary)
        }
        .multilineTextAlignment(.leading)
    }

    @ViewBuilder
    private var number: some View {
        if !frequency.isPhoneOnly, !frequency.displayFrequency.isEmpty {
            Text(frequency.displayFrequency)
                .font(.padValue.weight(.semibold))
                .textSelection(.enabled)
                .fixedSize()
        }
    }
}
