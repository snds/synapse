// Create (Stage 3 item 9): the wizard's form, the spec it becomes (the engine's
// `sy_plan::create::Spec`, the shape of corpus/t2/profiles.json), and what each step still needs.
// No imports here, so `npm test` runs it directly.

export type Level = "hobbyist" | "intermediate" | "advanced" | "expert";

export type SkillForm = { title: string; name: string; kind: "hub" | "spoke"; hub: string; level: Level; seniority: string; desc: string; triggers: string };

export type Form = {
  name: string;
  handle: string;
  primary: string;
  agents: string[];
  machines: string;
  context: "personal-solo" | "work";
  separation: "walled" | "blended";
  role: string;
  summary: string;
  interests: string;
  skills: SkillForm[];
  projects: string;
  tone: string;
  audience: string;
  banned: string;
};

export type Spec = {
  id: string;
  name: string;
  handle: string;
  set: Record<string, string>;
  skills: { name: string; kind: "hub" | "spoke"; hub?: string; level: Level; seniority?: string; desc: string; triggers: string }[];
  projects: string[];
  knowledge: { path: string; title: string; triggers: string; body: string }[];
  /** Starter defaults to place, by id (L6.5): a starter persona's, from the engine's `start_plan` (L6.6). */
  defaults?: string[];
};

export const STEPS = ["You", "Apps and devices", "Work and personal", "Skills", "Projects", "How you like to work", "Review and write"] as const;

export const APPS: { id: string; label: string }[] = [
  { id: "claude", label: "Claude (Code or desktop)" },
  { id: "cursor", label: "Cursor" },
  { id: "codex", label: "Codex" },
  { id: "gemini", label: "Gemini CLI" },
  { id: "copilot", label: "GitHub Copilot" },
  { id: "windsurf", label: "Windsurf" },
];

/** A name as a folder: lowercase letters, digits and hyphens. */
export function slug(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
}

export function emptyForm(): Form {
  return {
    name: "", handle: "", primary: "claude", agents: ["claude"], machines: "laptop", context: "personal-solo", separation: "walled",
    role: "", summary: "", interests: "", skills: [], projects: "", tone: "", audience: "", banned: "",
  };
}

export function emptySkill(hub?: string): SkillForm {
  return { title: "", name: "", kind: hub ? "spoke" : "hub", hub: hub ?? "", level: "intermediate", seniority: "", desc: "", triggers: "" };
}

const list = (s: string) => s.split(/[,\n]/).map((x) => x.trim()).filter(Boolean);
const inline = (xs: string[]) => `[${xs.join(", ")}]`;

/** The spec the engine builds from: only what was filled in. */
export function toSpec(f: Form): Spec {
  const set: Record<string, string> = { context: f.context, "lifecycle.separation": f.separation, "surfaces.primary": f.primary };
  if (f.agents.length) set["surfaces.agents"] = inline(f.agents);
  if (list(f.machines).length) set["surfaces.machines"] = inline(list(f.machines));
  if (f.role.trim()) set["contexts.work.role"] = f.role.trim();
  if (f.summary.trim()) set["contexts.work.summary"] = f.summary.trim();
  if (list(f.interests).length) set["contexts.personal.interests"] = inline(list(f.interests).map(slug));
  if (f.tone.trim()) set["preferences.tone"] = f.tone.trim();
  if (f.audience.trim()) set["preferences.audience"] = f.audience.trim();
  if (list(f.banned).length) set["preferences.banned"] = inline(list(f.banned));
  const handle = f.handle.trim() || slug(f.name.split(/\s+/)[0] ?? "") || "me";
  return {
    id: slug(f.name) || "workspace",
    name: f.name.trim(),
    handle,
    set,
    skills: f.skills.map((s) => ({
      name: s.name || slug(s.title),
      kind: s.kind,
      ...(s.kind === "spoke" && s.hub ? { hub: s.hub } : {}),
      level: s.level,
      ...(s.seniority.trim() ? { seniority: s.seniority.trim() } : {}),
      desc: s.desc.trim(),
      triggers: list(s.triggers).join(", "),
    })),
    projects: list(f.projects).map(slug).filter(Boolean),
    knowledge: [],
  };
}

const PATTERNS = new Set(["session-start", "session-end", "close-out", "plan-ahead"]);

/** What a step still needs before Next, or nothing. */
export function problems(f: Form, step: number): string[] {
  const out: string[] = [];
  if (step === 0 && !f.name.trim()) out.push("Your name");
  if (step === 1 && f.agents.length === 0) out.push("At least one app");
  if (step === 3) {
    const names = new Set<string>();
    f.skills.forEach((s, i) => {
      const n = s.name || slug(s.title);
      const where = `Skill ${i + 1}`;
      if (!n) out.push(`${where}: a name`);
      if (n && names.has(n)) out.push(`${where}: another skill is already called ${n}`);
      if (n && PATTERNS.has(n)) out.push(`${where}: ${n} is one of the skills every workspace already has`);
      names.add(n);
      if (!s.desc.trim()) out.push(`${where}: what it does`);
      if (list(s.triggers).length === 0) out.push(`${where}: at least one phrase that should load it`);
      if (s.kind === "spoke" && !f.skills.some((h) => h.kind === "hub" && (h.name || slug(h.title)) === s.hub)) out.push(`${where}: the hub it belongs to`);
    });
  }
  return out;
}
