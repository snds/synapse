// Import through the holding area in a plain browser (L6.9, SY-100 to SY-104): one sample import,
// `workspace`, in the shape SY-102 is drawn with: skills loaded every week, one not loaded in 214
// days, a folder whose kind is unclear. Connecting and promoting save sample proposals.
import type { Batch, Holding, Look, Preview, Sorted } from "../lib/holding.ts";
import type { Gate } from "../lib/adopt.ts";
import type { SavedProposal } from "../lib/engine.ts";

const lines = (route: string, ledger: string, apps: string, git: string): [string, string][] => [
  ["Route log", route],
  ["Change ledger", ledger],
  ["Agent apps", apps],
  ["Git", git],
];

const item = (path: string, kind: string, verdict: Sorted["verdict"], headline: string, l: [string, string][]): Sorted => ({
  path,
  kind,
  name: path.split("/").pop()!.replace(/\.md$/, ""),
  hash: "sha256:" + "0".repeat(64),
  verdict,
  headline,
  evidence: { loads: { recent: verdict === "live" ? 41 : 0, total: 41 }, why: [headline], lines: l },
});

const items: Sorted[] = [
  item("03-skills/figma-use", "skill", "live", "Loaded 41 times in 90 days", lines("Loaded 41 times in 90 days, last on 2026-11-14", "No verdicts", "Loaded by claude-code, cursor", "Last changed on 2026-11-02")),
  item("03-skills/session-end", "skill", "live", "Named in AGENTS.md, which agent apps read at start", lines("Loaded 63 times in 90 days, last on 2026-11-15", "Verdict holds on 2026-10-30", "Named in AGENTS.md", "Last changed on 2026-11-10")),
  item("03-skills/close-out", "skill", "live", "Changed on 2026-11-11", lines("Loaded 12 times in 90 days, last on 2026-11-12", "No verdicts", "Loaded by claude-code, cursor", "Last changed on 2026-11-11")),
  item("03-skills/legion-project", "skill", "dead", "Not loaded in 214 days", lines("Last loaded on 2026-04-16", "No verdicts", "None load it", "Last changed on 2026-04-15")),
  item("01-frameworks/02-old-method.md", "framework", "dead", "Its status says deprecated", lines("Not loaded since 2026-04-01", "No verdicts", "None load it", "Last changed on 2026-01-10")),
  item("02-shared-references/routing-map.md", "reference", "unsure", "Mixed evidence", lines("Loaded 30 times in 90 days, last on 2026-11-15", "Verdict dead on 2026-09-01", "Loaded by claude-code", "Last changed on 2026-08-02")),
  item("08-knowledge/design/tokens.md", "knowledge", "live", "Linked from 03-skills/figma-use, which is live", lines("Not loaded since 2026-04-01", "No verdicts", "None load it", "Last changed on 2026-06-02")),
  item("09-tools/check.py", "tool", "live", "Changed on 2026-10-30", lines("Not loaded since 2026-04-01", "No verdicts", "None load it", "Last changed on 2026-10-30")),
];

const batches: Batch[] = [
  {
    n: 1,
    title: "Frameworks and references",
    items: [{ item: "01-frameworks/01-core.md", name: "01-core", kind: "framework", place: "01-frameworks/01-core.md" }],
  },
  {
    n: 2,
    title: "Skills",
    items: [
      { item: "03-skills/figma-use", name: "figma-use", kind: "skill", place: "03-skills/figma-use" },
      { item: "03-skills/session-end", name: "session-end", kind: "skill", place: "03-skills/session-end" },
      { item: "03-skills/close-out", name: "close-out", kind: "skill", place: "03-skills/close-out" },
      { item: "03-skills/lead-art-director", name: "lead-art-director", kind: "skill", place: "03-skills/lead-art-director", held: "Something is already at 03-skills/lead-art-director" },
    ],
  },
  { n: 3, title: "Tools and harnesses", items: [{ item: "09-tools/check.py", name: "check", kind: "tool", place: "09-tools/check.py" }] },
  { n: 4, title: "Knowledge notes", items: [{ item: "08-knowledge/design/tokens.md", name: "tokens", kind: "knowledge", place: "08-knowledge/design/tokens.md" }] },
];

const state: { connected: boolean; promoted: string[]; chosen: Record<string, string> } = { connected: false, promoted: [], chosen: {} };

