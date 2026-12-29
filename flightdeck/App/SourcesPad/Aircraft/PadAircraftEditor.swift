import FlightDeckKit
import Foundation
import Observation

/// Edits one saved aircraft. Every value, rule and problem comes from Rust as a `VehicleEditorState`.
@MainActor
@Observable
final class PadAircraftEditor {
    /// What is known about the tail number from the public registry.
    enum Lookup: Equatable {
        case idle, running
        case found(AircraftRegistryRecord)
        case failed(String)
    }

    /// A row the screen has to scroll to. The number makes two visits to one row different.
    struct Arrival: Equatable {
        let field: ValidationField
        let number: Int
    }

    let controller: FlightDeckController
    let catalog = FplBridge.cachedVehicleCodeCatalog

    private(set) var state: VehicleEditorState?
    private(set) var failure: String?
    private(set) var classification: RegistrationClassification?
    private(set) var performanceDraft = ""
    private(set) var jump: ValidationField?
    private(set) var arrival: Arrival?
    var lookup: Lookup = .idle
    var isOtherOpen = false
    var showsRareSurveillance = false
    /// Tail number whose registry data was taken over.
    var appliedTail: String?
    private(set) var hasTriedToSave = false
    /// Colors as they were typed, and what Rust made of them.
    private var typedColors: (text: String, stored: String)?

    init(controller: FlightDeckController, vehicle: UserVehicle) {
        self.controller = controller
        load(vehicle)
    }

    var vehicle: UserVehicle? { state?.vehicle }

    func load(_ vehicle: UserVehicle) {
        appliedTail = nil
        lookup = .idle
        failure = nil
        hasTriedToSave = false
        typedColors = nil
        do {
            let state = try FplBridge.vehicleEditorInit(vehicle)
            self.state = state
            performanceDraft = state.vehicle.field18Defaults.pbn.joined()
            let rare = state.vehicle.avionics.surveillance
            if rare.adsbVdl4 != nil || rare.adscFansD1 != nil || rare.adscAtnG1 != nil { showsRareSurveillance = true }
        } catch {
            state = nil
            failure = error.localizedDescription
        }
        classify()
    }

    func startNew() {
        load(UserVehicle(
            id: UUID().uuidString, ownerUserId: controller.activeUserId, displayName: "",
            identity: VehicleIdentity(registration: "", aircraftType: .icao(""))
        ))
    }

    func send(_ action: VehicleEditorAction) {
        guard let old = state else { return }
        do {
            let new = try FplBridge.vehicleEditorReduce(old, action: action)
            state = new
            failure = nil
            if new.vehicle.identity.registration != old.vehicle.identity.registration { followTail() }
            if new.vehicle.field18Defaults.pbn != old.vehicle.field18Defaults.pbn { followPerformance() }
        } catch {
            failure = "The change was not accepted: \(error.localizedDescription)"
        }
    }

    func writePerformance(_ text: String) {
        performanceDraft = text.uppercased()
        send(.setField18Default(tag: PadFilingIndicator.pbn.rawValue, value: performanceDraft))
    }

    /// The typed text stays while it means what is stored. Otherwise a space could never be typed,
    /// because the stored text does not end with one.
    var colors: String {
        get {
            let stored = vehicle?.sar.colorAndMarkings ?? ""
            guard let typedColors, typedColors.stored == stored else { return stored }
            return typedColors.text
        }
        set {
            let text = AircraftColors(typed: newValue).text
            send(.setColorAndMarkings(text))
            typedColors = (text, vehicle?.sar.colorAndMarkings ?? "")
        }
    }

    var isSaved: Bool { controller.userVehicles.contains { $0.id == vehicle?.id } }

    /// Stored at once. Other changes to the aircraft stay on the screen until they are saved.
    func makeDefault() {
        guard let vehicle else { return }
        do {
            try controller.setDefaultUserVehicle(id: vehicle.id)
            state?.vehicle.isDefault = true
            failure = nil
        } catch {
            failure = "The default aircraft was not changed: \(error.localizedDescription)"
        }
    }

    func save() -> Bool {
        guard let state else { return false }
        let vehicle = state.vehicle
        guard state.canSave else {
            hasTriedToSave = true
            goToFirstProblem()
            return false
        }
        do {
            try controller.upsertUserVehicle(vehicle)
            return true
        } catch {
            failure = "The aircraft was not saved: \(error.localizedDescription)"
            return false
        }
    }

    /// Codes that Rust did not recognize stay in the field until the recognized ones change.
    private func followPerformance() {
        let stored = vehicle?.field18Defaults.pbn.joined() ?? ""
        if performanceDraft.filter({ !$0.isWhitespace }) != stored { performanceDraft = stored }
    }
}

