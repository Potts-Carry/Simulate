#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// The catalogue, step state and answers all come from the same recording replay.
struct PadConnextGroundProbePage: View {
    typealias Entry = ConnextFlightReport.Entry
    let controller: FlightDeckController
    @State private var showSettled = false
    @State private var showOther = false
    @State private var finished: String?
    private var logger: ConnextDevWireLogger { controller.connextDevLogger }
    private var runner: ConnextDevGroundProbeRunner { controller.connextGroundProbe }

    var body: some View {
        PadPage {
            readiness
            if !logger.reportOnGround {
                PadSection {
                    PadStatusLabel(status: .note, text: "Checks resume on the ground.").padRow()
                }
            } else if let report = logger.flightReport {
                ramp(report)
                PadSection("In flight, automatically") {
                    rows(report.entries.filter { $0.group == .flight })
                }
                PadSection {
                    DisclosureGroup(isExpanded: $showOther) {
                        rows(report.entries.filter { $0.group == .other })
                    } label: {
                        Text("For another aircraft").font(.padBody).frame(minHeight: PadStyle.target)
                    }
                    .padRow()
                }
                sharing(report)
            } else if !logger.reportFailed {
                ProgressView("Reading recordings").padRow()
            }
        }
        .safeAreaInset(edge: .bottom) {
            if !logger.stepPending, !logger.reportFailed, let finished,
               let last = logger.flightReport?.entries.first(where: { $0.id == finished }),
               last.step?.active == false {
                PadStatusLabel(status: last.status, text: last.answer)
                    .padRow().padCard(padding: PadStyle.Space.small)
                    .padding(.horizontal, PadStyle.Space.large)
            }
        }
        .navigationTitle("Next session")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: logger.reportOnGround) {
            guard logger.reportOnGround else { return }
            if !logger.reportBusy { logger.refreshReport(all: true) }
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(4)) } catch { return }
                guard logger.reportOnGround else { return }
                if !logger.reportBusy && (logger.writingRecording || logger.reportFailed) {
                    logger.refreshReport(all: true)
                }
            }
        }
    }

    private var readiness: some View {
        let ready = controller.canProbePanel
        let space = logger.hasRecordingSpace
        let recording = logger.recordingReady
        return PadSection {
            PadStatusLabel(
                status: recording ? .good : .caution,
                text: recording ? "Recording on" : logger.isRawCaptureEnabled ? "Recording waiting" : "Recording off"
            ).padRow()
            PadDivider()
            PadStatusLabel(
                status: ready ? .good : .note,
                text: ready ? "Panel ready" : "Waiting for the panel and a current ground speed."
            ).padRow()
            PadDivider()
            PadStatusLabel(
                status: space == true ? .good : space == nil ? .note : .caution,
                text: space == true ? "Space available" : space == nil ? "Checking space" : "Recording space low"
            ).padRow()
            if let warning = logger.recordingWarning {
                PadStatusLabel(status: .caution, text: warning).padRow()
            }
            PadDivider()
            Button {
                runner.runAutoCapsSweep(controller: controller)
            } label: {
                Label("Read everything", systemImage: "arrow.down.circle").font(.padBody).padRow()
            }
            .disabled(!runner.canReadEverything(controller: controller))
            if runner.isRunningAutoSweep {
                ProgressView("Reading the panel").padRow()
            } else if logger.flightReport?.swept == true {
                Text("Panel read finished.").font(.padNote).padRow()
            }
            if logger.reportFailed {
                PadStatusLabel(status: .caution, text: "Could not update the answers. Retrying.").padRow()
            }
            if let date = logger.reportUpdated {
                HStack {
                    Text("Recordings checked \(date, style: .relative) ago").font(.padNote)
                    if logger.reportBusy { ProgressView() }
                }.padRow()
            }
        }
    }

    private func ramp(_ report: ConnextFlightReport) -> some View {
        let settled = report.entries.filter { $0.group == .settled }
        return PadSection("On the ramp") {
            if report.cut {
                PadStatusLabel(status: .caution, text: "Recording cut. Only verified data was used.").padRow()
            }
            ForEach(report.exclusions, id: \.self) { reason in
                PadStatusLabel(status: .caution, text: reason).padRow()
            }
            rows(report.entries.filter { $0.group == .ramp })
            if !settled.isEmpty {
                DisclosureGroup(isExpanded: $showSettled) {
                    rows(settled)
                } label: {
                    Text("\(settled.count) settled").font(.padBody).frame(minHeight: PadStyle.target)
                }
                .padRow()
            }
        }
    }

    @ViewBuilder private func rows(_ entries: [Entry]) -> some View {
        ForEach(entries) { entry in
            if entry.id != entries.first?.id { PadDivider() }
            SessionQuestion(controller: controller, entry: entry, finished: $finished)
        }
    }

    private func sharing(_ report: ConnextFlightReport) -> some View {
        PadSection(note: "Flights contain positions and identities. Reports may contain routes.") {
            if let folder = logger.rawCaptureFileURL?.deletingLastPathComponent() ?? logger.savedFlights.first {
                ShareLink(item: folder) {
                    Label("Share flight", systemImage: "square.and.arrow.up").padRow()
                }
            } else {
                Text("No flight recorded yet.").font(.padNote).padRow()
            }
            PadDivider()
            ShareLink(item: report.share) {
                Label("Share report", systemImage: "square.and.arrow.up").padRow()
            }
            .disabled(logger.stepPending || logger.reportFailed)
        }
    }
}

