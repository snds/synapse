// Sample answers for the Coordination place (SY-60 to SY-64, L5.19) in a plain browser: the
// morning the designs draw. Three machines, one paused write, eight claims with one contested,
// one handoff ready to offer, and the 26-synapse family tree.
import type { CoordClaims } from "@/generated/CoordClaims";
import type { CoordCollision } from "@/generated/CoordCollision";
import type { CoordSessions } from "@/generated/CoordSessions";
import type { FamilyEdge } from "@/generated/FamilyEdge";
import type { FamilyNode } from "@/generated/FamilyNode";
import type { Handoff } from "@/generated/Handoff";

const T = Math.floor(Date.now() / 1000);
const M = 60;
const REPO = "/Users/sean/Projects/26-synapse/.git";
let handoff: Handoff | null = null;

const session = (id: string, surface: string, project: string, title: string, claims: number, started: number, state: string, idle = 20) => ({
  id, surface, project, title, branch: null, claims, started, control: surface === "claude-code" ? "enforced" : "advised", state, idle_s: idle, pinned: false,
});

const sessions = (): CoordSessions => ({
  machines: [
    { device: "d-voyager", name: "Voyager-2", this: true, sessions: [
      session("cc-1", "claude-code", "26-synapse", "building the tray popover", 3, T - 75 * M, "working"),
      session("cx-1", "codex", "26-synapse", "tray menu fallback", 2, T - 61 * M, "paused"),
    ] },
    { device: "d-workmbp", name: "Work MBP", this: false, sessions: [session("cu-1", "cursor", "32-warpcore", "relay client clean-up", 1, T - 168 * M, "live", 0)] },
    { device: "d-windows", name: "Windows PC", this: false, sessions: [session("cc-2", "claude-code", "29-unicron", "publish Theme Studies v0.2", 2, T - 118 * M, "live", 0)] },
  ],
  paused: [{ session: "cx-1", surface: "codex", control: "advised", path: "crates/sy-service/src/main.rs", holder: "cc-1", holder_surface: "claude-code", why: "Claude Code claimed it first.", held_s: 28 * M }],
});

const claim = (id: string, item: string, kind: string, session: string, surface: string, device: string, write: string, left: number | null, state = "held", waiting: string | null = null, project = "26-synapse") => ({
  id, item, kind, session, surface, device, write, left_s: left, state, waiting, project,
});

const claims = (): CoordClaims => {
  const a = claim("l-8", "29-unicron baton", "baton", "cc-2", "claude-code", "d-windows", "holder", 25 * M, "contested", null, "29-unicron");
  const b = claim("l-9", "29-unicron baton", "baton", "cu-1", "cursor", "d-workmbp", "holder", 25 * M, "contested", null, "29-unicron");
  return {
    rows: [
      claim("l-1", "figma-use", "skill", "cc-1", "claude-code", "d-voyager", "holder", 18 * M),
      claim("l-2", "26-synapse", "baton", "cc-1", "claude-code", "d-voyager", "holder", 18 * M),
      claim("l-3", "crates/sy-service/src/main.rs", "file", "cc-1", "claude-code", "d-voyager", "holder", 18 * M, "waiting", "codex"),
      claim("l-4", "L3 Tray popover", "plan-item", "cx-1", "codex", "d-voyager", "shared", 42 * M),
      claim("l-5", "codex/tray-fallback", "branch", "cx-1", "codex", "d-voyager", "holder", 42 * M),
      claim("l-6", "relay/**", "files", "cu-1", "cursor", "d-workmbp", "holder", 65 * M, "held", null, "32-warpcore"),
      claim("l-7", "close-out", "skill", "cc-2", "claude-code", "d-windows", "shared", 4 * M),
      a,
    ],
    contested: [{ item: "29-unicron baton", a, b, continues: "cc-2", verdict: "Claude Code on the Windows PC claimed it first." }],
  };
};

const factors = (rows: [string, string][]) => ({ factors: rows.map(([key, words]) => ({ key, value: 0, words })) });

