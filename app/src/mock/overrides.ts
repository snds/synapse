import type { Overrides } from "@/generated/Overrides";

/** Sample History for a plain browser: one signed override, and one unverified line. */
export const sampleOverrides: Overrides = {
  overrides: [
    {
      id: "ovr-20261029-1a2b3c",
      gate: "H25",
      items: [
        { path: "07-projects/29-unicron/2026-10-27-dsa-vs-cds-suite-comparison.md", rule: "emp-slug", count: 3 },
        { path: "07-projects/29-unicron/2026-10-27-dsa-vs-cds-suite-comparison.md", rule: "emp-path", count: 1 },
      ],
      reason: "Unicron is my personal tool and CDS will consume it; the comparison brings the two to parity. Override H25 for this file.",
      reason_masked: false,
      at: "2026-10-29T15:04:00Z",
      device: "personal-mbp",
      surface: "claude-code/claude-desktop",
      session: "b9117385",
      via: "prompt-hook",
      confirm: "code",
      mode: null,
      verified: true,
      verify_note: "ok",
      commit: { sha: "4f3ca553373220e725a198e62b6faa60bca8e568", at: "2026-10-29T08:02:09-07:00", subject: "Unicron: DSA vs CDS suite comparison", url: null },
    },
    {
      id: "ovr-20261020-9f8e7d",
      gate: "H25",
      items: [{ path: "06-context/notes/example.md", rule: "emp-url", count: 1 }],
      reason: "Keep the [employer ref] link in the notes.",
      reason_masked: true,
      at: "2026-10-20T10:12:00Z",
      device: "windows-pc",
      surface: "terminal",
      session: null,
      via: "terminal",
      confirm: "terminal",
      mode: null,
      verified: false,
      verify_note: "signature does not verify for windows-pc",
      commit: null,
    },
  ],
};
