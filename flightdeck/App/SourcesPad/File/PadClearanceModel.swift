import FlightDeckKit
import Foundation
import Observation

/// Connects the clearance desk, which holds every rule, to a clearance service and to the clock.
///
/// A service may never answer. Each question therefore has a deadline, and the first of answer,
/// deadline and leaving the screen is its outcome.
@Observable
@MainActor
final class PadClearanceModel {
    private enum Limit {
        static let availability = Duration.seconds(15)
        static let request = Duration.seconds(120)
        static let acceptance = Duration.seconds(30)
    }

    static let liveSource = "live"

    let controller: FlightDeckController
    private(set) var desk: ClearanceDeskState?
    /// Something about the service or this device that the desk does not know.
    private(set) var failure: String?
    private(set) var isAccepting = false
    /// Name of the service in use, which also keeps its clearances apart in storage.
    private(set) var source = PadClearanceModel.liveSource

    @ObservationIgnored private var provider: any ClearanceDeliveryProvider = UnavailableClearanceProvider()
    @ObservationIgnored private var liveProvider: any ClearanceDeliveryProvider = UnavailableClearanceProvider()
    @ObservationIgnored private var record: FlightPlanRecord?
    @ObservationIgnored private var key: PadClearanceStore.Key?
    @ObservationIgnored private var askedDeparture: String?
    @ObservationIgnored private var openRequest: UUID?
    @ObservationIgnored private var answers: [Task<Void, Never>] = []
    @ObservationIgnored private var requestDeadline: Task<Void, Never>?
    @ObservationIgnored private var acceptance: UUID?
    @ObservationIgnored private var acceptanceDeadline: Task<Void, Never>?
    @ObservationIgnored private var availabilityTasks: [Task<Void, Never>] = []
    @ObservationIgnored private var revisions: Task<Void, Never>?

    init(controller: FlightDeckController) {
        self.controller = controller
    }

    var isWaiting: Bool { openRequest != nil }

    // MARK: Following the plan

    func start(with record: FlightPlanRecord?, provider: any ClearanceDeliveryProvider) {
        liveProvider = provider
        if source == Self.liveSource { self.provider = provider }
        self.record = nil
        follow(record)
    }

    /// Uses another service, which has clearances of its own.
    func use(source: String, provider: (_ lastRevision: UInt32) -> any ClearanceDeliveryProvider) {
        let record = record
        stop()
        self.source = source
        self.record = nil
        self.provider = UnavailableClearanceProvider()
        restore(for: record)
        self.provider = provider(desk?.clearance?.revision ?? 0)
        askAvailability()
        listenAfterRestoring()
    }

    func useLiveService() {
        use(source: Self.liveSource) { _ in liveProvider }
    }

    /// Follows edits, filing and a change to another plan.
    func follow(_ next: FlightPlanRecord?) {
        guard next != record else { return }
        let nextKey = next.flatMap { PadClearanceStore.Key($0, source: source) }
        guard let next, let current = record, current.id == next.id, nextKey == key, desk != nil else {
            stop()
            restore(for: next)
            askAvailability()
            listenAfterRestoring()
            return
        }
        record = next
        apply(.flightPlanChanged(next))
        askAvailability()
    }

    private func restore(for next: FlightPlanRecord?) {
        record = next
        key = next.flatMap { PadClearanceStore.Key($0, source: source) }
        askedDeparture = nil
        failure = nil
        desk = nil
        guard let next else { return }
        let saved = key.flatMap { PadClearanceStore(controller: controller).desk(for: $0) }
        do {
            desk = try saved.map {
                let replanned = try controller.clearanceDesk($0, applying: .flightPlanChanged(next))
                return try controller.clearanceDesk(replanned, applying: .tick)
            } ?? ClearanceDeskState(opening: next)
        } catch {
            // A desk saved by another version may no longer be usable. The service has the truth.
            desk = try? ClearanceDeskState(opening: next)
        }
        if case .requested? = desk?.phase {
            apply(.requestFailed(
                reason: "The app closed before ATC answered. Check with ATC by voice, or ask again.",
                retryable: true
            ))
        }
    }