const collision = (): CoordCollision => ({
  path: "crates/sy-service/src/main.rs",
  project: "26-synapse",
  continues: { session: "cc-1", surface: "claude-code", device: "d-voyager", control: "enforced", pinned: false, here: true,
    score: factors([["word", "no"], ["attended", "yes, 2 min ago"], ["risk", "3 lines not committed"], ["first", "yes, at 10:48"]]) },
  waits: { session: "cx-1", surface: "codex", device: "d-voyager", control: "advised", pinned: false, here: true,
    score: factors([["word", "no"], ["attended", "yes, 9 min ago"], ["risk", "1 line not committed"], ["first", "no claim"]]) },
  why: "Claude Code continues: someone is there, and it claimed the file first.",
  told: "Synapse: another session continues on files you want. Don't write them for now:\n- crates/sy-service/src/main.rs: Claude Code continues: it claimed the file first.\nYour app can't be paused, so this is a warning. A commit that touches them will be stopped. Take other work, wait, or write a handoff and stop. A person can put this session first in the app.",
  held_s: 28 * M,
});

const node = (session: string, surface: string, device: string, how: FamilyNode["member"]["how"], parent: string | null, began: number, state: string, via: string | null = null): FamilyNode => ({
  member: { session, parent, how, via, repo: REPO, surface, agent: surface, model: null, branch: null, device, began },
  state,
  began: new Date(began * 1000).toISOString(),
});

const family = () => {
  const nodes = [
    node("cc-0", "claude-code", "d-windows", "started", null, T - 17 * 3600, "ended"),
    node("cc-9", "claude-code", "d-voyager", "took-over", "cc-0", T - 3 * 3600, "ended", "baton 26-synapse"),
    node("cc-1", "claude-code", "d-voyager", "forked", "cc-9", T - 75 * M, "live", "worktree claude/tray-popover"),
    node("cx-1", "codex", "d-voyager", "forked", "cc-9", T - 61 * M, "live", "branch codex/tray-fallback"),
  ];
  const edges: FamilyEdge[] = [
    { from: "cc-0", to: "cc-9", how: "took-over", via: "26-synapse baton", handoff: "h-1", to_surface: null, pending: false },
    { from: "cc-9", to: "cc-1", how: "forked", via: "worktree claude/tray-popover", handoff: null, to_surface: null, pending: false },
    { from: "cc-9", to: "cx-1", how: "forked", via: "branch codex/tray-fallback", handoff: null, to_surface: null, pending: false },
  ];
  return {
    projects: ["26-synapse", "29-unicron", "32-warpcore"],
    nodes, edges,
    names: { "d-voyager": "Voyager-2", "d-windows": "Windows PC", "d-workmbp": "Work MBP" },
    holds: { "cc-1": ["figma-use", "the 26-synapse baton", "main.rs"], "cx-1": ["codex/tray-fallback"] },
  };
};

const offer = (p: Record<string, unknown>): Handoff => ({
  id: "h-0000000000000002", repo: REPO,
  from: { session: String(p.session), surface: "claude-code", agent: "claude", device: "d-voyager" },
  to: { surface: String(p.to_surface), session: null },
  project: "26-synapse", baton: "07-projects/26-synapse/SESSION-STATE.md",
  fields: [{ label: "Next action", value: String(p.next) }],
  leases: [{ lease: "l-2", target: "26-synapse baton", state: "kept", new_lease: null, grant: null }, { lease: "l-3", target: "main.rs", state: "kept", new_lease: null, grant: null }],
  prompt: `You are taking over 26-synapse from Claude Code.\nRead AGENTS.md, then the Live handoff in SESSION-STATE.md.\nNext: ${String(p.next)}\nYou hold the baton and main.rs. Run close-out before you stop.`,
  notice: "26-synapse passes from Claude Code to Codex. The baton and main.rs move with it.",
  told: ["cu-1", "cc-2"], seen: [], state: "offered", at: T, created: new Date().toISOString(), ended_at: null,
});

export function coordinationSample(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "coord_sessions":
      return sessions();
    case "coord_claims":
      return claims();
    case "coord_collision":
      return collision();
    case "coord_family":
      return family();
    case "coord_handoffs":
      return {
        handoffs: handoff ? [handoff] : [],
        targets: [
          { surface: "codex", device: "d-voyager", name: "Voyager-2", this: true, session: "cx-1" },
          { surface: "cursor", device: "d-workmbp", name: "Work MBP", this: false, session: null },
          { surface: "claude-code", device: "d-windows", name: "Windows PC", this: false, session: null },
        ],
      };
    case "handoff_offer":
      handoff = offer(p);
      return { handoff, proposal: { id: "014-hand-off-26-synapse" } };
    case "handoff_cancel":
      handoff = handoff && { ...handoff, state: "cancelled" };
      return handoff;
    default:
      return null;
  }
}
