// The clean-up scan's sample (Stage L item L6.10, SY-53): eleven items safe to remove in three
// groups, one held back, two skills to combine, a move and a broken link, and two unsure items from the import.
// `cleanup:none` is a scan that found nothing.
import type { CleanupFinding } from "@/generated/CleanupFinding";
import type { CleanupScan } from "@/generated/CleanupScan";
import type { Patch } from "@/mock/cases";

const kb = (n: number) => n * 1024;

function f(group: string, rule: string, path: string, detail: string, bytes: number, extra: Partial<CleanupFinding> = {}): CleanupFinding {
  const skill = path.endsWith("/SKILL.md");
  return {
    id: `${group}:${skill ? path.slice(0, -"/SKILL.md".length) : path}`,
    rule,
    group,
    path,
    name: skill ? path.split("/").slice(-2)[0] : path.split("/").pop()!,
    kind: skill ? "skill" : "knowledge",
    detail,
    bytes,
    start_tokens: skill ? 380 : 0,
    remedy: { kind: "archive" },
    safe: true,
    kept: false,
    ...extra,
  };
}

const findings: CleanupFinding[] = [
  f("orphan", "cleanup.orphan", "03-skills/fw-dojo/SKILL.md", "Last loaded 12 Jun", kb(10)),
  f("orphan", "cleanup.orphan", "03-skills/fw-lightning/SKILL.md", "Last loaded 30 Jun", kb(9)),
  f("orphan", "cleanup.orphan", "03-skills/adapter-unreal/SKILL.md", "Never loaded", kb(11)),
  f("orphan", "cleanup.orphan", "03-skills/browser-fork-maintenance/SKILL.md", "Last loaded 2 Aug", kb(8)),
  f("orphan", "cleanup.orphan", "03-skills/fw-bootstrap/SKILL.md", "Last loaded 19 Aug", kb(10)),
  f("orphan", "cleanup.orphan", "06-context/memory/decisions-2025.md", "Never loaded", kb(14), { safe: false, held: "2 batons still link to it" }),
  f("stale", "cleanup.stale", "08-knowledge/figma/variables-2025.md", "Superseded by variables", kb(30), { remedy: { kind: "archive", superseded_by: "[[08-knowledge/figma/variables]]" } }),
  f("stale", "cleanup.stale", "08-knowledge/design/tokens-v1.md", "Superseded by tokens", kb(22)),
  f("stale", "cleanup.stale", "02-shared-references/old-playbook.md", "Valid until 1 Sep", kb(26)),
  f("stale", "cleanup.stale", "08-knowledge/legion/notes.md", "Its status says deprecated", kb(18)),
  f("copy", "cleanup.duplicate", "08-knowledge/design/tokens-copy.md", "Same as 08-knowledge/design/tokens.md", kb(16)),
  f("copy", "cleanup.duplicate", "05-artifacts/brief (1).md", "Same as 05-artifacts/brief.md", kb(15)),
  f("alike", "cleanup.duplicate", "03-skills/release-notes/SKILL.md", "Does the same job as 03-skills/changelog-writer", kb(13), {
    safe: false, start_tokens: 0,
    remedy: {
      kind: "combine",
      with: ["03-skills/changelog-writer"],
      overlap: {
        id: "ov-release-notes-5e6f7a8b", kind: "duplicate", state: "open", signals: [], found: "2026-11-17T07:02:00",
        members: ["release-notes", "changelog-writer"].map((name) => ({ item: { source: "workspace", path: `03-skills/${name}`, kind: "skill", name } })),
        recommendation: { outcome: "combine", reason: "Both write what changed in a release." },
      },
    },
  }),
  f("misplaced", "cleanup.misplaced", "08-knowledge/stray/SKILL.md", "Belongs in 03-skills", kb(3), { safe: false, start_tokens: 0, remedy: { kind: "move", to: "03-skills/stray" } }),
  f("broken-link", "cleanup.broken-link", "08-knowledge/design/colour.md", "[[palette]] could point to 08-knowledge/design/palette", 0, {
    id: "broken-link:08-knowledge/design/colour.md#palette", kind: "link", safe: false, remedy: { kind: "relink", link: "palette", to: "08-knowledge/design/palette" },
  }),
];

