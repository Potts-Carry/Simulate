import Foundation

/// Deletes downloaded files. To free a large one takes the system about a tenth of a second, so it
/// is moved out of the way at once and freed in the background. The system empties the temporary
/// folder when the app ends before that.
enum AeroRemoval {
    static func remove(_ file: URL) throws {
        let aside = FileManager.default.temporaryDirectory.appendingPathComponent("removed-\(UUID().uuidString)")
        // Unlike a move by the file manager this never copies, which another volume would need.
        guard rename(file.path, aside.path) == 0 else {
            try FileManager.default.removeItem(at: file)
            return
        }
        Task.detached(priority: .utility) { try? FileManager.default.removeItem(at: aside) }
    }
}
