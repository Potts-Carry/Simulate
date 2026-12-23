import FlightDeckKit
import SwiftUI

/// The briefing item the map has flown to: what it is, how serious it is, when and where the flight
/// meets it, and the way to the next one.
struct PadBriefingTourStrip: View {
    @Environment(\.padLayoutContext) private var layoutContext
    @Environment(\.dynamicTypeSize) private var textSize
    @Bindable var controller: FlightDeckController
    let isAirborne: Bool
    let isMapMode: Bool
    let onFocusStop: (BriefingTourStop) -> Void
    let onOpenDetail: () -> Void
    let onOpenAssistant: () -> Void
    let onOpenRawPanel: () -> Void
    let onCollapse: () -> Void

    @State private var narrator = BriefingSpeechNarrator()

    /// Playing and reading aloud would distract in flight, and playing moves the map away from the aircraft.
    private var canPlay: Bool { !isAirborne && isMapMode }

    /// Beside large text the buttons would leave it only a few letters per line.
    private var stacksHeader: Bool {
        layoutContext.availableWidth < (textSize.isAccessibilitySize ? 500 : textSize > .xLarge ? 360 : 0)
    }

    var body: some View {
        if let tour = controller.activeBriefingTour,
           !tour.stops.isEmpty,
           let stop = controller.activeBriefingTourStop {
            card(tour: tour, stop: stop, entries: controller.briefingEntries(of: stop))
                .frame(maxWidth: min(560, max(260, layoutContext.availableWidth - 24)))
                .padFloatingPanel()
                // The card floats over the map and has to leave most of it free. The details have the full text size.
                .dynamicTypeSize(...DynamicTypeSize.accessibility1)
                .accessibilityElement(children: .contain)
                .task(id: controller.isBriefingTourAutoPlaying) {
                    await play()
                }
                .onChange(of: canPlay) { _, canPlay in
                    guard !canPlay else { return }
                    controller.isBriefingTourAutoPlaying = false
                    narrator.stop()
                }
                .onChange(of: controller.briefingTourStopIndex) { _, _ in
                    if controller.isBriefingTourSpeechEnabled { speak() }
                }
                .onChange(of: controller.isBriefingTourSpeechEnabled) { _, isOn in
                    if isOn { speak() } else { narrator.stop() }
                }
                .onDisappear {
                    narrator.stop()
                }
        }
    }

