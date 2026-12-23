/// Counts problems in words, the worst kind only.
enum PadProblemCount {
    static func text(for problems: [PadProblem]) -> (status: PadStatus, text: String)? {
        let stops = problems.count { $0.status == .stop }
        if stops > 0 { return (.stop, stops == 1 ? "1 problem" : "\(stops) problems") }
        let cautions = problems.count { $0.status == .caution }
        if cautions > 0 { return (.caution, cautions == 1 ? "1 thing to check" : "\(cautions) things to check") }
        return nil
    }
}