    func tick() {
        guard let desk else { return }
        apply(.tick)
        // The service may have been out of reach the last time.
        if case .availabilityUnknown = desk.phase, availabilityTasks.isEmpty {
            askedDeparture = nil
            askAvailability()
        }
    }

    /// Ends everything that waits for an answer, because nobody sees the screen any more.
    func stop() {
        if let openRequest {
            finish(openRequest, with: .requestFailed(
                reason: "The app stopped waiting when this screen closed. ATC may have the request: check by voice, or ask again.",
                retryable: true
            ))
        }
        closeAcceptance()
        for task in answers + availabilityTasks { task.cancel() }
        answers = []
        availabilityTasks = []
        revisions?.cancel()
        revisions = nil
        askedDeparture = nil
    }

    private func apply(_ event: ClearanceEvent) {
        guard let desk else { return }
        do {
            self.desk = try controller.clearanceDesk(desk, applying: event)
        } catch {
            failure = "The clearance could not be updated: \(error.localizedDescription)"
            return
        }
        guard let key, let updated = self.desk, updated.json != desk.json else { return }
        if !PadClearanceStore(controller: controller).save(updated, for: key), updated.clearance != nil {
            failure = "This clearance is not saved on the \(PadDevice.name). Write it down."
        }
    }

    // MARK: Availability

    private func askAvailability() {
        guard let departure = record?.plan.departure?.icaoString, departure != askedDeparture else { return }
        askedDeparture = departure
        for task in availabilityTasks { task.cancel() }
        let voice = publishedVoiceContact(at: departure)
        let provider = provider
        availabilityTasks = [
            Task { [weak self] in
                let answer = try? await provider.availability(departure: departure)
                self?.settleAvailability(answer?.filling(voice) ?? .unknown(voice: voice), at: departure)
            },
            Task { [weak self] in
                guard (try? await Task.sleep(for: Limit.availability)) != nil else { return }
                self?.settleAvailability(.unknown(voice: voice), at: departure)
            },
        ]
    }

    private func settleAvailability(_ answer: ClearanceAvailability, at departure: String) {
        guard departure == askedDeparture, !availabilityTasks.isEmpty, !Task.isCancelled else { return }
        for task in availabilityTasks { task.cancel() }
        availabilityTasks = []
        apply(.availabilityChanged(departure: departure, availability: answer))
    }

    /// Clearance delivery as published for the airport, for a service that does not name one.
    private func publishedVoiceContact(at departure: String) -> ClearanceVoiceContact? {
        let published = controller.lookupAirport(departure)?.frequencies.first {
            $0.bucket == .clearance && !$0.isUhf && !$0.isPhoneOnly
        }
        guard let published, let khz = UInt32(exactly: published.freqKhz) else { return nil }
        return ClearanceVoiceContact(facility: "\(departure) clearance delivery", frequencyKhz: khz)
    }

    // MARK: Requesting

    func request() {
        guard let record, openRequest == nil else { return }
        failure = nil
        apply(.requested)
        guard case .requested? = desk?.phase, desk?.rejection == nil else { return }
        let id = UUID()
        openRequest = id
        listen(to: record)
        let provider = provider
        answers.append(Task { [weak self] in
            let outcome: ClearanceEvent
            do {
                outcome = .clearanceReceived(try await provider.requestClearance(for: record))
            } catch {
                let refusal = error as? ClearanceDeliveryError
                outcome = .requestFailed(
                    reason: refusal?.reason ?? "The clearance service could not be reached.",
                    retryable: refusal?.isRetryable ?? true
                )
            }
            guard !Task.isCancelled else { return }
            self?.finish(id, with: outcome)
        })
        requestDeadline = Task { [weak self] in
            guard (try? await Task.sleep(for: Limit.request)) != nil else { return }
            self?.finish(id, with: .requestFailed(
                reason: "ATC did not answer within 2 minutes. Contact ATC by voice, or ask again.",
                retryable: true
            ))
        }
    }