const groups = [
  { key: "orphan", rule: "cleanup.orphan", title: "Items nothing uses", reason: "No links, not loaded in 90 days" },
  { key: "stale", rule: "cleanup.stale", title: "Items past their date", reason: "Expired, replaced or deprecated" },
  { key: "copy", rule: "cleanup.duplicate", title: "Exact copies", reason: "The same file lives elsewhere" },
  { key: "alike", rule: "cleanup.duplicate", title: "Items that do the same job", reason: "Combine them into one" },
  { key: "misplaced", rule: "cleanup.misplaced", title: "Items in the wrong folder", reason: "The layout map puts them elsewhere" },
  { key: "broken-link", rule: "cleanup.broken-link", title: "Broken links", reason: "The target isn't there" },
];

/** What the sample has archived or kept so far, for the page's life. */
const state = { archived: new Set<string>(), kept: new Set<string>() };

function scan(none: boolean): CleanupScan {
  const live = none ? [] : findings
    .filter((x) => !state.archived.has(x.id))
    .map((x) => {
      const kept = state.kept.has(x.path);
      return { ...x, kept, safe: x.safe && !kept };
    });
  const safe = live.filter((x) => x.safe);
  return {
    finished: "2026-11-17T07:02:00",
    files: 1284,
    groups: groups
      .map((g) => {
        const mine = live.filter((x) => x.group === g.key);
        return { ...g, count: mine.length, bytes: mine.reduce((n, x) => n + x.bytes, 0), archives: mine.every((x) => x.remedy.kind === "archive") };
      })
      .filter((g) => g.count > 0),
    findings: live,
    safe: safe.length,
    bytes: safe.reduce((n, x) => n + x.bytes, 0),
    tokens: safe.reduce((n, x) => n + x.start_tokens, 0),
    route_log: true,
    notes: [],
  };
}

let counter = 0;

export const patch: Patch = (method, p, answer, sampleCase) => {
  switch (method) {
    case "cleanup_scan":
      return {
        scan: scan(sampleCase === "cleanup:none"),
        archive: "_archive",
        holding: sampleCase === "cleanup:none" ? undefined : {
          id: "h-sample",
          unsure: 2,
          settle: [
            { path: "08-knowledge/old/2025-notes.md", verdict: "dead", rule: "cleanup.orphan", why: "Unchanged since 10 Jan" },
            { path: "03-skills/old-helper", verdict: "dead", rule: "cleanup.duplicate", why: "Same as 03-skills/helper" },
          ],
        },
      };
    case "cleanup_archive": {
      const ids = (p.ids as string[] | undefined) ?? [];
      ids.forEach((id) => state.archived.add(id));
      const id = `9${String(++counter).padStart(2, "0")}-cleanup`;
      return { archived: ids.length, proposal: { id, title: `Archive ${ids.length} items from the clean-up scan`, why: "Sample.", created: new Date().toISOString(), state: "proposed", files: [] } };
    }
    case "cleanup_propose": {
      const id = `9${String(++counter).padStart(2, "0")}-cleanup`;
      const x = findings.find((y) => y.id === p.id);
      return { proposal: { id, title: x ? `Clean up ${x.name}` : "Clean up", why: "Sample.", created: new Date().toISOString(), state: "proposed", files: x ? [x.path] : [] } };
    }
    case "cleanup_keep": {
      const path = String(p.path);
      if (p.keep === false) state.kept.delete(path);
      else state.kept.add(path);
      return { kept: [...state.kept] };
    }
    default:
      return answer;
  }
};
