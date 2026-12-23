/// Something that is on board or not.
struct PadChecklistItem: Identifiable {
    let name: String
    let isOn: Bool
    let toggle: () -> Void

    var id: String { name }
}
