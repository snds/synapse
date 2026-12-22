//! Stage 0 spike: is `age` (the Rust `age` crate) workable for sealed notes? (D73)
//!
//! Writes a sealed note in model v1 §9.2 form (readable frontmatter and header, then an
//! ASCII-armored age block) to three recipients: the persona's device key, a printed recovery
//! key, and a key derived from a passkey's PRF output. Then checks:
//!   1. each identity opens it alone
//!   2. the PRF-derived identity is deterministic, and differs per persona
//!   3. the Go `age` tool opens what Rust wrote, and Rust opens what Go wrote
//!   4. the recovery command from the note works as written. Its patterns are anchored to the
//!      start of a line, because the instruction line itself mentions the markers.
//!   5. a flipped byte is rejected
//! Test keys only. Output goes to <out-dir> (default ./out, which git ignores).
//!
//! Usage: age-sealed [out-dir]

#![allow(deprecated)] // X25519 is what the spike measured (D73); age 0.13 deprecates it for post-quantum keys.

use age::secrecy::ExposeSecret;
use bech32::{Bech32, Hrp};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;

const BEGIN: &str = "-----BEGIN AGE ENCRYPTED FILE-----";
const END: &str = "-----END AGE ENCRYPTED FILE-----";

/// PRF output (32 bytes from a passkey) -> a standard age X25519 identity, per persona.
/// The PRF salt itself is fixed by D70; this is the step after it.
fn identity_from_prf(prf: &[u8; 32], persona: &str) -> age::x25519::Identity {
    let hk = Hkdf::<Sha256>::new(Some(b"sy/age-identity/v1"), prf);
    let mut scalar = [0u8; 32];
    hk.expand(format!("persona:{persona}").as_bytes(), &mut scalar).expect("32 bytes is a valid length");
    let encoded = bech32::encode::<Bech32>(Hrp::parse("age-secret-key-").unwrap(), &scalar).unwrap();
    age::x25519::Identity::from_str(&encoded.to_uppercase()).expect("a valid age identity")
}

fn seal(plaintext: &[u8], recipients: &[&age::x25519::Recipient]) -> String {
    let encryptor = age::Encryptor::with_recipients(recipients.iter().map(|r| *r as &dyn age::Recipient)).expect("recipients");
    let mut out = Vec::new();
    let armor = age::armor::ArmoredWriter::wrap_output(&mut out, age::armor::Format::AsciiArmor).unwrap();
    let mut w = encryptor.wrap_output(armor).unwrap();
    w.write_all(plaintext).unwrap();
    w.finish().and_then(|a| a.finish()).unwrap();
    String::from_utf8(out).unwrap()
}

