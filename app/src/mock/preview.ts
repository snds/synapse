// Sample data for preview and write (Stage L item L6.7; SY-87, SY-88): the service's
// `start_fetch`, `start_preview` and `start_write`, shaped as sy_plan::preview answers them. The
// files are the sample plan's (mock/start.ts); every kept catalog copy adds its folder. One item,
// json-canvas, fails to fetch, so the screen's fallback shows.
import type { Fetched } from "@/generated/Fetched";
import type { ItemKey } from "@/generated/ItemKey";
import type { Placement } from "@/generated/Placement";
import type { Preview } from "@/generated/Preview";
import type { PreviewRow } from "@/generated/PreviewRow";
import type { SkillFit } from "@/generated/SkillFit";
import { startApi } from "@/mock/start";
import { rememberWorkspace } from "@/mock/settings";

type Plan = { files: { path: string; purpose: string | null; bytes: number }[]; placements: Placement[] };

const FAILS = "json-canvas";
const LOCATION: Record<string, string> = {
  "anthropics-skills": "anthropics/skills",
  "anthropics-knowledge-work-plugins": "anthropics/knowledge-work-plugins",
  "pbakaus-impeccable": "pbakaus/impeccable",
  "obsidianmd-obsidian-skills": "obsidianmd/obsidian-skills",
  "modelcontextprotocol-servers": "modelcontextprotocol/servers",
  "glips-figma-context-mcp": "GLips/Figma-Context-MCP",
  "microsoft-playwright-mcp": "microsoft/playwright-mcp",
};

/** Every placement the sample knows, from the designer's plan. */
const all = (): Placement[] => (startApi("start_plan", { start: "designer", name: "Ada" }) as Plan).placements;
const find = (k: ItemKey): Placement | undefined => all().find((p) => p.source === k.source && p.path === k.path);

/** As the engine orders a group: the contract, then the person's files, then the hidden ones. */
const rank = (p: string): number => (p === "AGENTS.md" ? 0 : p.startsWith("04-preferences/skills/") ? 1 : p.startsWith(".") ? 3 : 2);

const fitted = new Map<string, SkillFit[]>();
const FITS = [
  ["Work at an expert's level: skip the basics.", "Use design terms, not developer ones."],
  ["Lead with the answer, then the trade-offs."],
];

const CHECKS = ["done-gate", "close-out", "plan-ahead", "self-improve"];
function groupOf(path: string): [string, string] {
  const m = /^03-skills\/([^/]+)\//.exec(path);
  if (m) return [CHECKS.includes(m[1]) ? "connectors" : "skills", `03-skills/${m[1]}/`];
  if (path.startsWith("03-skills/") || path.startsWith("04-preferences/skills/")) return ["skills", path];
  if (["sources.lock", "06-context/change-ledger.jsonl", "workspace.json", ".gitignore"].includes(path)) return ["connectors", path];
  return ["contract", path];
}

