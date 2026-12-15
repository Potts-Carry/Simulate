import AVFoundation
import FlightDeckKit
import SwiftUI

/// Collapsible dark cockpit / Liquid Glass guided tour card above the bottom FPL & GCS bar.
struct PadBriefingTourStrip: View {
    @Bindable var controller: FlightDeckController
    let isAirborne: Bool
    let isMapMode: Bool
    let onFocusStop: (BriefingTourStop) -> Void
    let onOpenAssistant: () -> Void
    let onOpenRawPanel: () -> Void
    let onCollapse: () -> Void

    @State private var narrator = BriefingSpeechNarrator()

    var body: some View {
        if let tour = controller.activeBriefingTour,
           !tour.stops.isEmpty,
           let stop = controller.activeBriefingTourStop {
            VStack(alignment: .leading, spacing: 8) {
                headerRow(stop: stop, tour: tour)

                Text(stop.pilotTakeaway)
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(.white.opacity(0.94))
                    .lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)

                if !stop.factualBadges.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 5) {
                            ForEach(stop.factualBadges, id: \.self) { badge in
                                Text(badge)
                                    .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                                    .foregroundStyle(.white.opacity(0.88))
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(Color.white.opacity(0.11), in: Capsule())
                            }
                        }
                    }
                }

                controlsRow(tourCount: tour.stops.count, stop: stop)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .frame(maxWidth: 680)
            .background(Color.black.opacity(0.84), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .strokeBorder(severityColor(stop.maxSeverity).opacity(0.45), lineWidth: 1.0)
            )
            .shadow(color: .black.opacity(0.35), radius: 14, y: 6)
            .task(id: controller.isBriefingTourAutoPlaying) {
                await runAutoPlayLoop()
            }
            .onChange(of: controller.briefingTourStopIndex) { _, _ in
                if controller.isBriefingTourSpeechEnabled,
                   !isAirborne,
                   isMapMode,
                   let current = controller.activeBriefingTourStop {
                    narrator.speak(controller.briefingSpeechText(for: current))
                }
            }
            .onChange(of: controller.isBriefingTourSpeechEnabled) { _, enabled in
                if enabled, !isAirborne, isMapMode, let current = controller.activeBriefingTourStop {
                    narrator.speak(controller.briefingSpeechText(for: current))
                } else {
                    narrator.stop()
                }
            }
            .onDisappear {
                narrator.stop()
            }
        }
    }

    private func headerRow(stop: BriefingTourStop, tour: BriefingFlightTour) -> some View {
        HStack(spacing: 7) {
            Text(stop.phase.shortTag)
                .font(.system(size: 10, weight: .black, design: .monospaced))
                .foregroundStyle(.black)
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(PadTheme.accent, in: Capsule())

            Text(stop.maxSeverity.rawValue.uppercased())
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .foregroundStyle(severityColor(stop.maxSeverity))
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(severityColor(stop.maxSeverity).opacity(0.16), in: Capsule())

            Text(stop.title)
                .font(.system(size: 13, weight: .bold))
                .foregroundStyle(.white)
                .lineLimit(1)

            Spacer(minLength: 4)

            if controller.isGeneratingBriefingTour {
                ProgressView()
                    .controlSize(.mini)
                    .tint(PadTheme.accent)
            }

            Text(tour.provenance.displayBadge)
                .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(Color.white.opacity(0.08), in: Capsule())

            Text("\(controller.briefingTourStopIndex + 1)/\(tour.stops.count)")
                .font(.system(size: 11, weight: .bold, design: .monospaced))
                .foregroundStyle(.white.opacity(0.82))

            Button(action: {
                controller.isBriefingTourAutoPlaying = false
                narrator.stop()
                onCollapse()
            }) {
                Image(systemName: "chevron.down")
                    .font(.system(size: 12, weight: .bold))
                    .foregroundStyle(.secondary)
                    .padding(4)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Collapse guided briefing tour")
        }
    }

    private func controlsRow(tourCount: Int, stop: BriefingTourStop) -> some View {
        HStack(spacing: 8) {
            Button {
                controller.isBriefingTourAutoPlaying = false
                controller.advanceBriefingTour(delta: -1)
                if let next = controller.activeBriefingTourStop {
                    onFocusStop(next)
                }
            } label: {
                Label("Prev", systemImage: "backward.fill")
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
            }
            .buttonStyle(.bordered)
            .tint(.white.opacity(0.85))
            .controlSize(.mini)
            .disabled(tourCount <= 1)

            Button {
                guard !isAirborne && isMapMode else {
                    controller.isBriefingTourAutoPlaying = false
                    return
                }
                controller.isBriefingTourAutoPlaying.toggle()
            } label: {
                Label(
                    controller.isBriefingTourAutoPlaying ? "Pause" : "Auto",
                    systemImage: controller.isBriefingTourAutoPlaying ? "pause.fill" : "play.fill"
                )
                .font(.system(size: 11, weight: .bold, design: .monospaced))
            }
            .buttonStyle(.borderedProminent)
            .tint(controller.isBriefingTourAutoPlaying ? PadTheme.accent : .gray.opacity(0.35))
            .controlSize(.mini)
            .disabled(isAirborne || !isMapMode || tourCount <= 1)

            Button {
                controller.isBriefingTourSpeechEnabled.toggle()
            } label: {
                Label(
                    "Speak",
                    systemImage: controller.isBriefingTourSpeechEnabled ? "speaker.wave.2.fill" : "speaker.slash"
                )
                .font(.system(size: 11, weight: .bold, design: .monospaced))
            }
            .buttonStyle(.bordered)
            .tint(controller.isBriefingTourSpeechEnabled ? PadTheme.accent : .white.opacity(0.7))
            .controlSize(.mini)
            .disabled(isAirborne || !isMapMode)

            Button {
                controller.isBriefingTourAutoPlaying = false
                controller.advanceBriefingTour(delta: 1)
                if let next = controller.activeBriefingTourStop {
                    onFocusStop(next)
                }
            } label: {
                HStack(spacing: 4) {
                    Text("Next")
                    Image(systemName: "forward.fill")
                }
                .font(.system(size: 11, weight: .bold, design: .monospaced))
            }
            .buttonStyle(.bordered)
            .tint(.white.opacity(0.85))
            .controlSize(.mini)
            .disabled(tourCount <= 1)

            Spacer(minLength: 4)

            Button {
                onFocusStop(stop)
            } label: {
                Image(systemName: "scope")
                    .font(.system(size: 11.5, weight: .bold))
            }
            .buttonStyle(.bordered)
            .tint(.white.opacity(0.8))
            .controlSize(.mini)
            .accessibilityLabel("Re-center on current briefing stop")

            Button(action: onOpenAssistant) {
                Label("Ask", systemImage: "sparkles")
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
            }
            .buttonStyle(.borderedProminent)
            .tint(PadTheme.accent.opacity(0.85))
            .controlSize(.mini)

            Button(action: onOpenRawPanel) {
                Label("Raw/PDF", systemImage: "doc.plaintext")
                    .font(.system(size: 11, weight: .bold, design: .monospaced))
            }
            .buttonStyle(.bordered)
            .tint(.white.opacity(0.8))
            .controlSize(.mini)
        }
    }

    private func runAutoPlayLoop() async {
        guard controller.isBriefingTourAutoPlaying, !isAirborne, isMapMode else { return }
        while !Task.isCancelled && controller.isBriefingTourAutoPlaying && !isAirborne && isMapMode {
            try? await Task.sleep(for: .seconds(4.0))
            guard !Task.isCancelled,
                  controller.isBriefingTourAutoPlaying,
                  !isAirborne,
                  isMapMode else {
                break
            }
            controller.advanceBriefingTour(delta: 1)
            if let stop = controller.activeBriefingTourStop {
                onFocusStop(stop)
            }
        }
    }

    private func severityColor(_ sev: BriefingSeverity) -> Color {
        switch sev {
        case .warning: .red
        case .caution: .orange
        case .advisory: .cyan
        case .info: .secondary
        }
    }
}

/// MainActor wrapper managing `AVSpeechSynthesizer` in `en-US` standard aviation English.
@MainActor
final class BriefingSpeechNarrator {
    private let synth = AVSpeechSynthesizer()

    func speak(_ text: String) {
        stop()
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = AVSpeechSynthesisVoice(language: "en-US")
        utterance.rate = AVSpeechUtteranceDefaultSpeechRate * 1.04
        synth.speak(utterance)
    }

    func stop() {
        if synth.isSpeaking {
            synth.stopSpeaking(at: .immediate)
        }
    }
}
