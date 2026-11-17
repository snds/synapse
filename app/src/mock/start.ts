// Sample data for starting a workspace (Stage L item L6.6; SY-80, SY-85, SY-86): the service's
// `start_options` and `start_plan` as the engine answered them on 2026-11-16 (sy_plan::start, from
// the catalog this build carries). A persona other than the designer answers with the designer's
// files and catalog items, under its own id.

const options = {
 "base": {
  "connectors": [
   "fetch"
  ],
  "defaults": [
   "starter-contract",
   "done-gate",
   "learning-routing",
   "change-ledger",
   "session-start",
   "session-end",
   "contract-section"
  ],
  "skills": [
   "skill-creator",
   "docx",
   "pdf",
   "pptx",
   "xlsx"
  ]
 },
 "personas": [
  {
   "add_ons": 1,
   "connectors": [
    "Google Workspace",
    "Notion",
    "markitdown"
   ],
   "default": true,
   "defaults": 9,
   "filing": "A kepano-style Obsidian vault",
   "gate": "Cite or say unsure; ask before send, pay or delete",
   "id": "everyday",
   "method": "knowledge-work-plugins productivity",
   "name": "Everyday agent user",
   "number": 1,
   "skill_names": [
    "start",
    "task-management",
    "memory-management",
    "update",
    "search",
    "digest",
    "knowledge-synthesis",
    "internal-comms",
    "brand-guidelines"
   ],
   "skills": 14,
   "summary": "Email, documents, planning and light research."
  },
  {
   "add_ons": 3,
   "connectors": [
    "GitHub",
    "Playwright",
    "Context7"
   ],
   "default": false,
   "defaults": 9,
   "filing": "An ADR folder",
   "gate": "Verify before done, plus the project's tests",
   "id": "developer",
   "method": "superpowers (spec-kit or OpenSpec instead)",
   "name": "Solo developer",
   "number": 2,
   "skill_names": [
    "superpowers",
    "code-review",
    "commit-commands",
    "feature-dev",
    "claude-md-management",
    "diagnosing-bugs",
    "domain-modeling",
    "improve-codebase-architecture",
    "grill-me"
   ],
   "skills": 14,
   "summary": "Building software alone, with one method for how work is done."
  },
  {
   "add_ons": 1,
   "connectors": [
    "Figma (community)",
    "Playwright"
   ],
   "default": false,
   "defaults": 8,
   "filing": "Canvas boards",
   "gate": "An accessibility review before done",
   "id": "designer",
   "method": "impeccable's critique loop",
   "name": "Designer or design lead",
   "number": 3,
   "skill_names": [
    "impeccable",
    "design-critique",
    "design-system",
    "design-handoff",
    "accessibility-review",
    "ux-copy",
    "user-research",
    "research-synthesis",
    "frontend-design",
    "canvas-design",
    "theme-factory"
   ],
   "skills": 16,
   "summary": "Design critique, design systems and handoff."
  },
  {
   "add_ons": 2,
   "connectors": [
    "Notion",
    "markitdown"
   ],
   "default": false,
   "defaults": 11,
   "filing": "PARA",
   "gate": "No AI tells, plus the style-guide check",
   "id": "writer",
   "method": "The writing-harness default",
   "name": "Writer or content creator",
   "number": 4,
   "skill_names": [
    "blader-humanizer",
    "copywriting",
    "seo-audit",
    "ai-seo",
    "content-creation",
    "draft-content"
   ],
   "skills": 11,
   "summary": "Drafting, editing and publishing in your own voice."
  },
  {
   "add_ons": 4,
   "connectors": [
    "Zotero",
    "arXiv",
    "markitdown"
   ],
   "default": false,
   "defaults": 9,
   "filing": "Zettelkasten",
   "gate": "Every claim has a source",
   "id": "researcher",
   "method": "The research-harness default",
   "name": "Researcher or analyst",
   "number": 5,
   "skill_names": [
    "search-strategy",
    "knowledge-synthesis",
    "source-management",
    "synthesize-research"
   ],
   "skills": 9,
   "summary": "Finding, weighing and citing sources."
  },
  {
   "add_ons": 1,
   "connectors": [
    "Notion",
    "Google Workspace"
   ],
   "default": false,
   "defaults": 10,
   "filing": "A decision log and PRD templates",
   "gate": "The spec is complete: goals, non-goals, metrics",
   "id": "product-manager",
   "method": "knowledge-work-plugins product-management",
   "name": "Product manager",
   "number": 6,
   "skill_names": [
    "write-spec",
    "roadmap-update",
    "stakeholder-update",
    "metrics-review",
    "competitive-brief",
    "synthesize-research",
    "sprint-planning",
    "product-brainstorming",
    "user-stories",
    "outcome-roadmap",
    "identify-assumptions-existing",
    "strategy-red-team"
   ],
   "skills": 17,
   "summary": "Specs, roadmaps and stakeholder updates."
  },
  {
   "add_ons": 1,
   "connectors": [
    "DuckDB (MotherDuck)"
   ],
   "default": false,
   "defaults": 9,
   "filing": "An analysis log",
   "gate": "validate-data, plus reproducibility",
   "id": "data",
   "method": "knowledge-work-plugins data",
   "name": "Data and analytics",
   "number": 7,
   "skill_names": [
    "write-query",
    "sql-queries",
    "explore-data",
    "validate-data",
    "statistical-analysis",
    "create-viz",
    "build-dashboard",
    "analyze",
    "jupyter-notebook"
   ],
   "skills": 14,
   "summary": "Queries, analysis and dashboards you can re-run."
  },
  {
   "add_ons": 6,
   "connectors": [
    "Google Workspace",
    "Notion"
   ],
   "default": false,
   "defaults": 13,
   "filing": "A decision log, plus PARA",
   "gate": "Numbers are sourced; ask before send",
   "id": "founder",
   "method": "knowledge-work-plugins product-management, plus the founder-harness default",
   "name": "Founder",
   "number": 8,
   "skill_names": [
    "write-spec",
    "roadmap-update",
    "decide",
    "deep-research",
    "second-brain",
    "search",
    "knowledge-synthesis",
    "product-marketing",
    "launch",
    "competitors"
   ],
   "skills": 15,
   "summary": "An early-stage company, from idea to first hires and funding."
  },
  {
   "add_ons": 6,
   "connectors": [
    "Google Workspace",
    "Stripe"
   ],
   "default": false,
   "defaults": 9,
   "filing": "PARA",
   "gate": "Ask before send, pay or delete",
   "id": "small-business",
   "method": "knowledge-work-plugins small-business",
   "name": "Small-business operator",
   "number": 9,
   "skill_names": [
    "business-pulse",
    "cash-flow-snapshot",
    "invoice-chase",
    "proposal-builder",
    "inbox-manager",
    "monday-brief",
    "close-month"
   ],
   "skills": 12,
   "summary": "Running an established small business day to day."
  }
 ]
};

