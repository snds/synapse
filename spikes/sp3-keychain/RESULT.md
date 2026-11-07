# SP3: secrets in the keychain, keys in the Secure Enclave

**Question (Stage 4, item 2):** can a signed Synapse program keep credentials where other programs running as you can't read them (K3, S4), with class keys wrapped by a Secure Enclave key (item 6)? The plan named Keychain access groups, which need a provisioning profile; this spike first measures what a signed command-line program gets on the free Personal Team without one.

**How (Mac):** `sp3.sh` builds one Swift program, signs it with the Apple Development certificate, and:

1. stores a stand-in value in the login keychain and reads it back (the program that made an item is on its access list);
2. has another program (macOS's `security` tool) ask for it: you click Deny on the dialog, and the script records whether the value was handed over;
3. tries the data protection keychain, where access groups live (expected to need the `keychain-access-groups` entitlement and a profile);
4. makes a Secure Enclave key in memory, and one kept in the keychain, and wraps and unwraps a stand-in class key with each.

It deletes everything it stored. The stand-in value isn't a secret.

**On the Personal MBP (2026-11-04):** compiled and ran first time.

| Step | Result |
|---|---|
| Login keychain: store, then read by the program that stored it | works; the value matches |
| Login keychain: another program (`security`) asks, Sean clicks Deny | refused |
| Data protection keychain (access groups) | refused: `-34018`, a required entitlement isn't present |
| Secure Enclave key, in memory only | made; wrap and unwrap work |
| Secure Enclave key, kept in the keychain | refused: `-34018`, the same entitlement |
| Delete the stand-in | works |

- **The login keychain guards an item by a dialog, not a rule.** Another program got nothing because Sean clicked Deny. Allow, or Always Allow, would have handed it over, and a program running as you can put up its own dialog to ask. So it guards against a silent read, not against a person tricked into a click. That isn't enough for K3 on its own.
- **Access groups need an entitlement that a bare command-line program can't carry.** `keychain-access-groups` must be granted by a provisioning profile, and a profile attaches to an app bundle. So the access process must ship inside a bundle (`.app`, or a helper inside Synapse's app) with an embedded profile. The free team's Xcode can make a development profile; whether one works for a background helper on macOS is the next thing to try.
- **The Secure Enclave works without the entitlement, but its keys can't be kept in the keychain.** A key made in memory wraps and unwraps a class key. To keep it, the access process can save the key's sealed form (CryptoKit's `SecureEnclave.P256…dataRepresentation`), which only this Mac's Secure Enclave can use, in a plain file. A copied file is useless on any other device. On this device it's usable by any program running as you, unless the key also asks for presence (Touch ID).

**What this means for item 6 (K3):**
1. Ship the access process as a signed bundle with a provisioning profile, so its items live in Synapse's access group. This is the plan's answer, and it needs SP3b: the same steps from inside a bundle with a free-team profile.
2. Meanwhile, under D110 (personal identities only), the login keychain plus a Secure Enclave key kept as its sealed form is the fallback. It's weaker: it relies on Sean's Deny and on presence.

## SP3b: from inside an app bundle with a free-team profile (Personal MBP, 2026-11-07)

Built in Xcode 27.2 as `design.snds.SP3b`, signed by the free Personal Team (`2B9BGCJ7YZ`) with the
profile Xcode made. [Steps](sp3b/README.md).

| Step | SP3 (bare program) | SP3b (bundle with a profile) |
|---|---|---|
| Entitlements the profile granted | none | `application-identifier` `2B9BGCJ7YZ.design.snds.SP3b`, `team-identifier`; `keychain-access-groups` empty |
| Data protection keychain: store, read back | refused, `-34018` | **works; the value matches** |
| The item's access group | none | `2B9BGCJ7YZ.design.snds.SP3b`, the app's own identifier |
| Another program (`security find-generic-password`) | asked by dialog | **"could not be found": it can't see the item** |
| A shared access group (Keychain Sharing) | none | none granted |
| Secure Enclave key kept in the keychain, found again by tag, wrap and unwrap | refused, `-34018` | **works** |
| Secure Enclave key as its sealed form | works | works (284 bytes, the same key rebuilt) |

- **K3 is answered on the Mac.** A token in the data protection keychain, in the group named after
  the signed app's identifier, is readable only by code signed with that identifier: no dialog to
  click through, and other programs can't even see it.
- **The Secure Enclave key lives in the keychain** too, so the sealed-form-in-a-file fallback isn't
  needed.
- **No shared group is needed.** Keychain Sharing granted none here, and the default group already
  belongs to the app alone. Item 6 keeps the access process's items in its own default group.
- **What it costs:** the access process ships as a signed app bundle with a profile. On the free
  team that runs on Sean's own Macs, with the development profile renewed by a rebuild in Xcode
  (they last days, not a year). Other people's installs need Developer ID and notarization (D94):
  the same bundle, signed for distribution.

Not run yet: the Windows half (a TPM key with Hello) on the Windows PC.

**Run it again:** `spikes/sp3-keychain/sp3.sh` from the repo, on a Mac with the certificate.
