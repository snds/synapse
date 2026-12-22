// Sample answers for the editor guard: nothing waits, unless the case `editors:one` or
// `editors:two` asks for one editor's changes or two.
import type { EditorAllow } from "@/generated/EditorAllow";
import type { EditorChange } from "@/generated/EditorChange";
import type { Patch } from "@/mock/cases";

const copilot: EditorChange = {
  editor: "Obsidian Copilot plugin",
  files: [
    { path: "copilot/skills/tidy/SKILL.md", deleted: false, broke: ["The description is 1364 characters; the Agent Skills spec allows 1024."], checks: ["skills.description-length"] },
    { path: "copilot/skills/sweep/SKILL.md", deleted: true, broke: [], checks: [] },
  ],
  fix: "These paths are the plugin's own and should be ignored.",
  handed_back: false,
  revertible: true,
  folders: ["copilot/skills/sweep", "copilot/skills/tidy"],
};
const panel: EditorChange = {
  editor: "An editor's properties panel",
  files: [{ path: "08-knowledge/example-b.md", deleted: false, broke: ["`title` holds `: ` and doesn't read as YAML."], checks: ["frontmatter.portable"] }],
  fix: null,
  handed_back: true,
  revertible: false,
  folders: ["08-knowledge"],
};
let changes: EditorChange[] = [];
let set: string | null | undefined;
let allow: EditorAllow[] = [{ editor: "Cursor", paths: [".cursor/**"], until: null, reason: "Allowed in Synapse" }];

const DIFF = "diff --git a/copilot/skills/tidy/SKILL.md b/copilot/skills/tidy/SKILL.md\n--- a/copilot/skills/tidy/SKILL.md\n+++ b/copilot/skills/tidy/SKILL.md\n@@ -1,4 +1,4 @@\n ---\n name: tidy\n-description: Keeps folders tidy.\n+description: Keeps folders tidy, and a great deal more besides.\n ---\ndiff --git a/copilot/skills/sweep/SKILL.md b/copilot/skills/sweep/SKILL.md\ndeleted file mode 100644\n--- a/copilot/skills/sweep/SKILL.md\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-# Sweep\n-Sweeps old files.\n";

export const patch: Patch = (method, params, answer, sampleCase) => {
  if (set !== sampleCase) {
    set = sampleCase;
    changes = sampleCase === "editors:one" ? [copilot] : sampleCase === "editors:two" ? [copilot, panel] : [];
  }
  const p = (params ?? {}) as Record<string, unknown>;
  const answered = () => { changes = changes.filter((c) => c.editor !== p.editor); };
  switch (method) {
    case "overview": {
      if (changes.length === 0) return answer;
      const o = answer as { issues: unknown[] };
      const issues = changes.map((c) => ({
        check: "editors.changed", severity: c.files.some((f) => f.deleted) ? "high" : "medium", category: "other", nodes: c.files.map((f) => f.path), count: c.files.length,
        summary: c === copilot ? `${c.editor} changed 1 file and deleted 1 file; 1 breaks a rule` : `${c.editor} changed 1 file; 1 breaks a rule`, fix: c.fix ?? "Revert the changes, or allow this editor here.", fix_kind: "decide",
      }));
      return { ...o, issues: [...issues, ...o.issues] };
    }
    case "editors":
      return { changes, allow, scope: "folder", scope_only: false };
    case "editor_diff":
      return { diff: DIFF };
    case "editor_revert": {
      const files = changes.find((c) => c.editor === p.editor)?.files.length ?? 0;
      answered();
      return { undo: "007-revert", files };
    }
    case "editor_allow":
      answered();
      allow = [...allow, { editor: String(p.editor), paths: p.scope === "workspace" ? ["**"] : ["copilot/skills/**"], until: p.always ? null : new Date(new Date().setHours(23, 59, 59, 0)).toISOString(), reason: "Allowed in Synapse" }];
      return { id: "008-allow" };
    case "editor_allow_end":
      allow = allow.filter((a) => a.editor !== p.editor);
      return { id: "009-allow" };
    default:
      return answer;
  }
};