const blank = {"errors": [], "files": [{"bytes": 1938, "path": ".agents/context-pack.md", "purpose": "the paste pack"}, {"bytes": 215, "path": ".cursor/rules/00-workspace.mdc", "purpose": "an agent app's pointer"}, {"bytes": 158, "path": ".github/copilot-instructions.md", "purpose": "an agent app's pointer"}, {"bytes": 157, "path": ".gitignore", "purpose": "what git leaves out"}, {"bytes": 152, "path": ".windsurf/rules/00-workspace.md", "purpose": "an agent app's pointer"}, {"bytes": 1561, "path": "01-frameworks/learning-routing.md", "purpose": "a starter default: Where learnings go"}, {"bytes": 1360, "path": "01-frameworks/skill-authoring.md", "purpose": "the skill rule"}, {"bytes": 1501, "path": "03-skills/_INDEX.md", "purpose": "the skills index"}, {"bytes": 881, "path": "03-skills/close-out/SKILL.md", "purpose": "a skill"}, {"bytes": 1484, "path": "03-skills/done-gate/SKILL.md", "purpose": "a starter default: Done means checked"}, {"bytes": 741, "path": "03-skills/plan-ahead/SKILL.md", "purpose": "a skill"}, {"bytes": 2207, "path": "03-skills/self-improve/SKILL.md", "purpose": "a skill"}, {"bytes": 1510, "path": "03-skills/session-end/SKILL.md", "purpose": "a starter default: Session end"}, {"bytes": 980, "path": "03-skills/session-start/SKILL.md", "purpose": "a starter default: Session start"}, {"bytes": 2747, "path": "03-skills/skills.registry.json", "purpose": "the skills registry, generated"}, {"bytes": 259, "path": "04-preferences/user-preferences.md", "purpose": "preferences"}, {"bytes": 223, "path": "06-context/CRITICAL_FACTS.md", "purpose": "the hot facts"}, {"bytes": 0, "path": "06-context/change-ledger.jsonl", "purpose": "a starter default: The change ledger"}, {"bytes": 971, "path": "06-context/conventions.md", "purpose": "conventions"}, {"bytes": 115, "path": "06-context/decisions/README.md", "purpose": "the decisions home"}, {"bytes": 504, "path": "06-context/inbox/README.md", "purpose": "a starter default: Where learnings go"}, {"bytes": 75, "path": "06-context/memory/MEMORY.md", "purpose": "the memory index"}, {"bytes": 58, "path": "06-context/profile.yaml", "purpose": "the profile"}, {"bytes": 84, "path": "06-context/project-context.md", "purpose": "the project list"}, {"bytes": 123, "path": "06-context/session-log.md", "purpose": "the session log"}, {"bytes": 130, "path": "08-knowledge/_INDEX.md", "purpose": "the knowledge index"}, {"bytes": 3085, "path": "AGENTS.md", "purpose": "a starter default: The starter contract"}, {"bytes": 150, "path": "CLAUDE.md", "purpose": "an agent app's pointer"}, {"bytes": 150, "path": "GEMINI.md", "purpose": "an agent app's pointer"}, {"bytes": 551, "path": "README.md", "purpose": "the front page"}, {"bytes": 65, "path": "llms.txt", "purpose": "the machine entry"}, {"bytes": 11673, "path": "workspace.json", "purpose": "the workspace's model and layout"}], "named": false, "persona": null, "placements": [], "skeleton": [{"files": ["AGENTS.md"], "id": "contract", "path": "AGENTS.md"}, {"files": ["01-frameworks/skill-authoring.md", "04-preferences/user-preferences.md", "06-context/CRITICAL_FACTS.md", "06-context/conventions.md", "06-context/decisions/README.md", "06-context/inbox/README.md", "06-context/memory/MEMORY.md", "06-context/profile.yaml", "06-context/project-context.md", "08-knowledge/_INDEX.md"], "id": "context", "path": "06-context/"}, {"files": [".agents/context-pack.md", ".cursor/rules/00-workspace.mdc", ".github/copilot-instructions.md", ".gitignore", ".windsurf/rules/00-workspace.md", "01-frameworks/learning-routing.md", "03-skills/_INDEX.md", "03-skills/skills.registry.json", "CLAUDE.md", "GEMINI.md", "README.md", "llms.txt", "workspace.json"], "id": "routing", "path": "03-skills/skills.registry.json"}, {"files": ["06-context/session-log.md"], "id": "handoff", "path": "06-context/session-log.md"}, {"files": ["03-skills/session-end/SKILL.md", "03-skills/session-start/SKILL.md"], "id": "session", "path": "03-skills/session-start/SKILL.md"}, {"files": ["03-skills/close-out/SKILL.md", "03-skills/done-gate/SKILL.md", "03-skills/plan-ahead/SKILL.md", "03-skills/self-improve/SKILL.md"], "id": "checks", "path": "03-skills/done-gate/SKILL.md"}, {"files": ["06-context/change-ledger.jsonl"], "id": "ledger", "path": "06-context/change-ledger.jsonl"}], "spec": {"defaults": ["starter-contract", "done-gate", "learning-routing", "change-ledger", "session-start", "session-end", "contract-section"], "handle": "you", "id": "you-blank", "knowledge": [], "name": "You", "projects": [], "set": {}, "skills": []}};

