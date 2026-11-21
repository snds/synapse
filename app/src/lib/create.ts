// Create (Stage 3 item 9): the wizard's form, the spec it becomes (the engine's
// `sy_plan::create::Spec`, the shape of corpus/t2/profiles.json), and what each step still needs.
// No imports here, so `npm test` runs it directly.

export type Level = "hobbyist" | "intermediate" | "advanced" | "expert";

export type SkillForm = { title: string; name: string; kind: "hub" | "spoke"; hub: string; level: Level; seniority: string; desc: string; triggers: string; /** Drafted by an agent from the person's own words (X16 fixes). */ drafted?: boolean };

export type Form = {
  name: string;
  handle: string;
  primary: string;
  agents: string[];
  /** The devices the app will be installed on: each names itself when it signs in. */
  devices: Device[];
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

/** The devices question (X16 fixes): how many, then each one's system and what it is for. */
export type Platform = "macos" | "windows" | "linux";
export type DeviceUse = "personal" | "work" | "other";
export type Device = { platform: Platform; use: DeviceUse };

export const PLATFORMS: { id: Platform; label: string }[] = [
  { id: "macos", label: "macOS" },
  { id: "windows", label: "Windows" },
  { id: "linux", label: "Linux" },
];
export const USES: { id: DeviceUse; label: string }[] = [
  { id: "personal", label: "Personal" },
  { id: "work", label: "Work" },
  { id: "other", label: "Other" },
];
export const MAX_DEVICES = 6;

/** The list grown or cut to `n` devices, keeping those already described; a new one copies the last. */
export function resize(devices: Device[], n: number): Device[] {
  const count = Math.max(1, Math.min(MAX_DEVICES, Math.round(n) || 1));
  const out = devices.slice(0, count);
  while (out.length < count) out.push({ ...(out[out.length - 1] ?? { platform: "macos", use: "personal" }) });
  return out;
}

/** The profile's `surfaces.devices`: each device as `<system>-<use>`, in an inline list. */
export function devicesValue(devices: Device[]): string {
  return `[${devices.map((d) => `${d.platform}-${d.use}`).join(", ")}]`;
}

export const STEPS = ["You", "Apps and devices", "Work and personal", "Skills", "Projects", "How you like to work", "Review and write"] as const;

export const APPS: { id: string; label: string }[] = [
  { id: "claude", label: "Claude (Code or desktop)" },
  { id: "cursor", label: "Cursor" },
  { id: "codex", label: "Codex" },
  { id: "gemini", label: "Gemini CLI" },
  { id: "copilot", label: "GitHub Copilot" },
  { id: "windsurf", label: "Windsurf" },
];

/**
 * The skills with a new draft in place of the last one: the person's own skills stay, and a drafted
 * skill whose name one of theirs already has is left out. `dropped` names drafted skills the
 * person removed, which a later draft doesn't bring back.
 */
export function withDrafted(skills: SkillForm[], drafted: { name: string; desc: string; triggers: string }[], dropped: ReadonlySet<string> = new Set()): SkillForm[] {
  const own = skills.filter((s) => !s.drafted);
  const taken = new Set(own.map((s) => s.name || slug(s.title)));
  const fresh = drafted
    .filter((d) => !taken.has(d.name) && !dropped.has(d.name))
    .map((d): SkillForm => ({ ...emptySkill(), title: d.name, name: d.name, desc: d.desc, triggers: d.triggers, drafted: true }));
  return [...own, ...fresh];
}

/** A name as a folder: lowercase letters, digits and hyphens. */
export function slug(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
}

export function emptyForm(): Form {
  return {
    name: "", handle: "", primary: "claude", agents: ["claude"], devices: [{ platform: "macos", use: "personal" }], context: "personal-solo", separation: "walled",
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
  if (f.devices.length) set["surfaces.devices"] = devicesValue(f.devices);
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
