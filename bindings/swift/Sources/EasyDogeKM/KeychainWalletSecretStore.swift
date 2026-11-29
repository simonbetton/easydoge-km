import Foundation
import LocalAuthentication
import Security

public final actor KeychainWalletSecretStore: WalletSecretStore {
    private let service: String
    private let addItem: @Sendable ([String: Any]) -> OSStatus
    private let copyItem: @Sendable ([String: Any]) -> (OSStatus, CFTypeRef?)

    public init(service: String = "io.easydoge.km.wallet-secrets") {
        self.init(
            service: service,
            addItem: { SecItemAdd($0 as CFDictionary, nil) },
            copyItem: {
                var result: CFTypeRef?
                let status = SecItemCopyMatching($0 as CFDictionary, &result)
                return (status, result)
            }
        )
    }

    init(
        service: String,
        addItem: @escaping @Sendable ([String: Any]) -> OSStatus,
        copyItem: @escaping @Sendable ([String: Any]) -> (OSStatus, CFTypeRef?)
    ) {
        self.service = service
        self.addItem = addItem
        self.copyItem = copyItem
    }

    public func storeMnemonic(
        _ mnemonic: String,
        protection: StoredWalletProtection
    ) async throws -> StoredWalletHandle {
        let id = UUID().uuidString
        let data = Data(mnemonic.utf8)
        var query = baseQuery(account: id)
        query[kSecValueData as String] = data
        query[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        if let accessControl = try makeAccessControl(protection: protection) {
            query[kSecAttrAccessControl as String] = accessControl
            query.removeValue(forKey: kSecAttrAccessible as String)
        }

        let status = addItem(query)
        guard status == errSecSuccess else {
            throw KeychainWalletSecretStoreError.keychain(status)
        }
        return StoredWalletHandle(id: id)
    }

    public func exportMnemonic(
        handle: StoredWalletHandle,
        protection: StoredWalletProtection
    ) async throws -> String {
        var query = baseQuery(account: handle.id)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        if protection != .noPrompt {
            let context = LAContext()
            context.localizedReason = "Unlock Dogecoin wallet secret"
            query[kSecUseAuthenticationContext as String] = context
        }

        return try readMnemonic(query)
    }

    public func protectionLevel(handle: StoredWalletHandle) async throws -> StorageProtectionLevel {
        let query = attributesQuery(account: handle.id)
        let (status, _) = copyItem(query)
        if status == errSecSuccess {
            return .osBacked
        }
        #if os(macOS) && !targetEnvironment(macCatalyst)
        if status == errSecItemNotFound {
            let (legacyStatus, _) = copyItem(legacyQuery(from: query))
            guard legacyStatus == errSecSuccess else {
                throw KeychainWalletSecretStoreError.keychain(legacyStatus)
            }
            return .unsupported
        }
        #endif
        throw KeychainWalletSecretStoreError.keychain(status)
    }

    #if os(macOS) && !targetEnvironment(macCatalyst)
    /// Reads a handle created by a version that used the file-based macOS Keychain.
    /// Call from an explicit recovery flow after authenticating the user in the host app.
    public func recoverLegacyMnemonic(handle: StoredWalletHandle) async throws -> String {
        let (status, _) = copyItem(attributesQuery(account: handle.id))
        guard status == errSecItemNotFound else {
            if status == errSecSuccess {
                throw KeychainWalletSecretStoreError.legacyRecoveryUnavailable
            }
            throw KeychainWalletSecretStoreError.keychain(status)
        }
        var query = legacyQuery(from: baseQuery(account: handle.id))
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        return try readMnemonic(query)
    }

    private func legacyQuery(from query: [String: Any]) -> [String: Any] {
        var query = query
        query.removeValue(forKey: kSecUseDataProtectionKeychain as String)
        return query
    }
    #endif

    private func readMnemonic(_ query: [String: Any]) throws -> String {
        let (status, result) = copyItem(query)
        guard status == errSecSuccess else {
            throw KeychainWalletSecretStoreError.keychain(status)
        }
        guard let data = result as? Data, let mnemonic = String(data: data, encoding: .utf8) else {
            throw KeychainWalletSecretStoreError.invalidData
        }
        return mnemonic
    }

    private func attributesQuery(account: String) -> [String: Any] {
        var query = baseQuery(account: account)
        query[kSecReturnAttributes as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        return query
    }

    private func baseQuery(account: String) -> [String: Any] {
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account
        ]
        #if os(macOS) && !targetEnvironment(macCatalyst)
        query[kSecUseDataProtectionKeychain as String] = true
        #endif
        return query
    }

    private func makeAccessControl(protection: StoredWalletProtection) throws -> SecAccessControl? {
        guard protection != .noPrompt else { return nil }
        var error: Unmanaged<CFError>?
        let flags: SecAccessControlCreateFlags
        if protection == .biometric {
            if #available(iOS 11.3, macOS 10.13.4, *) {
                flags = [.biometryCurrentSet]
            } else {
                flags = [.userPresence]
            }
        } else {
            flags = [.userPresence]
        }
        guard let accessControl = SecAccessControlCreateWithFlags(
            nil,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            flags,
            &error
        ) else {
            throw error?.takeRetainedValue() ?? KeychainWalletSecretStoreError.accessControl
        }
        return accessControl
    }
}

public enum KeychainWalletSecretStoreError: Error, Sendable, Equatable {
    case keychain(OSStatus)
    case accessControl
    case invalidData
    #if os(macOS) && !targetEnvironment(macCatalyst)
    case legacyRecoveryUnavailable
    #endif
}
