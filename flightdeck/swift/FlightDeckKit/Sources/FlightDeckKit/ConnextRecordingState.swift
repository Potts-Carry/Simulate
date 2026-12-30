import Foundation
#if os(iOS)
import UIKit
#endif

extension ConnextDevWireLogger {
    func observeLifecycle() {
        #if os(iOS)
        let app = UIApplication.shared
        state.app = app.applicationState == .background ? "background" : "foreground"
        state.screen_locked = !app.isProtectedDataAvailable
        let center = NotificationCenter.default
        for name in [
            UIApplication.didEnterBackgroundNotification, UIApplication.willEnterForegroundNotification,
            UIApplication.protectedDataWillBecomeUnavailableNotification,
            UIApplication.protectedDataDidBecomeAvailableNotification, UIApplication.willTerminateNotification
        ] {
            let token = center.addObserver(forName: name, object: nil, queue: .main) { [weak self] note in
                let event = note.name
                MainActor.assumeIsolated {
                    guard let self else { return }
                    switch event {
                    case UIApplication.didEnterBackgroundNotification: self.state.app = "background"
                    case UIApplication.willEnterForegroundNotification: self.state.app = "foreground"
                    case UIApplication.protectedDataWillBecomeUnavailableNotification: self.state.screen_locked = true
                    case UIApplication.protectedDataDidBecomeAvailableNotification: self.state.screen_locked = false
                    default: break
                    }
                    self.recordState()
                    self.flushRawCapture()
                }
            }
            observers.tokens.append(token)
        }
        #endif
    }

    func observeStatus(_ obj: [String: Any], status: PanelAndSurveillanceStatus, revision: UInt64) {
        guard isEnabled else { return }
        reportPhase(status.flightPhase)
        if isRawCaptureEnabled { observeRecordingState(obj, status: status, revision: revision) }
        for event in obj["flight_events"] as? [[String: Any]] ?? [] {
            guard let sequence = (event["sequence"] as? NSNumber)?.uint64Value, sequence > lastEvent,
                  let kind = event["kind"] as? String, let ms = (event["time_ms"] as? NSNumber)?.uint64Value else { continue }
            lastEvent = sequence
            if isRawCaptureEnabled {
                let now = RecordingInstant()
                recordMarker(kind, detail: "delay_ms=\(now.delay(since: ms))", at: now)
            }
            reportEvent(kind)
        }
    }

    private func observeRecordingState(_ obj: [String: Any], status: PanelAndSurveillanceStatus, revision: UInt64) {
        state.altitude_class = obj["altitude_class"] as? String ?? "unknown"
        state.observeAltimetry(status.altimetry, cabin: status.cabin)
        state.guidance = status.panelGuidance.kind.rawValue
        state.flight_phase = status.flightPhase
        state.position_source = status.navSource
        state.attitude_source = status.attitudeSource
        state.route_revision = revision
        recordState()
        let boxes = obj["panel_inventory"] as? [[String: Any]] ?? []
        let versions = [status.panelFirmware] + boxes.compactMap { $0["software"] as? String }
        enqueue { $0.software(versions) }
    }

    func recordState() {
        guard isEnabled, isRawCaptureEnabled, recordingStarted, state != previousState else { return }
        previousState = state
        let current = state
        let now = RecordingInstant()
        enqueue(rowAt: now) { writer in
            writer.record("app_state", current.json(), at: now)
        }
    }

    func recordPressure(_ hpa: Double) {
        guard isEnabled, isRawCaptureEnabled, recordingStarted, hpa.isFinite else { return }
        let now = RecordingInstant()
        enqueue(rowAt: now) { writer in
            let value = String(format: "%.3f", locale: Locale(identifier: "en_US_POSIX"), hpa)
            writer.record("device_pressure", value, at: now)
        }
    }

    func recordGPS(_ values: [Double?]) {
        guard isEnabled, isRawCaptureEnabled, recordingStarted else { return }
        let now = RecordingInstant()
        enqueue(rowAt: now) { writer in
            let payload = values.map { value -> String in
                guard let value, value.isFinite else { return "" }
                return String(value)
            }.joined(separator: ",")
            writer.record("device_gps", payload, at: now)
        }
    }
}

final class RecordingObservers {
    var tokens: [NSObjectProtocol] = []
    deinit {
        for token in tokens { NotificationCenter.default.removeObserver(token) }
    }
}