fn open(armored: &str, identity: &dyn age::Identity) -> Result<Vec<u8>, String> {
    let d = age::Decryptor::new(age::armor::ArmoredReader::new(armored.as_bytes())).map_err(|e| e.to_string())?;
    let mut r = d.decrypt(std::iter::once(identity)).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    r.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

fn armored_block(note: &str) -> &str {
    let s = note.find(BEGIN).expect("begin marker");
    let e = note.find(END).expect("end marker") + END.len();
    &note[s..e]
}

fn sh(cmd: &str, dir: &Path) -> (bool, String) {
    let o = Command::new("sh").arg("-c").arg(cmd).current_dir(dir).output().expect("sh");
    (o.status.success(), String::from_utf8_lossy(if o.status.success() { &o.stdout } else { &o.stderr }).into_owned())
}

fn check(name: &str, ok: bool, results: &mut Vec<(String, bool)>) {
    println!("{} {name}", if ok { "ok  " } else { "FAIL" });
    results.push((name.to_owned(), ok));
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "out".into()));
    fs::create_dir_all(&out).unwrap();
    let mut results = Vec::new();

    // Keys: device (random), printed recovery (random), passkey PRF (simulated 32-byte output).
    let device = age::x25519::Identity::generate();
    let recovery = age::x25519::Identity::generate();
    let prf: [u8; 32] = Sha256::digest(b"simulated PRF output for the spike").into();
    let from_prf = identity_from_prf(&prf, "personal");

    let body = "## Health notes\n\nAllergies: none known.\nNext checkup: 2026-11-02.\nUnicode check: café 👋🏽 مرحبا\n";
    let armored = seal(body.as_bytes(), &[&device.to_public(), &recovery.to_public(), &from_prf.to_public()]);
    let note = format!(
        "---\nid: n-k2m8v4c9\ntype: note\ntitle: Health notes\nsealed:\n  persona: personal\n  reason: medical\n  format: age\n---\n\
         This note is sealed by Synapse. Open it in Synapse, or with your recovery key and any `age` tool:\n\n\
         `sed -n '/^-----BEGIN AGE/,/^-----END AGE/p' health-notes.md | age -d -i recovery-key.txt`\n\n```age\n{armored}\n```\n"
    );
    fs::write(out.join("health-notes.md"), &note).unwrap();
    fs::write(out.join("recovery-key.txt"), format!("{}\n", recovery.to_string().expose_secret())).unwrap();
    fs::write(out.join("device-key.txt"), format!("{}\n", device.to_string().expose_secret())).unwrap();
    fs::write(out.join("prf-key.txt"), format!("{}\n", from_prf.to_string().expose_secret())).unwrap();

    // 1. each identity opens it alone (from the block inside the Markdown)
    let block = armored_block(&note);
    for (name, id) in [("device key", &device), ("recovery key", &recovery), ("passkey-derived key", &from_prf)] {
        check(&format!("Rust opens the note with the {name} alone"), open(block, id).ok().as_deref() == Some(body.as_bytes()), &mut results);
    }
    let stranger = age::x25519::Identity::generate();
    check("A key it wasn't sealed to is refused", open(block, &stranger).is_err(), &mut results);

    // 2. PRF derivation
    let again = identity_from_prf(&prf, "personal");
    check("The passkey-derived key is the same every time",
          again.to_string().expose_secret() == from_prf.to_string().expose_secret(), &mut results);
    let work = identity_from_prf(&prf, "work");
    check("Each persona gets a different key from the same passkey",
          work.to_string().expose_secret() != from_prf.to_string().expose_secret(), &mut results);

    // 3. interop with the Go reference tool
    for key in ["recovery-key.txt", "device-key.txt", "prf-key.txt"] {
        let (ok, text) = sh(&format!("sed -n '/^-----BEGIN AGE/,/^-----END AGE/p' health-notes.md | age -d -i {key}"), &out);
        check(&format!("Go age opens the Rust-sealed note with {key}"), ok && text == body, &mut results);
    }
    let (ok, go_armored) = sh(&format!("printf 'from Go\\n' | age -a -r {}", recovery.to_public()), &out);
    check("Rust opens a note sealed by Go age", ok && open(&go_armored, &recovery).ok().as_deref() == Some(b"from Go\n".as_slice()), &mut results);

    // 4. the recovery command printed in the note works exactly as written
    let (ok, text) = sh("sed -n '/^-----BEGIN AGE/,/^-----END AGE/p' health-notes.md | age -d -i recovery-key.txt", &out);
    check("The recovery command in the note works as written", ok && text == body, &mut results);

    // 5. tampering
    let mut lines: Vec<String> = block.lines().map(str::to_owned).collect();
    let target = lines.len() - 2; // last body line before the END marker
    let mut chars: Vec<char> = lines[target].chars().collect();
    let i = chars.len() / 2;
    chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
    lines[target] = chars.into_iter().collect();
    check("A flipped character in the sealed body is rejected", open(&lines.join("\n"), &recovery).is_err(), &mut results);

    // sizes
    let one = seal(body.as_bytes(), &[&device.to_public()]);
    println!("sizes: body {} B, armored for 1 recipient {} B, for 3 recipients {} B", body.len(), one.len(), armored.len());
    let passed = results.iter().filter(|(_, ok)| *ok).count();
    println!("{passed}/{} checks passed", results.len());
    std::process::exit(if passed == results.len() { 0 } else { 1 });
}
