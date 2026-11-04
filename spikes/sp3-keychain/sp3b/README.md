# SP3b: SP3 again, from inside an app bundle with a free-team profile

SP3 showed that a bare command-line program can't use access groups or keep a Secure Enclave key: both need an entitlement, which only a provisioning profile can grant, and only an app bundle can carry a profile. SP3b asks whether the free Personal Team's profile grants it.

## Steps (Xcode, about 5 minutes)

1. **New project.** Xcode → File → New → Project → **macOS → App** → Next.
   - Product Name: `SP3b`.
   - Team: your **Personal Team**.
   - Organization Identifier: `design.snds`, which makes the bundle ID `design.snds.SP3b`.
   - Interface: **SwiftUI**. Language: **Swift**. Testing System: **None**. Storage: **None**.
   - Save it outside the repo, for example in `~/Desktop`.
2. **Use the spike's code.**
   - In the project navigator, delete `ContentView.swift` and `SP3bApp.swift` (Move to Trash).
   - Drag in `spikes/sp3-keychain/sp3b/SP3bApp.swift` from the repo, with **Copy items if needed** ticked.
3. **Add Keychain Sharing.** Select the SP3b target → **Signing & Capabilities** → **+ Capability** → **Keychain Sharing**. Leave the group Xcode offers (`design.snds.SP3b`).
   - If Xcode refuses the capability on the Personal Team, note the message, remove the capability, and carry on. That refusal is itself a result.
4. **Run** with ⌘R. A window lists the results, and the same text appears in Xcode's console.
   - If macOS asks for your login password or keychain access, allow it. This is the app's own item.
5. **Check from Terminal** while the window is still open:
   ```bash
   security find-generic-password -s design.snds.sp3b -w
   ```
   Expected: "could not be found". Another program can't even see the item.
6. **Paste:** the window's text, step 5's output, and any message from step 3.
7. **Clean up:** press **Delete everything** and quit. You can trash the Xcode project afterwards.

The app stores only a stand-in value, `not-a-secret`, and its own test key.
