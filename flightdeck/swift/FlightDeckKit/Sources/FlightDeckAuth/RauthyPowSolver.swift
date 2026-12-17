import CryptoKit
import Foundation

/// Pure-Swift solver for Rauthy's `spow` proof-of-work challenges (`POST {issuer}/pow`).
///
/// Challenge format: `1:<difficulty>:<unix_exp>:<salt>:<challenge>:`
/// Appends a decimal counter starting at `0` until SHA-256 of the full string has at least
/// `difficulty` leading zero bits (MSB-first).
public enum RauthyPowSolver {
    public static func solve(_ rawChallenge: String) throws -> String {
        let challenge = rawChallenge.trimmingCharacters(in: .whitespacesAndNewlines)
        let difficulty = try parseDifficulty(from: challenge)
        return try searchSolution(challenge: challenge, difficulty: difficulty)
    }

    public static func solveAsync(_ rawChallenge: String) async throws -> String {
        let challenge = rawChallenge.trimmingCharacters(in: .whitespacesAndNewlines)
        let difficulty = try parseDifficulty(from: challenge)
        let worker = Task.detached(priority: .userInitiated) {
            try searchSolution(challenge: challenge, difficulty: difficulty)
        }
        return try await withTaskCancellationHandler {
            try await worker.value
        } onCancel: {
            worker.cancel()
        }
    }

    public static func hasLeadingZeroBits(_ digest: SHA256Digest, count: Int) -> Bool {
        if count <= 0 {
            return true
        }
        let fullBytes = count / 8
        let remainderBits = count % 8
        var index = 0
        for byte in digest {
            if index < fullBytes {
                if byte != 0 {
                    return false
                }
            } else if index == fullBytes && remainderBits > 0 {
                let mask = UInt8(0xFF) << (8 - remainderBits)
                return (byte & mask) == 0
            } else {
                return true
            }
            index += 1
        }
        return index > fullBytes || (index == fullBytes && remainderBits == 0)
    }

    static func parseDifficulty(from challenge: String) throws -> Int {
        let parts = challenge.split(separator: ":", omittingEmptySubsequences: false)
        guard parts.count >= 6,
              parts[0] == "1",
              let difficulty = Int(parts[1]),
              (1...32).contains(difficulty),
              challenge.hasSuffix(":")
        else {
            throw AuthorizationChallengeError.invalidPowChallenge("Malformed PoW challenge format.")
        }
        return difficulty
    }

    private static func searchSolution(challenge: String, difficulty: Int) throws -> String {
        let prefixBytes = Data(challenge.utf8)
        var counter: UInt64 = 0
        while true {
            if (counter & 0x0FFF) == 0 {
                try Task.checkCancellation()
            }
            let counterString = String(counter)
            var candidate = Data()
            candidate.reserveCapacity(prefixBytes.count + counterString.utf8.count)
            candidate.append(prefixBytes)
            candidate.append(contentsOf: counterString.utf8)

            let digest = SHA256.hash(data: candidate)
            if hasLeadingZeroBits(digest, count: difficulty) {
                return challenge + counterString
            }
            counter &+= 1
            if counter == 0 {
                throw AuthorizationChallengeError.invalidPowChallenge("Proof-of-work search exhausted.")
            }
        }
    }
}