    private func finish(_ id: UUID, with outcome: ClearanceEvent) {
        guard openRequest == id else {
            // ATC may answer after the deadline. That clearance is as valid as any other.
            if case let .clearanceReceived(clearance) = outcome { receive(clearance) }
            return
        }
        closeRequest()
        apply(outcome)
        // The desk refuses a clearance for another flight. The request must not stay open for it.
        if case .requested? = desk?.phase {
            let reason = desk?.rejection?.message ?? failure ?? "The answer could not be used."
            apply(.requestFailed(reason: reason, retryable: true))
        }
    }

    private func closeRequest() {
        openRequest = nil
        requestDeadline?.cancel()
        requestDeadline = nil
    }

    // MARK: Revisions

    private func listenAfterRestoring() {
        if let record, desk?.clearance != nil { listen(to: record) }
    }

    /// ATC may amend a clearance at any time, so listening starts with the request.
    private func listen(to record: FlightPlanRecord) {
        revisions?.cancel()
        let stream = provider.revisions(for: record)
        revisions = Task { [weak self] in
            for await clearance in stream {
                guard !Task.isCancelled else { return }
                self?.receive(clearance)
            }
        }
    }

    private func receive(_ clearance: DepartureClearance) {
        apply(.clearanceReceived(clearance))
        guard openRequest != nil else { return }
        if case .requested? = desk?.phase { return }
        // The answer came this way, so the request is over.
        closeRequest()
    }

    // MARK: Accepting

    func accept() {
        guard acceptance == nil, let clearance = desk?.clearance, desk?.acknowledge.enabled == true else { return }
        let id = UUID()
        acceptance = id
        isAccepting = true
        failure = nil
        let provider = provider
        answers.append(Task { [weak self] in
            do {
                try await provider.acknowledge(clearance)
                guard !Task.isCancelled else { return }
                self?.confirmAcceptance(of: clearance.revision, id)
            } catch {
                let reason = (error as? ClearanceDeliveryError)?.reason ?? "ATC could not be reached."
                self?.endAcceptance(id, problem: "Not confirmed. \(reason) Accept again, or read back by voice.")
            }
        })
        acceptanceDeadline = Task { [weak self] in
            guard (try? await Task.sleep(for: Limit.acceptance)) != nil else { return }
            self?.endAcceptance(
                id, problem: "ATC has not confirmed that you accepted. Accept again, or read back by voice."
            )
        }
    }

    /// A confirmation may come after the deadline, and counts as long as the clearance is the same.
    private func confirmAcceptance(of revision: UInt32, _ id: UUID) {
        endAcceptance(id, problem: nil)
        guard desk?.clearance?.revision == revision, desk?.acknowledge.enabled == true else { return }
        failure = nil
        apply(.acknowledged(revision: revision))
    }

    private func endAcceptance(_ id: UUID, problem: String?) {
        guard acceptance == id else { return }
        closeAcceptance()
        failure = problem
    }

    private func closeAcceptance() {
        acceptance = nil
        isAccepting = false
        acceptanceDeadline?.cancel()
        acceptanceDeadline = nil
    }

    /// `record` with the accepted clearance in its standby route.
    func loadedIntoStandby(_ record: FlightPlanRecord) -> FlightPlanRecord? {
        failure = nil
        do {
            return try desk?.loadingIntoStandby(of: record)
        } catch {
            failure = "The clearance could not be loaded: \(error.localizedDescription)"
            return nil
        }
    }
}

private extension ClearanceAvailability {
    /// Adds the published contact when the service names none.
    func filling(_ published: ClearanceVoiceContact?) -> ClearanceAvailability {
        switch self {
        case let .unknown(voice): .unknown(voice: voice ?? published)
        case let .notOffered(voice): .notOffered(voice: voice ?? published)
        case let .offered(voice): .offered(voice: voice ?? published)
        }
    }
}
