import FlightDeckKit

/// What the pilot has chosen of one published procedure.
struct PadProcedureChoice: Equatable {
    var procedureId: String?
    var runway: String?
    /// Enroute transition, or the initial approach fix of an approach.
    var transition: String?
    var isVectorsToFinal = false
    /// First and last point of a departure that is flown in part; nil for its ends.
    var joinAt: String?
    var leaveAt: String?
    var includesMissedApproach = true

    /// The transition is not flown when radar vectors lead to the final approach course.
    var flownTransition: String? { isVectorsToFinal ? nil : transition }

    /// Keeps the choices that the procedure has and takes its first ones for the others.
    mutating func select(_ procedure: CifpProcedureSummary) {
        procedureId = procedure.id
        joinAt = nil
        leaveAt = nil
        let transitions = procedure.enrouteOrFeederTransitions
        if !transitions.contains(where: { $0.ident == transition }) {
            transition = transitions.first?.ident
        }
        let runways = procedure.runwayTransitions
        if !runways.contains(where: { $0.ident == runway }) {
            runway = runways.first?.ident
        }
    }

    /// Repeats the choices with which the procedure was added to the route.
    mutating func restore(_ loaded: LoadedProcedureSelection, as procedure: CifpProcedureSummary) {
        procedureId = procedure.id
        runway = loaded.runwayTransitionIdent
        transition = loaded.enrouteOrFeederTransitionIdent
        isVectorsToFinal = loaded.isVectorsToFinal
        joinAt = loaded.partialStartFixIdent
        leaveAt = loaded.partialExitFixIdent
        if procedure.kind == .approach { includesMissedApproach = loaded.includeMissedApproach }
    }
}

extension CifpProcedureDatabase {
    /// Points of the procedure as chosen. `trimmed: false` ignores where a departure is joined and left.
    func assemble(
        _ procedure: CifpProcedureSummary, with choice: PadProcedureChoice, trimmed: Bool = true
    ) -> CifpAssembledProcedure {
        let isTrimmed = trimmed && procedure.kind == .sid
        return assembleProcedure(
            for: procedure,
            runwayTransitionIdent: choice.runway,
            enrouteOrFeederTransitionIdent: choice.flownTransition,
            isVectorsToFinal: procedure.kind == .approach && choice.isVectorsToFinal,
            partialStartFixIdent: isTrimmed ? choice.joinAt : nil,
            partialExitFixIdent: isTrimmed ? choice.leaveAt : nil,
            includeMissedApproach: choice.includesMissedApproach
        )
    }
}

/// Writes procedure values the way a pilot would say them.
enum PadProcedureWords {
    /// "RW22B" stands for every runway 22.
    static func runway(_ ident: String) -> String {
        let name = ident.hasPrefix("RW") ? String(ident.dropFirst(2)) : ident
        return name.hasSuffix("B") ? "\(name.dropLast()), all" : name
    }

    /// Where a procedure on the route is flown and from which point.
    static func detail(_ loaded: LoadedProcedureSelection) -> String {
        var parts = [loaded.airportIdent]
        if let runway = loaded.runwayTransitionIdent, !runway.isEmpty {
            parts.append("runway \(Self.runway(runway))")
        }
        if loaded.isVectorsToFinal {
            parts.append("vectors to final")
        } else if let transition = loaded.enrouteOrFeederTransitionIdent, !transition.isEmpty {
            parts.append("via \(transition)")
        }
        if loaded.isPartial { parts.append("in part") }
        return parts.joined(separator: ", ")
    }

    static func cycle(_ validity: AeroPackValidity) -> String? {
        guard let pack = validity.activePack else { return nil }
        let end = PadFormat.zuluDay(Int64(pack.effectiveUntilUtc.timeIntervalSince1970))
        return "Cycle \(pack.airacCode), valid until \(end)"
    }
}
