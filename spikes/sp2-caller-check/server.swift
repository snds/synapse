// SP2 (Stage 4): can the access process tell which program is on the other end of its socket?
// It takes the caller's audit token from the socket (LOCAL_PEERTOKEN, which can't be faked by a
// recycled process id), asks the OS for that process's code signature, and checks it against a
// requirement: signed by Apple's chain, this team, this identifier. Throwaway code.
// Usage: server <socket path> <team id> <identifier>
import Foundation
import Security

let args = CommandLine.arguments
guard args.count == 4 else { fputs("usage: server <socket> <team> <identifier>\n", stderr); exit(2) }
let (path, team, ident) = (args[1], args[2], args[3])
let requirementText = "anchor apple generic and identifier \"\(ident)\" and certificate leaf[subject.OU] = \"\(team)\""
var requirement: SecRequirement?
guard SecRequirementCreateWithString(requirementText as CFString, [], &requirement) == errSecSuccess, let req = requirement else {
    fputs("bad requirement\n", stderr); exit(2)
}

unlink(path)
let fd = socket(AF_UNIX, SOCK_STREAM, 0)
var addr = sockaddr_un()
addr.sun_family = sa_family_t(AF_UNIX)
withUnsafeMutableBytes(of: &addr.sun_path) { raw in
    let bytes = Array(path.utf8.prefix(raw.count - 1))
    raw.copyBytes(from: bytes)
    raw[bytes.count] = 0
}
let size = socklen_t(MemoryLayout<sockaddr_un>.size)
guard withUnsafePointer(to: &addr, { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(fd, $0, size) } }) == 0,
      listen(fd, 8) == 0 else { perror("bind/listen"); exit(1) }
print("listening"); fflush(stdout)

/// The caller's signing identifier and team, as the OS reads them, for the report.
func describe(_ code: SecCode) -> String {
    var staticCode: SecStaticCode?
    guard SecCodeCopyStaticCode(code, [], &staticCode) == errSecSuccess, let s = staticCode else { return "no static code" }
    var info: CFDictionary?
    SecCodeCopySigningInformation(s, SecCSFlags(rawValue: kSecCSSigningInformation), &info)
    let d = info as? [String: Any] ?? [:]
    let id = d[kSecCodeInfoIdentifier as String] as? String ?? "none"
    let tm = d[kSecCodeInfoTeamIdentifier as String] as? String ?? "none"
    return "identifier \(id), team \(tm)"
}

while true {
    let conn = accept(fd, nil, nil)
    if conn < 0 { continue }
    let start = DispatchTime.now()
    var token = audit_token_t()
    var len = socklen_t(MemoryLayout<audit_token_t>.size)
    var verdict = "refused"
    var detail = ""
    if getsockopt(conn, SOL_LOCAL, LOCAL_PEERTOKEN, &token, &len) != 0 {
        detail = "no audit token"
    } else {
        let tokenData = withUnsafeBytes(of: &token) { Data($0) }
        var code: SecCode?
        let attrs = [kSecGuestAttributeAudit as String: tokenData] as CFDictionary
        if SecCodeCopyGuestWithAttributes(nil, attrs, [], &code) != errSecSuccess || code == nil {
            detail = "the OS couldn't find the caller's code"
        } else {
            // The running process's signature state, then its file on disk against the same
            // requirement: a page changed after signing is only caught by the first once it's
            // loaded, so the second hashes every page.
            var status = SecCodeCheckValidity(code!, [], req)
            var staticCode: SecStaticCode?
            if status == errSecSuccess, SecCodeCopyStaticCode(code!, [], &staticCode) == errSecSuccess, let sc = staticCode {
                status = SecStaticCodeCheckValidity(sc, SecCSFlags(rawValue: kSecCSCheckAllArchitectures), req)
            }
            verdict = status == errSecSuccess ? "accepted" : "refused"
            let why = status == errSecSuccess ? "" : " (\(SecCopyErrorMessageString(status, nil) as String? ?? "\(status)"))"
            detail = describe(code!) + why
        }
    }
    let micros = (DispatchTime.now().uptimeNanoseconds - start.uptimeNanoseconds) / 1000
    let line = "\(verdict)\t\(detail)\t\(micros) µs\n"
    _ = line.withCString { write(conn, $0, strlen($0)) }
    close(conn)
}