function preview(spec: { defaults?: string[]; name?: string }, keep: ItemKey[], fits: SkillFit[] = []): Preview {
  const persona = (spec.defaults ?? []).includes("design-tokens") ? "designer" : "blank";
  const plan = startApi("start_plan", { start: persona, name: spec.name ?? "You" }) as Plan;
  const rows = new Map<string, PreviewRow & { group: string }>();
  const add = (path: string, origin: string, from: string, bytes: number, extra: Partial<PreviewRow> = {}) => {
    const [group, at] = groupOf(path);
    const r = rows.get(at) ?? { group, path: at, origin, from, files: [], bytes: 0, lead: path, text: "", tokens: 0, ...extra };
    r.files.push(path);
    r.bytes += bytes;
    if (path.endsWith("/SKILL.md") || r.files.length === 1) {
      r.lead = path;
      r.tokens = Math.round(bytes / 4);
      r.text = origin === "catalog" ? `---\nname: ${at.split("/")[1]}\ndescription: A skill from ${from}.\nlicense: ${extra.licence}\n---\n\n# ${at.split("/")[1]}\n` : `# ${path}\n\n(${from})\n`;
    }
    rows.set(at, r);
  };
  for (const f of plan.files) {
    const purpose = f.purpose ?? "";
    const origin = purpose.startsWith("a starter default") ? "default" : "yours";
    const from = origin === "default" ? `Synapse default: ${purpose.replace("a starter default: ", "")}` : purpose.charAt(0).toUpperCase() + purpose.slice(1);
    add(f.path, origin, from, f.bytes);
  }
  const fallbacks: Preview["fallbacks"] = [];
  const kept = keep.map(find).filter((p): p is Placement => !!p);
  for (const p of kept) {
    const from = LOCATION[p.source] ?? p.source;
    if (p.mode === "copy" && p.name !== FAILS && p.place) {
      const extra = { licence: p.licence, key: { source: p.source, path: p.path }, commit: p.commit };
      add(`${p.place}/SKILL.md`, "catalog", from, 1800, extra);
      add(`${p.place}/reference.md`, "catalog", from, 900, extra);
    } else {
      if (p.mode === "copy") fallbacks.push({ key: { source: p.source, path: p.path }, name: p.name, why: `couldn't fetch ${from} at ${p.commit.slice(0, 7)}: the network is off` });
      rows.set(`~${p.name}`, { group: "connectors", path: p.name, origin: "link", from, licence: p.licence, key: { source: p.source, path: p.path }, commit: p.commit, files: [], bytes: 0, lead: "", text: "", tokens: 0 });
    }
  }
  for (const f of fits) {
    if (!kept.some((p) => p.mode === "copy" && p.name === f.skill && p.name !== FAILS)) continue;
    const text = `# How I use ${f.skill}\n\n${f.changes.map((c) => `- ${c}`).join("\n")}\n`;
    const at = `04-preferences/skills/${f.skill}.md`;
    add(at, "yours", "How a skill fits you", text.length);
    rows.get(at)!.text = text;
  }
  if (kept.length) add("sources.lock", "yours", "Where the catalog items came from", 400);
  const groups = ["contract", "skills", "connectors"]
    .map((id) => {
      const rs = [...rows.values()].filter((r) => r.group === id).sort((a, b) => rank(a.path) - rank(b.path) || a.path.localeCompare(b.path)).map(({ group: _g, ...r }) => r);
      return { id, files: rs.reduce((n, r) => n + r.files.length, 0), rows: rs };
    })
    .filter((g) => g.rows.length > 0);
  return { groups, files: groups.reduce((n, g) => n + g.files, 0), fallbacks };
}

/** The sample's answer to a preview method, or undefined for any other method. */
export function previewApi(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "start_fetch": {
      const k = p.item as ItemKey;
      const x = find(k);
      if (!x) throw new Error(`${k.source}/${k.path} isn't in the starter catalog`);
      const r: Fetched = x.mode !== "copy" ? { key: k, name: x.name, state: "linked", files: 0 }
        : x.name === FAILS ? { key: k, name: x.name, state: "failed", files: 0, why: "couldn't fetch: the network is off" }
        : { key: k, name: x.name, state: "copied", files: 2 };
      return r;
    }
    case "start_preview":
      return { ...preview((p.spec ?? {}) as { defaults?: string[] }, (p.keep ?? []) as ItemKey[], (p.fits ?? []) as SkillFit[]), errors: [] };
    case "start_write": {
      const dest = String(p.dest ?? "");
      if (!/^\//.test(dest)) throw new Error("pick a full path for the new workspace");
      const shown = preview((p.spec ?? {}) as { defaults?: string[] }, (p.keep ?? []) as ItemKey[], (p.fits ?? []) as SkillFit[]);
      rememberWorkspace(dest);
      return { dest, files: shown.files, errors: [], git: p.git === false ? null : { commit: "3f9c2e1b7d0a4e6f8c2b1a9d7e5f3c1b0a2d4e6f" }, fallbacks: shown.fallbacks };
    }
    // How the first copied skills fit the person (D291): done at once in the sample.
    case "skills_fit": {
      const copies = ((p.keep ?? []) as ItemKey[]).map(find).filter((x): x is Placement => !!x && x.mode === "copy" && x.name !== FAILS);
      if (!copies.length) return { run: null };
      const id = `fit-${fitted.size + 1}`;
      fitted.set(id, copies.slice(0, 2).map((x, i) => ({ skill: x.name, changes: FITS[i] })));
      const now = new Date().toISOString();
      return { run: { id, account: "claude-code@usual", kind: "claude-code", scope: { item: null, label: "how your skills fit you" }, state: "done", started: now, ended: now, events: [], answer: null } };
    }
    case "skills_fitted":
      return { fits: fitted.get(String(p.run)) ?? [] };
    default:
      return undefined;
  }
}
