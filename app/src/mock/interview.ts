// Sample data for the interview (Stage L item L6.2; SY-82, SY-84): the script's questions, and the
// service's `interview_plan` as the engine answered it on 2026-11-16 for J1's designer
// (sy_plan::interview). In a plain browser the steps go in order with no follow-ups, the timing is
// the script's, and `interview_ask` has no agent, so the screen shows the script's own words.

const questions = [
 {
  "id": "use",
  "topic": "What you use agents for",
  "ask": "What do you mostly use agents for? A few words is fine."
 },
 {
  "id": "apps",
  "topic": "Your agent apps",
  "ask": "Which agent apps do you use: Claude, ChatGPT, Cursor, Codex, or something else?"
 },
 {
  "id": "ship",
  "topic": "The work you ship",
  "ask": "What is your role, and what do you hand over at the end: code, designs, documents, decisions?"
 },
 {
  "id": "filing",
  "topic": "How you file things",
  "ask": "How do you like to file things? By project, by topic, or one inbox you sort later?"
 },
 {
  "id": "remember",
  "topic": "What agents should remember",
  "ask": "What should agents always remember about you? Your tone, how you decide, what you care about."
 },
 {
  "id": "never",
  "topic": "What they must never do",
  "ask": "What must agents never do without asking you first?"
 },
 {
  "id": "research",
  "topic": "Research my public work",
  "ask": "Want me to look at your public work? Paste links to your site, portfolio or code, or say skip."
 }
];