private extension ConnextFlightReport.Entry {
    var status: PadStatus {
        if step?.active == true || step?.needsRetry == true { return .note }
        switch verdict?.state {
        case .settled: return .good
        case .contradicted: return .caution
        default: return .note
        }
    }

    var answer: String {
        if step?.needsRetry == true || step?.active == true,
           let progress, !progress.isEmpty { return progress }
        return summary
    }
}

private struct SessionQuestion: View {
    let controller: FlightDeckController
    let entry: ConnextFlightReport.Entry
    @Binding var finished: String?
    @State private var input = ""
    @State private var after = ""

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                Text(entry.test.question).font(.padBody.weight(.semibold))
                if let how = entry.test.how {
                    Text(how).font(.padDetail).foregroundStyle(.secondary)
                }
                if let progress = entry.progress, !progress.isEmpty, !entry.answer.contains(progress) {
                    Text(progress).font(.padDetail)
                }
                PadStatusLabel(status: entry.status, text: entry.answer)
                if let step = entry.step, !step.value.isEmpty {
                    Text("Entered \(step.value)").font(.padNote)
                }
            }
            .accessibilityElement(children: .combine)
            if let step = entry.step { controls(step) }
        }
        .padRow()
    }

    @ViewBuilder private func controls(_ step: ConnextFlightReport.Entry.Step) -> some View {
        let logger = controller.connextDevLogger
        let runner = controller.connextGroundProbe
        let ready = controller.canProbePanel && logger.recordingReady && !logger.stepPending && !logger.reportFailed
            && logger.evaluatedFolder == logger.rawCaptureFileURL?.deletingLastPathComponent()
        if step.active {
            let value = step.comparison == true
                ? ConnextDevGroundProbeRunner.constraintValue(before: input, after: after)
                : input.trimmingCharacters(in: .whitespacesAndNewlines)
            field(step.input, value: $input)
            if step.comparison == true { field("After", value: $after) }
            Button {
                finished = entry.id
                runner.finishStep(id: step.id, value: value ?? "", controller: controller)
            } label: {
                Text("Finish").font(.padBody).frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            }
            .disabled(!ready || (step.optional != true && value?.isEmpty != false))
        } else {
            Button {
                finished = nil
                input = ""
                after = ""
                runner.startStep(id: step.id, controller: controller)
            } label: {
                Text("Start").font(.padBody).frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
            }
            .disabled(!ready || runner.steps.contains { $0.active })
        }
    }

    private func field(_ name: String, value: Binding<String>) -> some View {
        TextField(name, text: value)
            .font(.padValue)
            .padding(.horizontal, PadStyle.Space.medium)
            .frame(minHeight: PadStyle.target)
            .padField()
            .accessibilityLabel(name)
    }
}
#endif
