// SP3 (Stage 4): what a signed command-line program can do with the keychain and the Secure
// Enclave on the free Personal Team, with no provisioning profile. Throwaway code.
// Usage: sp3 store | read | delete | dp | se-ephemeral | se-permanent
import Foundation
import Security

let service = "design.snds.sp3", account = "canary"
let canary = "sp3-canary-not-a-secret"
func say(_ s: String) { print(s) }
func msg(_ st: OSStatus) -> String { "\(st) \(SecCopyErrorMessageString(st, nil) as String? ?? "")" }

switch CommandLine.arguments.dropFirst().first ?? "" {
case "store":
    // The login keychain; its access list trusts the program that made the item.
    let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                            kSecAttrAccount as String: account, kSecValueData as String: Data(canary.utf8)]
    SecItemDelete(q as CFDictionary)
    say("store: " + msg(SecItemAdd(q as CFDictionary, nil)))
case "read":
    let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                            kSecAttrAccount as String: account, kSecReturnData as String: true]
    var out: CFTypeRef?
    let st = SecItemCopyMatching(q as CFDictionary, &out)
    let ok = (out as? Data).map { String(decoding: $0, as: UTF8.self) == canary } ?? false
    say("read by the program that stored it: " + msg(st) + (ok ? " (value matches)" : ""))
case "delete":
    let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                            kSecAttrAccount as String: account]
    say("delete: " + msg(SecItemDelete(q as CFDictionary)))
case "dp":
    // The data protection keychain, as iOS has it: items scoped to an access group. Needs the
    // keychain-access-groups entitlement, which needs a provisioning profile.
    let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service + ".dp",
                            kSecAttrAccount as String: account, kSecValueData as String: Data(canary.utf8),
                            kSecUseDataProtectionKeychain as String: true,
                            kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly]
    let st = SecItemAdd(q as CFDictionary, nil)
    say("data protection keychain: " + msg(st))
    if st == errSecSuccess { SecItemDelete(q as CFDictionary) }
case "se-ephemeral", "se-permanent":
    let permanent = CommandLine.arguments[1] == "se-permanent"
    var err: Unmanaged<CFError>?
    var priv: [String: Any] = [kSecAttrIsPermanent as String: permanent]
    if permanent { priv[kSecAttrApplicationTag as String] = Data((service + ".key").utf8) }
    let attrs: [String: Any] = [kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeySizeInBits as String: 256,
                                kSecAttrTokenID as String: kSecAttrTokenIDSecureEnclave, kSecPrivateKeyAttrs as String: priv]
    guard let key = SecKeyCreateRandomKey(attrs as CFDictionary, &err) else {
        say("Secure Enclave key (\(permanent ? "kept in the keychain" : "in memory only")): refused, " + (err.map { "\($0.takeRetainedValue())" } ?? "?"))
        break
    }
    // Wrap and unwrap a class key, as item 6 would.
    let pub = SecKeyCopyPublicKey(key)!
    let alg = SecKeyAlgorithm.eciesEncryptionCofactorX963SHA256AESGCM
    let wrapped = SecKeyCreateEncryptedData(pub, alg, Data(canary.utf8) as CFData, &err) as Data?
    let back = wrapped.flatMap { SecKeyCreateDecryptedData(key, alg, $0 as CFData, &err) as Data? }
    let ok = back.map { String(decoding: $0, as: UTF8.self) == canary } ?? false
    say("Secure Enclave key (\(permanent ? "kept in the keychain" : "in memory only")): made; wrap and unwrap \(ok ? "work" : "failed")")
    if permanent {
        let q: [String: Any] = [kSecClass as String: kSecClassKey, kSecAttrApplicationTag as String: Data((service + ".key").utf8)]
        SecItemDelete(q as CFDictionary)
    }
default:
    say("usage: sp3 store | read | delete | dp | se-ephemeral | se-permanent")
}
