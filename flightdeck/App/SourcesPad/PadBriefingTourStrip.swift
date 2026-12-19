import AVFoundation
import FlightDeckKit
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Collapsible dark cockpit / Liquid Glass guided tour card above the bottom FPL & GCS bar.
struct PadBriefingTourStrip: View {
    @Environment(\.padLayoutContext) private var layoutContext
    @Bindable var controller: FlightDeckController
    let isAirborne: Bool
    let isMapMode: Bool
    let onFocusStop: (BriefingTourStop) -> Void
    let onOpenDetail: () -> Void
    let onOpenAssistant: () -> Void
    let onOpenRawPanel: () -> Void
    let onCollapse: () -> Void

    @State private var narrator = BriefingSpeechNarrator()

    var body: some View {
        let maxCardWidth = min(740, max(260, layoutContext.availableWidth - 24))

        if let tour = controller.activeBriefingTour,
           !tour.stops.isEmpty,
           let stop = controller.activeBriefingTourStop {
            VStack(alignment: .leading, spacing: 8) {
                headerRow(stop: stop, tour: tour)

                Text(stop.pilotTakeaway)
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(.white.opacity(0.94))
                    .lineLimit(layoutContext.isShortHeight ? 1 : 2)
                    .fixedSize(horizontal: false, vertical: true)

                if stop.itemIds.count > 1 {
                    subHighlightPillsRow(stop: stop)
                } else if !stop.factualBadges.isEmpty {
                    badgesRow(stop.factualBadges)
                }

                controlsRow(tourCount: tour.stops.count, stop: stop)
            }
            .padding(.horizontal, layoutContext.isCompact ? 11 : 14)
            .padding(.vertical, layoutContext.isShortHeight ? 8 : 10)
            .frame(maxWidth: maxCardWidth)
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

    private func subHighlightPillsRow(stop: BriefingTourStop) -> some View {
        let pairs = Array(zip(stop.itemIds, stop.subHighlightLabels))
        return ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(pairs, id: \.0) { itemId, label in
                        let isPulsed = controller.briefingSubSelectedItemId == itemId
                        Button {
                            controller.pulseBriefingSubItem(isPulsed ? nil : itemId)
                        } label: {
                            HStack(spacing: 4) {
                                Circle()
                                    .fill(isPulsed ? Color.white : PadTheme.accent)
                                    .frame(width: 5, height: 5)
                                Text(label)
                                    .font(.system(size: 10, weight: .bold, design: .monospaced))
                                    .lineLimit(1)
                                    .fixedSize(horizontal: true, vertical: false)
                            }
                            .foregroundStyle(isPulsed ? .black : .white.opacity(0.92))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(
                                isPulsed ? Color.white : Color.white.opacity(0.12),
                                in: Capsule()
                            )
                        }
                        .id(itemId)
                        .buttonStyle(.plain)
                    }
                }
            }
            .onChange(of: controller.briefingSubSelectedItemId) { _, newId in
                if let newId {
                    withAnimation(.easeOut(duration: 0.16)) {
                        proxy.scrollTo(newId, anchor: .center)
                    }
                }
            }
        }
    }

    private func badgesRow(_ badges: [String]) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 5) {
                ForEach(badges, id: \.self) { badge in
                    Text(badge)
                        .font(.system(size: 9.5, weight: .bold, design: .monospaced))
                        .lineLimit(1)
                        .fixedSize(horizontal: true, vertical: false)
                        .foregroundStyle(.white.opacity(0.88))
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Color.white.opacity(0.11), in: Capsule())
                }
            }
        }
    }

    private func headerRow(stop: BriefingTourStop, tour: BriefingFlightTour) -> some View {
        HStack(spacing: layoutContext.isCompact ? 5 : 7) {
            Text(stop.phase.shortTag)
                .font(.system(size: 10, weight: .black, design: .monospaced))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .foregroundStyle(.black)
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(PadTheme.accent, in: Capsule())

            Text(stop.maxSeverity.rawValue.uppercased())
                .font(.system(size: 10, weight: .bold, design: .monospaced))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .foregroundStyle(severityColor(stop.maxSeverity))
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(severityColor(stop.maxSeverity).opacity(0.16), in: Capsule())

            Text(stop.title)
                .font(.system(size: 13, weight: .bold))
                .foregroundStyle(.white)
                .lineLimit(1)
                .truncationMode(.tail)
                .layoutPriority(1)

            Spacer(minLength: 4)

            if controller.isGeneratingBriefingTour {
                ProgressView()
                    .controlSize(.mini)
                    .tint(PadTheme.accent)
            }

            if !layoutContext.isCompact {
                Text(tour.provenance.displayBadge)
                    .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                    .lineLimit(1)
                    .fixedSize(horizontal: true, vertical: false)
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(Color.white.opacity(0.08), in: Capsule())
            }

            Text("\(controller.briefingTourStopIndex + 1)/\(tour.stops.count)")
                .font(.system(size: 11, weight: .bold, design: .monospaced))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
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

    @ViewBuilder
    private func controlsRow(tourCount: Int, stop: BriefingTourStop) -> some View {
        if layoutContext.tier == .regular {
            HStack(spacing: 6) {
                tourPlaybackControls(tourCount: tourCount)
                Spacer(minLength: 4)
                tourActionControls(stop: stop)
            }
        } else {
            VStack(alignment: .leading, spacing: 6) {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) {
                        tourPlaybackControls(tourCount: tourCount)
                        Spacer(minLength: 0)
                    }
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            tourPlaybackControls(tourCount: tourCount)
                        }
                    }
                }
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) {
                        tourActionControls(stop: stop)
                        Spacer(minLength: 0)
                    }
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            tourActionControls(stop: stop)
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func tourPlaybackControls(tourCount: Int) -> some View {
        Button {
            controller.isBriefingTourAutoPlaying = false
            controller.advanceBriefingTour(delta: -1)
            if let next = controller.activeBriefingTourStop {
                onFocusStop(next)
            }
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "arrow.left")
                Text("Prev")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.bordered)
        .tint(.white.opacity(0.85))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)
        .disabled(tourCount <= 1)

        Button {
            guard !isAirborne && isMapMode else {
                controller.isBriefingTourAutoPlaying = false
                return
            }
            controller.isBriefingTourAutoPlaying.toggle()
        } label: {
            HStack(spacing: 4) {
                Image(systemName: controller.isBriefingTourAutoPlaying ? "pause.fill" : "play.fill")
                Text(controller.isBriefingTourAutoPlaying ? "Pause" : "Auto")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.borderedProminent)
        .tint(controller.isBriefingTourAutoPlaying ? PadTheme.accent : .gray.opacity(0.35))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)
        .disabled(isAirborne || !isMapMode || tourCount <= 1)

        Button {
            controller.isBriefingTourSpeechEnabled.toggle()
        } label: {
            HStack(spacing: 4) {
                Image(systemName: controller.isBriefingTourSpeechEnabled ? "speaker.wave.2.fill" : "speaker.slash")
                Text("Speak")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.bordered)
        .tint(controller.isBriefingTourSpeechEnabled ? PadTheme.accent : .white.opacity(0.7))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)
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
                Image(systemName: "arrow.right")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.bordered)
        .tint(.white.opacity(0.85))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)
        .disabled(tourCount <= 1)
    }

    @ViewBuilder
    private func tourActionControls(stop: BriefingTourStop) -> some View {
        Button {
            onFocusStop(stop)
        } label: {
            Image(systemName: "scope")
                .font(.system(size: 11.5, weight: .bold))
        }
        .buttonStyle(.bordered)
        .tint(.white.opacity(0.8))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)
        .accessibilityLabel("Re-center on current briefing stop")

        Button(action: onOpenDetail) {
            HStack(spacing: 4) {
                Image(systemName: "doc.text.magnifyingglass")
                Text("Detail")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.borderedProminent)
        .tint(PadTheme.accent.opacity(0.85))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)

        Button(action: onOpenAssistant) {
            HStack(spacing: 4) {
                Image(systemName: "sparkles")
                Text("Ask")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.bordered)
        .tint(.white.opacity(0.85))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)

        Button(action: onOpenRawPanel) {
            HStack(spacing: 4) {
                Image(systemName: "doc.plaintext")
                Text("Raw/PDF")
            }
            .font(.system(size: 11, weight: .bold, design: .monospaced))
            .lineLimit(1)
            .fixedSize(horizontal: true, vertical: false)
        }
        .buttonStyle(.bordered)
        .tint(.white.opacity(0.8))
        .controlSize(.mini)
        .fixedSize(horizontal: true, vertical: false)
    }

    private func runAutoPlayLoop() async {
        guard controller.isBriefingTourAutoPlaying, !isAirborne, isMapMode else { return }
        while !Task.isCancelled && controller.isBriefingTourAutoPlaying && !isAirborne && isMapMode {
            if let current = controller.activeBriefingTourStop, current.itemIds.count > 1 {
                // Step in-place across up to 4 sub-items without moving the North-Up camera.
                for itemId in current.itemIds.prefix(4) {
                    guard !Task.isCancelled && controller.isBriefingTourAutoPlaying && !isAirborne && isMapMode else {
                        return
                    }
                    controller.pulseBriefingSubItem(itemId)
                    try? await Task.sleep(for: .seconds(1.2))
                }
            } else {
                try? await Task.sleep(for: .seconds(3.6))
            }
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

#if canImport(UIKit)
/// Invisible UIKit first-responder bridge capturing bare `←`/`→`/`↑`/`↓` and `⏎` Return on iPadOS hardware keyboards.
struct PadBriefingKeyboardResponderView: UIViewRepresentable {
    let isActive: Bool
    let onLeft: () -> Void
    let onRight: () -> Void
    let onUp: () -> Void
    let onDown: () -> Void
    let onReturn: () -> Void

    func makeUIView(context: Context) -> BriefingTourKeyResponderView {
        let view = BriefingTourKeyResponderView(frame: .zero)
        view.backgroundColor = .clear
        view.isUserInteractionEnabled = false
        sync(view)
        return view
    }

    func updateUIView(_ uiView: BriefingTourKeyResponderView, context: Context) {
        sync(uiView)
    }

    private func sync(_ view: BriefingTourKeyResponderView) {
        view.isActive = isActive
        view.onLeft = onLeft
        view.onRight = onRight
        view.onUp = onUp
        view.onDown = onDown
        view.onReturn = onReturn
        view.syncFirstResponder()
    }
}

@MainActor
final class BriefingTourKeyResponderView: UIView {
    var isActive: Bool = false
    var onLeft: (() -> Void)?
    var onRight: (() -> Void)?
    var onUp: (() -> Void)?
    var onDown: (() -> Void)?
    var onReturn: (() -> Void)?

    override var canBecomeFirstResponder: Bool {
        isActive
    }

    override var keyCommands: [UIKeyCommand]? {
        guard isActive else { return nil }
        return [
            (UIKeyCommand.inputLeftArrow, #selector(handleLeft)),
            (UIKeyCommand.inputRightArrow, #selector(handleRight)),
            (UIKeyCommand.inputUpArrow, #selector(handleUp)),
            (UIKeyCommand.inputDownArrow, #selector(handleDown)),
            ("\r", #selector(handleReturn)),
        ].map { input, action in
            let cmd = UIKeyCommand(input: input, modifierFlags: [], action: action)
            cmd.wantsPriorityOverSystemBehavior = true
            return cmd
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        syncFirstResponder()
    }

    func syncFirstResponder() {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            if self.isActive {
                guard let win = self.window, !Self.hasActiveTextInput(in: win) else { return }
                if !self.isFirstResponder {
                    _ = self.becomeFirstResponder()
                }
            } else if self.isFirstResponder {
                self.resignFirstResponder()
            }
        }
    }

    private static func hasActiveTextInput(in view: UIView) -> Bool {
        if view.isFirstResponder && (view is UITextField || view is UITextView) {
            return true
        }
        return view.subviews.contains { hasActiveTextInput(in: $0) }
    }

    @objc private func handleLeft() { onLeft?() }
    @objc private func handleRight() { onRight?() }
    @objc private func handleUp() { onUp?() }
    @objc private func handleDown() { onDown?() }
    @objc private func handleReturn() { onReturn?() }
}
#endif
