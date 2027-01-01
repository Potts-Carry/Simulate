import FlightDeckKit
import Foundation
import Observation

/// State of the filing form that is not part of the flight plan: text being written, what the
/// pilot has seen, and what is under way. The plan itself and every rule about it are in Rust.
@Observable
@MainActor
final class PadFilingModel {
    enum Work: Equatable { case brief, sync, transmit }

    let controller: FlightDeckController
    let recordOverride: FlightPlanRecord?
    @ObservationIgnored var onNotice: ((String?) -> Void)?
    @ObservationIgnored var onRecordChanged: ((FlightPlanRecord) -> Void)?
    @ObservationIgnored var onBriefingLoaded: ((LeidosBriefingBundle) -> Void)?

    var state: FlightPlanFormState?
    var work: Work?
    var failure: String?
    /// Result of the last action, for a form whose owner does not show it.
    var notice: String?

    /// Text that differs from the plan because it is still being written or cannot be used.
    var drafts: [PadFilingField: String] = [:]
    var focused: PadFilingField?
    @ObservationIgnored var saveTask: Task<Void, Never>?

    /// Problems the pilot can see, by row.
    var problems: [PadFilingPlace: [PadProblem]] = [:]
    /// Errors in rows the pilot has not filled in yet.
    var openItems: [PadFilingPlace] = []
    @ObservationIgnored var touched: Set<PadFilingPlace> = []
    /// Set once the pilot has tried to brief or file, which makes every problem relevant.
    @ObservationIgnored var hasTried = false
    /// Set when the pilot tried to close an overdue plan without saying where the aircraft is.
    @ObservationIgnored var needsLandingPlace = false

    var openGroups: Set<PadFilingGroup> = []
    /// Entries of Item 18 the pilot asked for and that are still empty.
    var addedEntries: Set<PadFilingIndicator> = []
    /// Row to bring into view. The row clears it when it is on the screen, because a closed group
    /// has to open first.
    var jump: PadFilingPlace?
    var arrival: PadFilingArrival?

    var confirmation: PadFilingConfirmation?
    var presented: PadFilingPresentation?

    var zone = PadFilingZone.utc
    /// Departure time that is sent when a VFR plan is activated.
    var activationTime = Date()
    var equipmentOffer: PadFilingEquipmentOffer?

    init(controller: FlightDeckController, recordOverride: FlightPlanRecord?) {
        self.controller = controller
        self.recordOverride = recordOverride
    }

    /// True when edits go to the plan that is being flown and not to another saved one.
    var isAuthoritative: Bool {
        guard let recordOverride else { return true }
        return controller.authoritativePlanRecord?.id == recordOverride.id
    }

    var record: FlightPlanRecord? { state?.record }

    var filedMeta: FiledPlanMeta? {
        if case let .filed(meta)? = record?.filing { meta } else { nil }
    }

    // MARK: Loading

    func load() {
        guard state == nil, let record = initialRecord() else { return }
        show(record)
    }

    func initialRecord() -> FlightPlanRecord? {
        if isAuthoritative, let current = controller.authoritativePlanRecord { return current }
        if let recordOverride { return recordOverride }
        // Looking at the page must not leave an empty draft among the saved plans.
        guard controller.activeFlightPlanRecord != nil || !controller.flightPlanWaypoints.isEmpty else { return nil }
        return try? controller.ensureActiveFlightPlanRecord()
    }

    /// Makes a plan for a pilot who wants to fill in the form before there is a route.
    func startPlan() {
        do {
            failure = nil
            show(try controller.ensureActiveFlightPlanRecord())
        } catch {
            failure = "No plan was made: \(error.localizedDescription)"
        }
    }

    /// Shows `record` and recomputes everything that depends on it.
    func show(_ record: FlightPlanRecord) {
        do {
            adopt(try controller.planForm(of: record))
        } catch {
            failure = "The flight plan could not be opened: \(error.localizedDescription)"
        }
    }

    func adopt(_ next: FlightPlanFormState) {
        let previous = state
        if let previous, previous.record.id != next.record.id { forgetEdits() }
        state = next
        if previous?.record.plan.departureSchedule != next.record.plan.departureSchedule {
            adoptSchedule(of: next.record)
        }
        refreshEquipmentOffer(after: previous?.record)
        refreshProblems()
        if previous?.record != next.record { onRecordChanged?(next.record) }
    }

    /// Follows a change made elsewhere, such as undo or a route edit on the map.
    func follow(_ record: FlightPlanRecord?) {
        guard isAuthoritative, let record, record != state?.record else { return }
        show(record)
    }

    /// Reads the pilot's store and session again, after signing in or editing an aircraft.
    func reload() {
        controller.reloadUserFilingStore()
        guard let record = state?.record ?? initialRecord() else { return }
        show(record)
        if let change = controller.aircraftColorChange(for: record) { send(change, touching: .field(.aircraftColor)) }
        refreshEquipmentOffer(after: nil)
    }

    /// Deadlines and the overdue state move with the clock.
    func tick() {
        guard let record, filedMeta != nil, work == nil else { return }
        show(record)
    }

    private func forgetEdits() {
        saveTask?.cancel()
        drafts = [:]
        touched = []
        hasTried = false
        needsLandingPlace = false
        addedEntries = []
        openGroups = []
        failure = nil
    }

    // MARK: Changing the plan

    /// Applies one change. `places` are the rows the pilot changed.
    func send(_ action: FlightPlanFormAction, touching places: PadFilingPlace...) {
        touched.formUnion(places)
        guard let state else { return }
        failure = nil
        if isAuthoritative, let next = controller.applyFormAction(action) {
            adopt(next)
            return
        }
        do {
            adopt(try controller.planForm(state, after: action))
        } catch {
            failure = "The change was not saved: \(error.localizedDescription)"
        }
    }

    /// Stores a record that was changed outside the form's own actions.
    func commit(_ record: FlightPlanRecord, undoable: Bool) throws {
        if isAuthoritative {
            controller.commitAuthoritativePlan(record, recordUndo: undoable)
        } else {
            try controller.saveFlightPlanRecord(record)
        }
        show(record)
    }

    func report(_ notice: String?) {
        self.notice = notice
        onNotice?(notice)
    }
}
