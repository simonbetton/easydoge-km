#if os(macOS) && !targetEnvironment(macCatalyst)
import Foundation
import Security
import Testing
@testable import EasyDogeKM

private final class KeychainStub: @unchecked Sendable {
    struct Query: Equatable {
        let protected: Bool
        let returnsData: Bool
        let returnsAttributes: Bool
        let account: String?
    }

    private let lock = NSLock()
    private var calls: [Query] = []
    private let primaryStatus: OSStatus
    private let legacyStatus: OSStatus

    init(primaryStatus: OSStatus = errSecSuccess, legacyStatus: OSStatus = errSecSuccess) {
        self.primaryStatus = primaryStatus
        self.legacyStatus = legacyStatus
    }

    var queries: [Query] {
        lock.withLock { calls }
    }

    func makeStore() -> KeychainWalletSecretStore {
        KeychainWalletSecretStore(
            service: "io.easydoge.km.test-only",
            addItem: { query in
                self.record(query)
                #expect(query[kSecAttrAccessible as String] as? String
                        == kSecAttrAccessibleWhenUnlockedThisDeviceOnly as String)
                return self.primaryStatus
            },
            copyItem: { query in
                let recorded = self.record(query)
                let status = recorded.protected ? self.primaryStatus : self.legacyStatus
                let value = recorded.returnsData && status == errSecSuccess
                    ? Data("test-only value".utf8) as CFData
                    : nil
                return (status, value)
            }
        )
    }

    @discardableResult
    private func record(_ query: [String: Any]) -> Query {
        let recorded = Query(
            protected: query[kSecUseDataProtectionKeychain as String] as? Bool == true,
            returnsData: query[kSecReturnData as String] as? Bool == true,
            returnsAttributes: query[kSecReturnAttributes as String] as? Bool == true,
            account: query[kSecAttrAccount as String] as? String
        )
        lock.withLock { calls.append(recorded) }
        return recorded
    }
}

@Suite struct KeychainWalletSecretStoreTests {
    private let handle = StoredWalletHandle(id: "test-only-handle")

    @Test func writesAndReadsUseDataProtection() async throws {
        let keychain = KeychainStub()
        let store = keychain.makeStore()
        let stored = try await store.storeMnemonic("test-only value", protection: .noPrompt)
        let exported = try await store.exportMnemonic(handle: stored, protection: .noPrompt)
        let protection = try await store.protectionLevel(handle: stored)
        #expect(exported == "test-only value")
        #expect(protection == .osBacked)
        #expect(keychain.queries == [
            .init(protected: true, returnsData: false, returnsAttributes: false, account: stored.id),
            .init(protected: true, returnsData: true, returnsAttributes: false, account: stored.id),
            .init(protected: true, returnsData: false, returnsAttributes: true, account: stored.id)
        ])
    }

    @Test func legacyWalletRequiresExplicitRecovery() async throws {
        let keychain = KeychainStub(primaryStatus: errSecItemNotFound)
        let store = keychain.makeStore()
        await #expect(throws: KeychainWalletSecretStoreError.keychain(errSecItemNotFound)) {
            _ = try await store.exportMnemonic(handle: handle, protection: .biometric)
        }
        let protection = try await store.protectionLevel(handle: handle)
        let recovered = try await store.recoverLegacyMnemonic(handle: handle)
        #expect(protection == .unsupported)
        #expect(recovered == "test-only value")
        #expect(keychain.queries == [
            .init(protected: true, returnsData: true, returnsAttributes: false, account: handle.id),
            .init(protected: true, returnsData: false, returnsAttributes: true, account: handle.id),
            .init(protected: false, returnsData: false, returnsAttributes: true, account: handle.id),
            .init(protected: true, returnsData: false, returnsAttributes: true, account: handle.id),
            .init(protected: false, returnsData: true, returnsAttributes: false, account: handle.id)
        ])
    }

    @Test(arguments: [errSecAuthFailed, errSecMissingEntitlement, errSecInteractionNotAllowed])
    func protectedOperationFailureDoesNotTryLegacy(status: OSStatus) async {
        let keychain = KeychainStub(primaryStatus: status)
        let store = keychain.makeStore()
        await #expect(throws: KeychainWalletSecretStoreError.keychain(status)) {
            _ = try await store.storeMnemonic("test-only value", protection: .noPrompt)
        }
        await #expect(throws: KeychainWalletSecretStoreError.keychain(status)) {
            _ = try await store.exportMnemonic(handle: handle, protection: .noPrompt)
        }
        await #expect(throws: KeychainWalletSecretStoreError.keychain(status)) {
            _ = try await store.protectionLevel(handle: handle)
        }
        await #expect(throws: KeychainWalletSecretStoreError.keychain(status)) {
            _ = try await store.recoverLegacyMnemonic(handle: handle)
        }
        #expect(keychain.queries.count == 4)
        let allProtected = keychain.queries.allSatisfy { $0.protected }
        #expect(allProtected)
    }

    @Test func protectedHandlePreventsLegacyRecovery() async {
        let keychain = KeychainStub()
        await #expect(throws: KeychainWalletSecretStoreError.legacyRecoveryUnavailable) {
            _ = try await keychain.makeStore().recoverLegacyMnemonic(handle: handle)
        }
        #expect(keychain.queries == [
            .init(protected: true, returnsData: false, returnsAttributes: true, account: handle.id)
        ])
    }

    @Test func missingHandleRemainsAnError() async {
        let keychain = KeychainStub(primaryStatus: errSecItemNotFound, legacyStatus: errSecItemNotFound)
        let store = keychain.makeStore()
        await #expect(throws: KeychainWalletSecretStoreError.keychain(errSecItemNotFound)) {
            _ = try await store.protectionLevel(handle: handle)
        }
        await #expect(throws: KeychainWalletSecretStoreError.keychain(errSecItemNotFound)) {
            _ = try await store.recoverLegacyMnemonic(handle: handle)
        }
    }
}
#endif
