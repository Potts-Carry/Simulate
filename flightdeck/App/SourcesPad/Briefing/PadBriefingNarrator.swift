import AVFoundation

/// Reads the briefing items aloud, one at a time, in English as the briefing is written in it.
@MainActor
final class BriefingSpeechNarrator: NSObject, AVSpeechSynthesizerDelegate {
    private let synth = AVSpeechSynthesizer()
    private var current: ObjectIdentifier?
    private var listeners: [CheckedContinuation<Void, Never>] = []

    override init() {
        super.init()
        synth.delegate = self
    }

    func speak(_ text: String) {
        stop()
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = AVSpeechSynthesisVoice(language: "en-US")
        utterance.rate = AVSpeechUtteranceDefaultSpeechRate * 1.04
        current = ObjectIdentifier(utterance)
        synth.speak(utterance)
    }

    func stop() {
        guard let current else { return }
        synth.stopSpeaking(at: .immediate)
        fellSilent(after: current)
    }

    /// Returns when nothing is being read, so that the next item does not cut off this one.
    func waitUntilSilent() async {
        guard current != nil else { return }
        await withCheckedContinuation { listeners.append($0) }
    }

    /// Word of a text that was cut off can arrive after the next one has begun, and then changes nothing.
    private func fellSilent(after utterance: ObjectIdentifier) {
        guard utterance == current else { return }
        current = nil
        let waiting = listeners
        listeners = []
        waiting.forEach { $0.resume() }
    }

    nonisolated func speechSynthesizer(_: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        let ended = ObjectIdentifier(utterance)
        Task { @MainActor in fellSilent(after: ended) }
    }

    nonisolated func speechSynthesizer(_: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        let ended = ObjectIdentifier(utterance)
        Task { @MainActor in fellSilent(after: ended) }
    }
}
