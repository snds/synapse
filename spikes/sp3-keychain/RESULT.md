# SP3: secrets in the keychain, keys in the Secure Enclave

**Question (Stage 4, item 2):** can a signed Synapse program keep credentials where other programs running as you can't read them (K3, S4), with class keys wrapped by a Secure Enclave key (item 6)? The plan named Keychain access groups, which need a provisioning profile; this spike first measures what a signed command-line program gets on the free Personal Team without one.

**How (Mac):** `sp3.sh` builds one Swift program, signs it with the Apple Development certificate, and:

1. stores a stand-in value in the login keychain and reads it back (the program that made an item is on its access list);
2. has another program (macOS's `security` tool) ask for it: you click Deny on the dialog, and the script records whether the value was handed over;
3. tries the data protection keychain, where access groups live (expected to need the `keychain-access-groups` entitlement and a profile);
4. makes a Secure Enclave key in memory, and one kept in the keychain, and wraps and unwraps a stand-in class key with each.

It deletes everything it stored. The stand-in value isn't a secret.

**State (2026-11-04):** written, not yet run. It needs macOS and its Swift compiler, and the first run may need a small fix. What it finds decides item 6: the login keychain's access list, or an app bundle with a profile (which the free team's Xcode can make) for access groups.

**Run it:** `spikes/sp3-keychain/sp3.sh` from the repo, on the Personal MBP.