const plan = {"closest": {"id": "designer", "name": "Designer or design lead"}, "complete": true, "errors": [], "files": [{"bytes": 2631, "path": ".agents/context-pack.md", "purpose": "the paste pack"}, {"bytes": 224, "path": ".cursor/rules/00-workspace.mdc", "purpose": "an agent app's pointer"}, {"bytes": 167, "path": ".github/copilot-instructions.md", "purpose": "an agent app's pointer"}, {"bytes": 157, "path": ".gitignore", "purpose": "what git leaves out"}, {"bytes": 161, "path": ".windsurf/rules/00-workspace.md", "purpose": "an agent app's pointer"}, {"bytes": 634, "path": "00-bootstrap/templates/decision.md", "purpose": "a starter default: The decision log"}, {"bytes": 1561, "path": "01-frameworks/learning-routing.md", "purpose": "a starter default: Where learnings go"}, {"bytes": 1360, "path": "01-frameworks/skill-authoring.md", "purpose": "the skill rule"}, {"bytes": 1996, "path": "03-skills/_INDEX.md", "purpose": "the skills index"}, {"bytes": 881, "path": "03-skills/close-out/SKILL.md", "purpose": "a skill"}, {"bytes": 2296, "path": "03-skills/design-tokens/SKILL.md", "purpose": "a starter default: Design tokens and the component checklist"}, {"bytes": 1484, "path": "03-skills/done-gate/SKILL.md", "purpose": "a starter default: Done means checked"}, {"bytes": 741, "path": "03-skills/plan-ahead/SKILL.md", "purpose": "a skill"}, {"bytes": 2207, "path": "03-skills/self-improve/SKILL.md", "purpose": "a skill"}, {"bytes": 1510, "path": "03-skills/session-end/SKILL.md", "purpose": "a starter default: Session end"}, {"bytes": 980, "path": "03-skills/session-start/SKILL.md", "purpose": "a starter default: Session start"}, {"bytes": 1679, "path": "03-skills/side-effects-safety/SKILL.md", "purpose": "a starter default: Ask before send, pay or delete"}, {"bytes": 3769, "path": "03-skills/skills.registry.json", "purpose": "the skills registry, generated"}, {"bytes": 290, "path": "04-preferences/user-preferences.md", "purpose": "preferences"}, {"bytes": 353, "path": "06-context/CRITICAL_FACTS.md", "purpose": "the hot facts"}, {"bytes": 0, "path": "06-context/change-ledger.jsonl", "purpose": "a starter default: The change ledger"}, {"bytes": 971, "path": "06-context/conventions.md", "purpose": "conventions"}, {"bytes": 115, "path": "06-context/decisions/README.md", "purpose": "the decisions home"}, {"bytes": 700, "path": "06-context/decisions/log.md", "purpose": "a starter default: The decision log"}, {"bytes": 504, "path": "06-context/inbox/README.md", "purpose": "a starter default: Where learnings go"}, {"bytes": 75, "path": "06-context/memory/MEMORY.md", "purpose": "the memory index"}, {"bytes": 699, "path": "06-context/profile.yaml", "purpose": "the profile"}, {"bytes": 84, "path": "06-context/project-context.md", "purpose": "the project list"}, {"bytes": 123, "path": "06-context/session-log.md", "purpose": "the session log"}, {"bytes": 130, "path": "08-knowledge/_INDEX.md", "purpose": "the knowledge index"}, {"bytes": 3291, "path": "AGENTS.md", "purpose": "a starter default: The starter contract"}, {"bytes": 159, "path": "CLAUDE.md", "purpose": "an agent app's pointer"}, {"bytes": 159, "path": "GEMINI.md", "purpose": "an agent app's pointer"}, {"bytes": 560, "path": "README.md", "purpose": "the front page"}, {"bytes": 74, "path": "llms.txt", "purpose": "the machine entry"}, {"bytes": 11682, "path": "workspace.json", "purpose": "the workspace's model and layout"}], "named": true, "placements": [{"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "skill-creator", "path": "skills/skill-creator", "place": "03-skills/skill-creator", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "docx", "path": "skills/docx", "place": "03-skills/docx", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "pdf", "path": "skills/pdf", "place": "03-skills/pdf", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "pptx", "path": "skills/pptx", "place": "03-skills/pptx", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "xlsx", "path": "skills/xlsx", "place": "03-skills/xlsx", "source": "anthropics-skills"}, {"base": true, "commit": "e1dc4b18dbb948921da37f3d4224a628730b43b0", "kind": "mcp-server", "licence": "MIT", "mode": "link", "name": "fetch", "path": "src/fetch", "place": null, "source": "modelcontextprotocol-servers"}, {"base": false, "commit": "d41d9860b0094dcb68030657da63461212835aaa", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "impeccable", "path": "plugin/skills/impeccable", "place": "03-skills/impeccable", "source": "pbakaus-impeccable"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "design-critique", "path": "design/skills/design-critique", "place": "03-skills/design-critique", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "design-system", "path": "design/skills/design-system", "place": "03-skills/design-system", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "design-handoff", "path": "design/skills/design-handoff", "place": "03-skills/design-handoff", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "accessibility-review", "path": "design/skills/accessibility-review", "place": "03-skills/accessibility-review", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "ux-copy", "path": "design/skills/ux-copy", "place": "03-skills/ux-copy", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "user-research", "path": "design/skills/user-research", "place": "03-skills/user-research", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "research-synthesis", "path": "design/skills/research-synthesis", "place": "03-skills/research-synthesis", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "frontend-design", "path": "skills/frontend-design", "place": "03-skills/frontend-design", "source": "anthropics-skills"}, {"base": false, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "canvas-design", "path": "skills/canvas-design", "place": "03-skills/canvas-design", "source": "anthropics-skills"}, {"base": false, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "theme-factory", "path": "skills/theme-factory", "place": "03-skills/theme-factory", "source": "anthropics-skills"}, {"base": false, "commit": "caf3e98cd22d810db164f26c9a442f0a280daa43", "kind": "skill", "licence": "MIT", "mode": "copy", "name": "json-canvas", "path": "plugins/obsidian/skills/json-canvas", "place": "03-skills/json-canvas", "source": "obsidianmd-obsidian-skills"}, {"base": false, "commit": "c083d65c7e002923e7cb98f4e3bdafb105e90f6d", "kind": "mcp-server", "licence": "MIT", "mode": "link", "name": "Figma (community)", "path": "server.json", "place": null, "source": "glips-figma-context-mcp"}, {"base": false, "commit": "a62ea28698af6d9bc89438bcec50c63377cef957", "kind": "mcp-server", "licence": "Apache-2.0", "mode": "link", "name": "Playwright", "path": "server.json", "place": null, "source": "microsoft-playwright-mcp"}], "rows": [{"from": "Send email", "gives": "AGENTS.md: who you are, your tone, what you never allow; ask before send, pay or delete; a review step before work lands", "part": "contract", "question": "never"}, {"from": "Design system work in Figma", "gives": "impeccable's critique loop", "part": "method", "question": "use"}, {"from": "Design system work in Figma", "gives": "16: impeccable, design-critique, design-system, design-handoff\u2026; plus a decision log", "part": "skills", "question": "use"}, {"from": "By project", "gives": "A folder per project, each with a handoff file", "part": "filing", "question": "filing"}, {"from": "Claude Code and Cursor", "gives": "Figma (community), Playwright, fetch", "part": "connectors", "question": "apps"}, {"from": "Design lead", "gives": "An accessibility review before done", "part": "checks", "question": "ship"}, {"from": "Research my public work", "gives": "1 link to research, each result kept only with your OK", "part": "about", "question": "research"}], "runner_up": {"id": "developer", "name": "Solo developer"}, "session_tokens": 1259, "size": {"added_defaults": ["decision-log", "side-effects-safety"], "base_skills": 5, "licensed": true, "skills": 16, "sources": 7}, "spec": {"defaults": ["starter-contract", "done-gate", "learning-routing", "change-ledger", "session-start", "session-end", "contract-section", "design-tokens", "decision-log", "side-effects-safety"], "handle": "ada", "id": "ada-tailored", "knowledge": [], "name": "Ada Lovelace", "projects": [], "set": {"contexts.public.links": "[https://example.com/work]", "contexts.work.role": "Design lead", "contexts.work.summary": "Design system work in Figma, some coding, and lots of planning notes. Design system work takes most of it.", "preferences.banned": "[Send email, Delete files, Push to main without asking]", "preferences.filing": "by-project", "preferences.git": "Never push to a default branch; work on a branch and open a pull request.", "preferences.remember": "Plain and direct. Say why you made a decision.", "preferences.review": "Changes go to someone else for review before they land.", "preferences.tone": "Plain and direct, the answer first and nothing padded.", "surfaces.agents": "[claude, cursor]", "surfaces.primary": "claude"}, "skills": []}};

const SECONDS_PER_STEP = 40;

function step(replies: { question: string; follow_up?: boolean; text: string }[]) {
  const answered = new Set(replies.filter((r) => !r.follow_up).map((r) => r.question));
  const at = questions.findIndex((q) => !answered.has(q.id));
  const total = questions.length;
  const skip = (t: string) => /^(skip|pass|no|none)?$/i.test(t.trim());
  const topics = questions.map((q, n) => {
    const r = replies.find((x) => x.question === q.id && !x.follow_up);
    return { id: q.id, topic: q.topic, state: n === at ? "current" : r ? (skip(r.text) ? "skipped" : "done") : "next" };
  });
  const progress = {
    current: at < 0 ? total : at + 1, total, answered: answered.size, follow_ups: 0, topics,
    used_seconds: replies.length * SECONDS_PER_STEP, left_seconds: (total - answered.size) * SECONDS_PER_STEP, budget_seconds: 900,
  };
  if (at < 0) return { kind: "done", question: null, follow_up: false, text: "", progress, suggest: null, suggested: { by: "keywords", items: [] } };
  return { kind: "ask", question: questions[at].id, follow_up: false, text: questions[at].ask, progress, suggest: null, suggested: { by: "keywords", items: [] } };
}

const drafts = new Map<string, Record<string, string>>();

/** What a small model might draft: one skill per kind of work or interest the words name. */
function sampleSkills(about: Record<string, string>) {
  const words = `${about.role ?? ""} ${about.summary ?? ""} ${about.interests ?? ""}`.toLowerCase();
  const all = [
    { when: /design|figma|ui|ux/, name: "design-systems", desc: "Keeps tokens, components and their docs consistent.", triggers: "design tokens, component audit, figma library" },
    { when: /research|study|interview/, name: "research-synthesis", desc: "Turns notes and interviews into themes and findings.", triggers: "synthesize research, affinity map" },
    { when: /code|engineer|develop|software/, name: "code-review", desc: "Reviews a change for bugs and missing tests.", triggers: "review this pr, code review" },
    { when: /writ|blog|newsletter/, name: "editing", desc: "Edits drafts for clarity and voice.", triggers: "edit this draft, tighten this" },
    { when: /plan|product|roadmap/, name: "planning", desc: "Breaks goals into milestones and next steps.", triggers: "plan this, next steps" },
    { when: /bak|cook|garden|music|game|photo/, name: "hobby-projects", desc: "Keeps notes and plans for your hobbies.", triggers: "hobby plan, project notes" },
  ];
  return all.filter((x) => x.when.test(words)).slice(0, 5).map(({ name, desc, triggers }) => ({ name, kind: "hub", level: "intermediate", desc, triggers }));
}

/** The sample's answer to an interview method, or undefined for any other method. */
export function interviewApi(method: string, p: Record<string, unknown>): unknown {
  const replies = Array.isArray(p.replies) ? (p.replies as { question: string; follow_up?: boolean; text: string }[]) : [];
  switch (method) {
    case "interview_next":
      return step(replies);
    case "interview_ask":
      throw new Error("No agent app is connected in the sample.");
    // The first skills from what the person said (X16 fixes): drafted at once from their words.
    case "skills_draft": {
      const id = `draft-${drafts.size + 1}`;
      drafts.set(id, (p.about ?? {}) as Record<string, string>);
      const now = new Date().toISOString();
      return { run: { id, account: "claude-code@usual", kind: "claude-code", scope: { item: null, label: "your first skills" }, state: "done", started: now, ended: now, events: [], answer: null } };
    }
    case "skills_drafted": {
      const about = drafts.get(String(p.run));
      if (!about) throw new Error(`run ${String(p.run)} isn't a skills draft this service started`);
      return { skills: sampleSkills(about) };
    }
    case "interview_plan": {
      const out = structuredClone(plan);
      const name = typeof p.name === "string" && p.name.trim() ? p.name.trim() : "";
      out.named = !!name;
      if (name) out.spec.name = name;
      out.complete = step(replies).kind === "done";
      return out;
    }
    default:
      return undefined;
  }
}
