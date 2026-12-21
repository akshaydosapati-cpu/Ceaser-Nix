import Foundation
import Security

public enum KeychainWrite {
    public static func save(update: () -> OSStatus, insert: () -> OSStatus) -> Bool {
        let status = update()
        if status == errSecItemNotFound { return insert() == errSecSuccess }
        return status == errSecSuccess
    }
}

/// API keys live in the login Keychain as generic passwords (service
/// `com.ceaser.nix`, account = the env var name). They are never read back
/// into the UI, only "Saved in Keychain", and never written to files.
/// `CEASER_NIX_KEYCHAIN_SERVICE` points tests at a throwaway service.
public enum KeychainStore {
    public static var service = ProcessInfo.processInfo.environment["CEASER_NIX_KEYCHAIN_SERVICE"] ?? "com.ceaser.nix"
    private static let legacyService = "ai.freefall.app"

    @discardableResult
    public static func save(_ value: String, account: String) -> Bool {
        let query: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                    kSecAttrService as String: service, kSecAttrAccount as String: account]
        let attributes: [String: Any] = [kSecValueData as String: Data(value.utf8),
                                         kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlocked]
        return KeychainWrite.save(
            update: { SecItemUpdate(query as CFDictionary, attributes as CFDictionary) },
            insert: { SecItemAdd(query.merging(attributes) { _, new in new } as CFDictionary, nil) }
        )
    }

    /// Only for handing the key to the brain process the app starts; never shown in the UI.
    public static func read(account: String) -> String? {
        let legacyAccount = account.replacingOccurrences(of: "CEASER_NIX_", with: "FREEFALL_")
        for (candidateService, candidateAccount) in [(service, account), (legacyService, legacyAccount)] {
            let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                    kSecAttrService as String: candidateService,
                                    kSecAttrAccount as String: candidateAccount,
                                    kSecReturnData as String: true,
                                    kSecMatchLimit as String: kSecMatchLimitOne]
            var out: CFTypeRef?
            if SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data {
                return String(data: d, encoding: .utf8)
            }
        }
        return nil
    }

    public static func has(account: String) -> Bool {
        let legacyAccount = account.replacingOccurrences(of: "CEASER_NIX_", with: "FREEFALL_")
        for (candidateService, candidateAccount) in [(service, account), (legacyService, legacyAccount)] {
            let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                    kSecAttrService as String: candidateService,
                                    kSecAttrAccount as String: candidateAccount,
                                    kSecReturnAttributes as String: true]
            if SecItemCopyMatching(q as CFDictionary, nil) == errSecSuccess { return true }
        }
        return false
    }

    @discardableResult
    public static func delete(account: String) -> Bool {
        let legacyAccount = account.replacingOccurrences(of: "CEASER_NIX_", with: "FREEFALL_")
        var deleted = false
        for (candidateService, candidateAccount) in [(service, account), (legacyService, legacyAccount)] {
            let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                    kSecAttrService as String: candidateService,
                                    kSecAttrAccount as String: candidateAccount]
            let status = SecItemDelete(q as CFDictionary)
            deleted = deleted || status == errSecSuccess
        }
        return deleted
    }

    /// The keys for `accounts` that are saved, as env var name -> value.
    public static func keys(for accounts: [String], read: (String) -> String? = KeychainStore.read) -> [String: String] {
        var out: [String: String] = [:]
        for a in accounts { if let v = read(a), !v.isEmpty { out[a] = v } }
        return out
    }
}