function holding(): Holding {
  const sorted = items;
  const count = (v: Sorted["verdict"]) => sorted.filter((i) => i.verdict === v).length;
  return {
    info: { id: "workspace", source: "/Users/you/Projects/Workspace", snapshot: "/Users/you/Library/Application Support/sy/holding/workspace/snapshot@ae77f59", created: "2026-11-16T14:31:00+00:00", commit: "ae77f599", deep_tokens: 190_000, deep_files: 412, chosen: state.chosen },
    sort: { dialect: "layered", items: sorted, live: count("live"), dead: count("dead"), unsure: count("unsure"), route_log_from: "2026-04-01", route_log_covers: true, history: true },
    archived: sorted.filter((i) => i.verdict === "dead").map((i) => ({ path: i.path, pin: "ae77f599", day: "2026-11-16", why: i.evidence.why })),
    layout: {
      dialect: "layered",
      files: 1412,
      accounted: 1412,
      folders: [
        { folder: "03-skills/", kind: "skill", sure: "sure", why: "362 skills, each with a SKILL.md", files: 630 },
        { folder: "08-knowledge/", kind: "knowledge", sure: "sure", why: "140 of 141 main files are notes", files: 160 },
        { folder: "01-frameworks/", kind: "framework", sure: "sure", why: "20 of 22 main files are frameworks", files: 23 },
        { folder: "09-tools/", kind: "tool", sure: "sure", why: "100 of 103 main files are tools", files: 232 },
        { folder: "07-projects/", kind: "project", sure: "sure", why: "20 project folders, each with its own baton or README", files: 1168 },
        { folder: "06-context/", kind: "context", sure: "sure", why: "All 109 main files are context files", files: 114 },
        { folder: "_archive/", kind: "archive", sure: "sure", why: "All 52 main files are archived files", files: 52 },
        state.chosen["02-shared-references/"]
          ? { folder: "02-shared-references/", kind: state.chosen["02-shared-references/"], sure: "sure", why: "You chose it", files: 89, chosen: true }
          : { folder: "02-shared-references/", sure: "unsure", why: "Mixed: 30 of 62 main files are references", files: 89 },
      ],
    },
    batches,
    connected: state.connected,
    promoted: state.promoted,
    originals_unchanged: true,
  };
}

const look: Look = {
  folder: "/Users/you/Projects/Workspace",
  files: 1412,
  folders: 214,
  bytes: 38 * 1024 * 1024,
  git: { remote: "git@github.com:snds/workspace.git", branch: "main", head: "ae77f599", dirty: false },
  apps: ["Claude Code", "Cursor"],
  contract: ["AGENTS.md", "CLAUDE.md"],
  dialect: "layered",
};

function gate(path: string, place: string): Gate {
  return {
    source: "workspace", item: path, kind: "skill", name: path.split("/").pop()!, mode: "copy", update: false, place, lands_as: "skill",
    commit: "ae77f599", hash: `sha256:${path.length.toString(16).padStart(64, "0")}`, files: [], hidden: [], comments: [], scan: [],
    tools: path.endsWith(".py") ? [{ id: "script:check.py", kind: "script", file: "check.py", name: "check.py", detail: ["python3 check.py"] }] : [],
    licence: { spdx: "NOASSERTION", class: "never" }, muted: true, blocked: [],
  };
}

function preview(p: Record<string, unknown>): Preview {
  const b = batches.find((x) => x.n === Number(p.batch)) ?? batches[0];
  const hold = (p.hold as string[] | undefined) ?? [];
  const rows = b.items.map((i) => ({ item: i.item, place: i.place, name: i.name, held: i.held ?? (hold.includes(i.item) ? "You held it back" : undefined), gate: gate(i.item, i.place) }));
  const going = rows.filter((r) => !r.held);
  return {
    batch: b,
    items: rows,
    digest: `d-${b.n}-${going.length}`,
    promoting: going.length,
    routing: going.length ? [{ folder: b.items[0].place.split("/").slice(0, -1).join("/"), lands_as: b.items[0].kind, items: going.length }] : [],
  };
}

let counter = 0;

function save(title: string, files: string[], proposals: SavedProposal[]) {
  const proposal: SavedProposal = {
    id: `9${String(++counter).padStart(2, "0")}-holding`,
    title,
    why: "Sample: import through the holding area.",
    created: new Date().toISOString(),
    state: "proposed",
    files,
    written: [],
  };
  proposals.push(proposal);
  return { proposal: { id: proposal.id, title, why: proposal.why, created: proposal.created, state: "proposed", files } };
}

/** The `holding_*` methods, as the sample answers them. */
export function holdingApi(method: string, p: Record<string, unknown>, proposals: SavedProposal[]): unknown {
  switch (method) {
    case "holding_look":
      return { ...look, folder: String(p.folder ?? look.folder) };
    case "holding_start":
      return { info: holding().info, live: 5, dead: 2, unsure: 1, items: items.length };
    case "holding_list":
      return [holding().info];
    case "holding_get":
      return holding();
    case "holding_overrule": {
      const i = items.find((x) => x.path === p.item);
      if (i) {
        i.verdict = p.verdict === "dead" ? "dead" : "live";
        i.headline = `You said it is ${i.verdict}`;
      }
      return {};
    }
    case "holding_layout":
      if (typeof p.folder === "string" && typeof p.kind === "string") state.chosen[p.folder] = p.kind;
      return holding().layout;
    case "holding_connect":
      state.connected = true;
      return save("Connect workspace as a holding area", ["sources.lock"], proposals);
    case "holding_preview":
      return preview(p);
    case "holding_promote": {
      const pv = preview(p);
      const going = pv.items.filter((r) => !r.held);
      state.promoted.push(...going.map((r) => r.item));
      return { ...save(`Promote batch ${pv.batch.n}: ${pv.batch.title} from workspace`, [...going.map((r) => r.place), "sources.lock"], proposals), promoted: going.length };
    }
    default:
      return undefined;
  }
}
