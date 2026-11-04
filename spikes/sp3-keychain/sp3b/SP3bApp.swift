// SP3b (Stage 4): SP3's keychain steps again, this time from inside an app bundle that Xcode signs
// with a free Personal Team provisioning profile. SP3 showed a bare command-line program gets
// -34018 (no entitlement) for the data protection keychain and for a kept Secure Enclave key.
// The question: does a profile from the free team grant what the access process needs?
// Stores only a stand-in value; "Delete everything" removes all of it. Throwaway code.
import CryptoKit
import Security
import SwiftUI

let service = "design.snds.sp3b"
let account = "stand-in"
let tag = "design.snds.sp3b.se-key".data(using: .utf8)!

func msg(_ s: OSStatus) -> String {
    "\(s) " + ((SecCopyErrorMessageString(s, nil) as String?) ?? "")
}

/// What the running app was actually granted, read from its own signature.
func entitlement(_ name: String) -> String {
    guard let task = SecTaskCreateFromSelf(nil),
          let v = SecTaskCopyValueForEntitlement(task, name as CFString, nil) else { return "(none)" }
    return "\(v)"
}

func firstSharedGroup() -> String? {
    guard let task = SecTaskCreateFromSelf(nil),
          let v = SecTaskCopyValueForEntitlement(task, "keychain-access-groups" as CFString, nil),
          let list = v as? [String] else { return nil }
    return list.first
}

/// Store, then read back, a stand-in in the data protection keychain, in `group` (nil: the default).
func dpRoundTrip(group: String?, label: String) -> [String] {
    var q: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: service,
        kSecAttrAccount as String: account + (group == nil ? "" : "-shared"),
        kSecUseDataProtectionKeychain as String: true,
    ]
    if let group { q[kSecAttrAccessGroup as String] = group }
    SecItemDelete(q as CFDictionary)
    var add = q
    add[kSecValueData as String] = "not-a-secret".data(using: .utf8)!
    add[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    let s1 = SecItemAdd(add as CFDictionary, nil)
    var out = ["\(label): store \(msg(s1))"]
    guard s1 == errSecSuccess else { return out }
    var read = q
    read[kSecReturnData as String] = true
    read[kSecReturnAttributes as String] = true
    var got: CFTypeRef?
    let s2 = SecItemCopyMatching(read as CFDictionary, &got)
    let d = got as? [String: Any]
    let ok = (d?[kSecValueData as String] as? Data).flatMap { String(data: $0, encoding: .utf8) } == "not-a-secret"
    out.append("\(label): read back \(msg(s2))\(ok ? " (value matches)" : "")")
    out.append("\(label): its access group is \(d?[kSecAttrAccessGroup as String] as? String ?? "?")")
    return out
}

/// A Secure Enclave key kept in the keychain, found again by its tag, then used to wrap and unwrap.
func seKept() -> [String] {
    let find: [String: Any] = [
        kSecClass as String: kSecClassKey,
        kSecAttrApplicationTag as String: tag,
        kSecUseDataProtectionKeychain as String: true,
    ]
    SecItemDelete(find as CFDictionary)
    var err: Unmanaged<CFError>?
    guard let ac = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                                                   .privateKeyUsage, &err) else {
        return ["Secure Enclave key (kept): access control failed: \(err!.takeRetainedValue())"]
    }
    let attrs: [String: Any] = [
        kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom,
        kSecAttrKeySizeInBits as String: 256,
        kSecAttrTokenID as String: kSecAttrTokenIDSecureEnclave,
        kSecUseDataProtectionKeychain as String: true,
        kSecPrivateKeyAttrs as String: [
            kSecAttrIsPermanent as String: true,
            kSecAttrApplicationTag as String: tag,
            kSecAttrAccessControl as String: ac,
        ] as [String: Any],
    ]
    guard SecKeyCreateRandomKey(attrs as CFDictionary, &err) != nil else {
        return ["Secure Enclave key (kept): refused, \(err!.takeRetainedValue())"]
    }
    // Find it again from the keychain, as a later launch would.
    var q = find
    q[kSecReturnRef as String] = true
    var ref: CFTypeRef?
    let s = SecItemCopyMatching(q as CFDictionary, &ref)
    guard s == errSecSuccess, let r = ref else { return ["Secure Enclave key (kept): made, but not found again: \(msg(s))"] }
    let key = r as! SecKey
    guard let pub = SecKeyCopyPublicKey(key) else { return ["Secure Enclave key (kept): no public key"] }
    let alg = SecKeyAlgorithm.eciesEncryptionCofactorVariableIVX963SHA256AESGCM
    let classKey = Data((0..<32).map { _ in UInt8.random(in: 0...255) })
    guard let wrapped = SecKeyCreateEncryptedData(pub, alg, classKey as CFData, &err) as Data?,
          let back = SecKeyCreateDecryptedData(key, alg, wrapped as CFData, &err) as Data? else {
        return ["Secure Enclave key (kept): wrap/unwrap failed: \(err!.takeRetainedValue())"]
    }
    return ["Secure Enclave key (kept): made, found again by its tag; wrap and unwrap \(back == classKey ? "work" : "MISMATCH")"]
}

/// The fallback SP3 proposed: a Secure Enclave key saved as its sealed form, which needs no entitlement.
func seSealed() -> String {
    do {
        let k = try SecureEnclave.P256.KeyAgreement.PrivateKey()
        let again = try SecureEnclave.P256.KeyAgreement.PrivateKey(dataRepresentation: k.dataRepresentation)
        return "Secure Enclave key (sealed form, \(k.dataRepresentation.count) bytes): rebuilt from its bytes, same key: \(again.publicKey.rawRepresentation == k.publicKey.rawRepresentation)"
    } catch {
        return "Secure Enclave key (sealed form): \(error)"
    }
}

func runAll() -> [String] {
    var out = ["== what the profile granted",
               "application-identifier: \(entitlement("com.apple.application-identifier"))",
               "team-identifier: \(entitlement("com.apple.developer.team-identifier"))",
               "keychain-access-groups: \(entitlement("keychain-access-groups"))",
               "", "== the data protection keychain"]
    out += dpRoundTrip(group: nil, label: "default group")
    if let g = firstSharedGroup() { out += dpRoundTrip(group: g, label: "shared group") }
    else { out.append("shared group: none granted (Keychain Sharing not added, or not allowed on this team)") }
    out += ["", "== the Secure Enclave"] + seKept() + [seSealed()]
    out += ["", "The stand-ins stay until you press Delete everything, so you can check from Terminal:",
            "  security find-generic-password -s \(service) -w",
            "(expected: not found, since data protection items aren't visible to that tool)"]
    return out
}

func deleteAll() -> String {
    let a = SecItemDelete([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                           kSecUseDataProtectionKeychain as String: true] as CFDictionary)
    let b = SecItemDelete([kSecClass as String: kSecClassKey, kSecAttrApplicationTag as String: tag,
                           kSecUseDataProtectionKeychain as String: true] as CFDictionary)
    return "delete: items \(msg(a)); key \(msg(b))"
}

@main
struct SP3bApp: App {
    @State private var lines: [String] = []
    var body: some Scene {
        WindowGroup {
            VStack(alignment: .leading) {
                ScrollView {
                    Text(lines.joined(separator: "\n"))
                        .font(.system(.body, design: .monospaced))
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding()
                }
                HStack {
                    Button("Run again") { lines = runAll() }
                    Button("Delete everything") { lines.append(deleteAll()) }
                }.padding()
            }
            .frame(minWidth: 720, minHeight: 480)
            .task { lines = runAll(); print(lines.joined(separator: "\n")) }
        }
    }
}
