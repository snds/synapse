// SP2's caller: connects to the server's socket and prints its verdict. Throwaway code.
import Foundation
let path = CommandLine.arguments[1]
let fd = socket(AF_UNIX, SOCK_STREAM, 0)
var addr = sockaddr_un()
addr.sun_family = sa_family_t(AF_UNIX)
withUnsafeMutableBytes(of: &addr.sun_path) { raw in
    let bytes = Array(path.utf8.prefix(raw.count - 1))
    raw.copyBytes(from: bytes)
    raw[bytes.count] = 0
}
let size = socklen_t(MemoryLayout<sockaddr_un>.size)
guard withUnsafePointer(to: &addr, { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(fd, $0, size) } }) == 0 else {
    perror("connect"); exit(1)
}
var buf = [UInt8](repeating: 0, count: 4096)
let n = read(fd, &buf, buf.count)
print(String(decoding: buf[0..<max(0, n)], as: UTF8.self), terminator: "")
