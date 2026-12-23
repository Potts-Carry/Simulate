/// Another sheet opened from the form.
enum PadFilingPresentation: String, Identifiable {
    case account, aircraft, pilot

    var id: String { rawValue }
}