// MARK: - Problems

extension PadAircraftEditor {
    /// Entries of Item 18 that stay the same for every flight of the aircraft.
    static let entries: [(indicator: PadFilingIndicator, field: ValidationField)] = [
        (.pbn, .field18Pbn), (.sur, .field18Sur), (.per, .field18Per), (.nav, .field18Nav), (.com, .field18Com),
        (.dat, .field18Dat), (.sel, .field18Sel), (.opr, .field18Opr), (.orgn, .field18Orgn),
    ]

    private static let others: Set<ValidationField> = Set(entries.map(\.field) + [.field18])
    private static let rows: Set<ValidationField> = others.union([
        .aircraftId, .aircraftType, .field18Typ, .wakeTurbulence, .field18Code, .equipment10a, .surveillance10b,
        .aircraftColor, .survivalEquipment,
    ])

    private static let emptyRows: Set<String> = [
        "missing_registration", "missing_aircraft_type", "missing_aircraft_color",
    ]

    /// A new aircraft has empty rows. They are a mistake only once the pilot wants to save it.
    private var shownIssues: [ValidationIssue] {
        let issues = state?.issues ?? []
        return hasTriedToSave || isSaved ? issues : issues.filter { !Self.emptyRows.contains($0.code) }
    }

    func problems(at field: ValidationField) -> [PadProblem] {
        shownIssues.filter { $0.field == field }.map { PadProblem($0) }
    }

    var allProblems: [PadProblem] { shownIssues.map { PadProblem($0) } }

    var otherProblems: [PadProblem] {
        shownIssues.filter { Self.others.contains($0.field) }.map { PadProblem($0) }
    }

    /// Problems of values that have no row here.
    var homelessProblems: [PadProblem] {
        shownIssues.filter { !Self.rows.contains($0.field) }.map { PadProblem($0) }
    }

    func goToFirstProblem() {
        guard let field = shownIssues.map(\.field).first(where: Self.rows.contains) else { return }
        if Self.others.contains(field) { isOtherOpen = true }
        jump = field
    }

    /// Called by the row itself, because a row in a closed group exists only after the group opened.
    func arrive(at field: ValidationField) {
        guard jump == field else { return }
        jump = nil
        arrival = Arrival(field: field, number: (arrival?.number ?? 0) + 1)
    }
}

// MARK: - Tail number

extension PadAircraftEditor {
    var tail: String {
        (vehicle?.identity.registration ?? "").trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
    }

    private func classify() {
        classification = tail.isEmpty ? nil : try? AircraftRegistryBridge.classify(tail)
    }

    /// Registry data belongs to one tail number and does not stay when that changes.
    private func followTail() {
        lookup = .idle
        classify()
        guard let appliedTail, tail != appliedTail.uppercased() else { return }
        self.appliedTail = nil
        send(.setDisplayName(""))
        send(.setAircraftType(code: "", typDescription: nil, autoWake: false))
        send(.setWakeTurbulence(.light))
        send(.setIcao24Hex(""))
    }

    /// Transponder address computed from the tail number, offered while none is entered.
    var computedAddress: String? {
        guard case .idle = lookup, let address = classification?.modeSHexOffline else { return nil }
        let entered = (vehicle?.identity.icao24Hex ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        return entered.isEmpty ? address : nil
    }

    func lookUp() async {
        let asked = tail
        lookup = .running
        let answer: Lookup
        do {
            answer = .found(try await AircraftRegistryBridge.lookup(tail: asked))
        } catch {
            answer = .failed(error.localizedDescription)
        }
        // Another tail number may have been entered while the registry was answering.
        if asked == tail { lookup = answer }
    }

    func apply(_ record: AircraftRegistryRecord) {
        send(.setRegistration(record.registration))
        if record.isAirframe {
            if let name = record.suggestedDisplayName, !name.isEmpty { send(.setDisplayName(name)) }
            if let type = record.suggestedIcaoType, !type.isEmpty {
                send(.setAircraftType(code: type, typDescription: record.suggestedTypDescription, autoWake: true))
            }
            if let wake = record.suggestedWake.flatMap(WakeTurbulenceCategory.init(rawValue:)) {
                send(.setWakeTurbulence(wake))
            }
        }
        if let address = record.modeSHex, !address.isEmpty { send(.setIcao24Hex(address)) }
        appliedTail = record.registration
        lookup = .idle
    }
}

extension AircraftRegistryRecord {
    /// False for a tail number that is only reserved, or no longer belongs to an aircraft.
    var isAirframe: Bool {
        !(status == .reserved || (status == .deregistered && suggestedIcaoType == nil))
    }
}