    private func card(tour: BriefingFlightTour, stop: BriefingTourStop, entries: [PadBriefingEntry]) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            if stacksHeader {
                HStack(spacing: 0) {
                    Spacer()
                    headerButtons
                }
                .padding(.trailing, PadStyle.Space.small)
            } else {
                HStack(alignment: .top, spacing: PadStyle.Space.small) {
                    headline(tour: tour, stop: stop, entries: entries)
                        .padding(.top, PadStyle.Space.small)
                    Spacer(minLength: 0)
                    headerButtons
                }
                .padding(.leading, PadStyle.Space.large)
                .padding(.trailing, PadStyle.Space.small)
            }
            PadFittedScroll(limit: layoutContext.availableHeight * (layoutContext.isShortHeight ? 0.3 : 0.4)) {
                VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                    if stacksHeader {
                        headline(tour: tour, stop: stop, entries: entries).padding(.horizontal, PadStyle.Space.large)
                    }
                    PadBriefingWrittenSummary(tour: tour, stop: stop, isWriting: controller.isGeneratingBriefingTour)
                        .padding(.horizontal, PadStyle.Space.large)
                    if entries.count > 1 {
                        PadBriefingItemPicker(entries: entries, selectedId: controller.briefingSubSelectedItemId) { id in
                            controller.pulseBriefingSubItem(controller.briefingSubSelectedItemId == id ? nil : id)
                        }
                    }
                    details(of: stop, entries: entries, hasSummary: tour.isWrittenByModel(stop))
                }
            }
            PadBriefingTourControls(
                position: controller.briefingTourStopIndex, count: tour.stops.count,
                isPlaying: controller.isBriefingTourAutoPlaying, canPlay: canPlay, canCenter: canPlay,
                onStep: step,
                onPlay: { controller.isBriefingTourAutoPlaying = canPlay && !controller.isBriefingTourAutoPlaying },
                onCenter: { onFocusStop(stop) }
            )
            .padding(.horizontal, PadStyle.Space.medium)
        }
        .padding(.top, PadStyle.Space.small)
        .padding(.bottom, PadStyle.Space.medium)
    }

    private func headline(tour: BriefingFlightTour, stop: BriefingTourStop, entries: [PadBriefingEntry]) -> some View {
        let single = entries.count == 1 ? entries.first : nil
        let words = single?.headline ?? (entries.isEmpty ? stop.title : entries.headline)
        return PadBriefingHeadline(
            status: stop.maxSeverity.status,
            title: tour.isWrittenByModel(stop) ? stop.title : words,
            detail: single?.statusLine ?? entries.statusLine(stop.maxSeverity)
        )
        .accessibilityAddTraits(.isHeader)
    }

    // MARK: - Facts

    @ViewBuilder
    private func details(of stop: BriefingTourStop, entries: [PadBriefingEntry], hasSummary: Bool) -> some View {
        let isGroup = entries.count > 1
        let chosen = isGroup ? entries.first { $0.id == controller.briefingSubSelectedItemId } : entries.first
        Button(action: onOpenDetail) {
            HStack(spacing: PadStyle.Space.medium) {
                VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                    if let chosen {
                        if isGroup {
                            // The chip above carries the number, and the headline often the rest.
                            let isSaid = chosen.seriousness == entries.statusLine(stop.maxSeverity)
                            PadBriefingHeadline(
                                status: chosen.status, title: chosen.headline, detail: isSaid ? nil : chosen.seriousness, font: .padBody
                            )
                        }
                        PadBriefingItemFacts(entry: chosen)
                        if !hasSummary {
                            PadBriefingFact(symbol: "text.alignleft", text: chosen.shortText)
                                .foregroundStyle(.secondary)
                                .lineLimit(layoutContext.isShortHeight ? 1 : textSize.isAccessibilitySize ? 4 : 2)
                        }
                    } else {
                        if let passing = entries.passing { PadBriefingFact(symbol: "clock", text: passing) }
                        if let place = entries.place { PadBriefingFact(symbol: "mappin.and.ellipse", text: place) }
                        if let conflict = entries.altitudeConflict {
                            PadBriefingFact(symbol: PadStatus.caution.symbol, text: conflict, status: .caution)
                        }
                        PadBriefingFact(symbol: "list.bullet", text: "Choose one of them, or open all details")
                    }
                }
                Spacer(minLength: 0)
                PadDisclosure()
            }
            .padding(.horizontal, PadStyle.Space.large)
            .frame(minHeight: PadStyle.target)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint("Opens the full text and the questions about it")
    }

    // MARK: - Actions

    private var headerButtons: some View {
        HStack(spacing: 0) { actions }
    }

    @ViewBuilder
    private var actions: some View {
        if controller.isBriefingTourSpeechEnabled {
            Button { controller.isBriefingTourSpeechEnabled = false } label: {
                Image(systemName: "speaker.wave.2.fill").frame(width: PadStyle.target, height: PadStyle.target)
            }
            .accessibilityLabel("Stop reading aloud")
        }
        Menu {
            Button("Ask about the briefing", systemImage: "text.bubble", action: onOpenAssistant)
            Button("Open the briefing", systemImage: "list.bullet", action: onOpenRawPanel)
            Toggle("Read aloud", systemImage: "speaker.wave.2", isOn: $controller.isBriefingTourSpeechEnabled)
                .disabled(!canPlay)
            if isAirborne { Text("Play and Read aloud work on the ground only") }
        } label: {
            Image(systemName: "ellipsis.circle").frame(width: PadStyle.target, height: PadStyle.target)
        }
        .accessibilityLabel("More for this item")
        Button {
            controller.isBriefingTourAutoPlaying = false
            narrator.stop()
            onCollapse()
        } label: {
            Image(systemName: "chevron.down").frame(width: PadStyle.target, height: PadStyle.target)
        }
        .accessibilityLabel("Close the item")
        .accessibilityHint("The briefing stays")
    }

    private func step(_ delta: Int) {
        controller.isBriefingTourAutoPlaying = false
        controller.advanceBriefingTour(delta: delta)
        if let stop = controller.activeBriefingTourStop {
            onFocusStop(stop)
        }
    }

    // MARK: - Playing and reading aloud

    private func play() async {
        while !Task.isCancelled, controller.isBriefingTourAutoPlaying, canPlay {
            if let stop = controller.activeBriefingTourStop, stop.itemIds.count > 1 {
                // The map already shows the whole group, so its items stand out in turn where they are.
                for id in stop.itemIds.prefix(4) {
                    guard !Task.isCancelled, controller.isBriefingTourAutoPlaying, canPlay else { return }
                    controller.pulseBriefingSubItem(id)
                    try? await Task.sleep(for: .seconds(1.2))
                }
            } else {
                try? await Task.sleep(for: .seconds(3.6))
            }
            await narrator.waitUntilSilent()
            guard !Task.isCancelled, controller.isBriefingTourAutoPlaying, canPlay else { return }
            controller.advanceBriefingTour(delta: 1)
            if let stop = controller.activeBriefingTourStop {
                onFocusStop(stop)
            }
        }
    }

    private func speak() {
        guard canPlay, let tour = controller.activeBriefingTour, let stop = controller.activeBriefingTourStop else { return }
        let entries = controller.briefingEntries(of: stop)
        if tour.isWrittenByModel(stop) || entries.isEmpty {
            narrator.speak("\(stop.title). \(entries.statusLine(stop.maxSeverity)). \(stop.pilotTakeaway)".spokenUnits)
        } else if entries.count == 1 {
            narrator.speak(entries[0].spoken)
        } else {
            narrator.speak("\(entries.statusLine(stop.maxSeverity)). \(entries.spoken)")
        }
    }
}