const designer = {"errors": [], "files": [{"bytes": 2252, "path": ".agents/context-pack.md", "purpose": "the paste pack"}, {"bytes": 224, "path": ".cursor/rules/00-workspace.mdc", "purpose": "an agent app's pointer"}, {"bytes": 167, "path": ".github/copilot-instructions.md", "purpose": "an agent app's pointer"}, {"bytes": 157, "path": ".gitignore", "purpose": "what git leaves out"}, {"bytes": 161, "path": ".windsurf/rules/00-workspace.md", "purpose": "an agent app's pointer"}, {"bytes": 1561, "path": "01-frameworks/learning-routing.md", "purpose": "a starter default: Where learnings go"}, {"bytes": 1360, "path": "01-frameworks/skill-authoring.md", "purpose": "the skill rule"}, {"bytes": 1730, "path": "03-skills/_INDEX.md", "purpose": "the skills index"}, {"bytes": 881, "path": "03-skills/close-out/SKILL.md", "purpose": "a skill"}, {"bytes": 2296, "path": "03-skills/design-tokens/SKILL.md", "purpose": "a starter default: Design tokens and the component checklist"}, {"bytes": 1484, "path": "03-skills/done-gate/SKILL.md", "purpose": "a starter default: Done means checked"}, {"bytes": 741, "path": "03-skills/plan-ahead/SKILL.md", "purpose": "a skill"}, {"bytes": 2207, "path": "03-skills/self-improve/SKILL.md", "purpose": "a skill"}, {"bytes": 1510, "path": "03-skills/session-end/SKILL.md", "purpose": "a starter default: Session end"}, {"bytes": 980, "path": "03-skills/session-start/SKILL.md", "purpose": "a starter default: Session start"}, {"bytes": 3235, "path": "03-skills/skills.registry.json", "purpose": "the skills registry, generated"}, {"bytes": 259, "path": "04-preferences/user-preferences.md", "purpose": "preferences"}, {"bytes": 232, "path": "06-context/CRITICAL_FACTS.md", "purpose": "the hot facts"}, {"bytes": 0, "path": "06-context/change-ledger.jsonl", "purpose": "a starter default: The change ledger"}, {"bytes": 971, "path": "06-context/conventions.md", "purpose": "conventions"}, {"bytes": 115, "path": "06-context/decisions/README.md", "purpose": "the decisions home"}, {"bytes": 504, "path": "06-context/inbox/README.md", "purpose": "a starter default: Where learnings go"}, {"bytes": 75, "path": "06-context/memory/MEMORY.md", "purpose": "the memory index"}, {"bytes": 67, "path": "06-context/profile.yaml", "purpose": "the profile"}, {"bytes": 84, "path": "06-context/project-context.md", "purpose": "the project list"}, {"bytes": 123, "path": "06-context/session-log.md", "purpose": "the session log"}, {"bytes": 130, "path": "08-knowledge/_INDEX.md", "purpose": "the knowledge index"}, {"bytes": 3170, "path": "AGENTS.md", "purpose": "a starter default: The starter contract"}, {"bytes": 159, "path": "CLAUDE.md", "purpose": "an agent app's pointer"}, {"bytes": 159, "path": "GEMINI.md", "purpose": "an agent app's pointer"}, {"bytes": 560, "path": "README.md", "purpose": "the front page"}, {"bytes": 74, "path": "llms.txt", "purpose": "the machine entry"}, {"bytes": 11682, "path": "workspace.json", "purpose": "the workspace's model and layout"}], "named": true, "persona": "designer", "placements": [{"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "skill-creator", "path": "skills/skill-creator", "place": "03-skills/skill-creator", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "docx", "path": "skills/docx", "place": "03-skills/docx", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "pdf", "path": "skills/pdf", "place": "03-skills/pdf", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "pptx", "path": "skills/pptx", "place": "03-skills/pptx", "source": "anthropics-skills"}, {"base": true, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "xlsx", "path": "skills/xlsx", "place": "03-skills/xlsx", "source": "anthropics-skills"}, {"base": true, "commit": "e1dc4b18dbb948921da37f3d4224a628730b43b0", "kind": "mcp-server", "licence": "MIT", "mode": "link", "name": "fetch", "path": "src/fetch", "place": null, "source": "modelcontextprotocol-servers"}, {"base": false, "commit": "d41d9860b0094dcb68030657da63461212835aaa", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "impeccable", "path": "plugin/skills/impeccable", "place": "03-skills/impeccable", "source": "pbakaus-impeccable"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "design-critique", "path": "design/skills/design-critique", "place": "03-skills/design-critique", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "design-system", "path": "design/skills/design-system", "place": "03-skills/design-system", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "design-handoff", "path": "design/skills/design-handoff", "place": "03-skills/design-handoff", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "accessibility-review", "path": "design/skills/accessibility-review", "place": "03-skills/accessibility-review", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "ux-copy", "path": "design/skills/ux-copy", "place": "03-skills/ux-copy", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "user-research", "path": "design/skills/user-research", "place": "03-skills/user-research", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e91a134584eb798bac7fb0379358006a2b63b965", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "research-synthesis", "path": "design/skills/research-synthesis", "place": "03-skills/research-synthesis", "source": "anthropics-knowledge-work-plugins"}, {"base": false, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "frontend-design", "path": "skills/frontend-design", "place": "03-skills/frontend-design", "source": "anthropics-skills"}, {"base": false, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "canvas-design", "path": "skills/canvas-design", "place": "03-skills/canvas-design", "source": "anthropics-skills"}, {"base": false, "commit": "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", "kind": "skill", "licence": "Apache-2.0", "mode": "copy", "name": "theme-factory", "path": "skills/theme-factory", "place": "03-skills/theme-factory", "source": "anthropics-skills"}, {"base": false, "commit": "caf3e98cd22d810db164f26c9a442f0a280daa43", "kind": "skill", "licence": "MIT", "mode": "copy", "name": "json-canvas", "path": "plugins/obsidian/skills/json-canvas", "place": "03-skills/json-canvas", "source": "obsidianmd-obsidian-skills"}, {"base": false, "commit": "c083d65c7e002923e7cb98f4e3bdafb105e90f6d", "kind": "mcp-server", "licence": "MIT", "mode": "link", "name": "Figma (community)", "path": "server.json", "place": null, "source": "glips-figma-context-mcp"}, {"base": false, "commit": "a62ea28698af6d9bc89438bcec50c63377cef957", "kind": "mcp-server", "licence": "Apache-2.0", "mode": "link", "name": "Playwright", "path": "server.json", "place": null, "source": "microsoft-playwright-mcp"}], "skeleton": [{"files": ["AGENTS.md"], "id": "contract", "path": "AGENTS.md"}, {"files": ["01-frameworks/skill-authoring.md", "04-preferences/user-preferences.md", "06-context/CRITICAL_FACTS.md", "06-context/conventions.md", "06-context/decisions/README.md", "06-context/inbox/README.md", "06-context/memory/MEMORY.md", "06-context/profile.yaml", "06-context/project-context.md", "08-knowledge/_INDEX.md"], "id": "context", "path": "06-context/"}, {"files": [".agents/context-pack.md", ".cursor/rules/00-workspace.mdc", ".github/copilot-instructions.md", ".gitignore", ".windsurf/rules/00-workspace.md", "01-frameworks/learning-routing.md", "03-skills/_INDEX.md", "03-skills/design-tokens/SKILL.md", "03-skills/skills.registry.json", "CLAUDE.md", "GEMINI.md", "README.md", "llms.txt", "workspace.json"], "id": "routing", "path": "03-skills/skills.registry.json"}, {"files": ["06-context/session-log.md"], "id": "handoff", "path": "06-context/session-log.md"}, {"files": ["03-skills/session-end/SKILL.md", "03-skills/session-start/SKILL.md"], "id": "session", "path": "03-skills/session-start/SKILL.md"}, {"files": ["03-skills/close-out/SKILL.md", "03-skills/done-gate/SKILL.md", "03-skills/plan-ahead/SKILL.md", "03-skills/self-improve/SKILL.md"], "id": "checks", "path": "03-skills/done-gate/SKILL.md"}, {"files": ["06-context/change-ledger.jsonl"], "id": "ledger", "path": "06-context/change-ledger.jsonl"}], "spec": {"defaults": ["starter-contract", "done-gate", "learning-routing", "change-ledger", "session-start", "session-end", "contract-section", "design-tokens"], "handle": "ada", "id": "ada-designer", "knowledge": [], "name": "Ada Lovelace", "projects": [], "set": {}, "skills": []}};

/** The sample's answer to a start method, or undefined for any other method. */
export function startApi(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "start_options":
      return structuredClone(options);
    case "start_plan": {
      const start = String(p.start ?? "");
      const name = typeof p.name === "string" && p.name.trim() ? p.name.trim() : "";
      if (start !== "blank" && !options.personas.some((x) => x.id === start)) throw new Error(`no starter persona ${start}`);
      const plan = structuredClone(start === "blank" ? blank : designer);
      plan.named = !!name;
      if (name) plan.spec.name = name;
      if (start !== "blank") plan.persona = start;
      return plan;
    }
    default:
      return undefined;
  }
}
