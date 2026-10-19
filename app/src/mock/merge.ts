// A sample merge for the "Import into this workspace" screen in a plain browser (Stage 3 item
// 11). Generic content: a small research vault coming into this workspace.
import type { MergeItem, MergePlan } from "@/lib/merge";

const item = (from: string, to: string | null, action: MergeItem["action"], reason: string, over: Partial<MergeItem> = {}): MergeItem => ({
  from, to, node_type: "note", action, choices: [], reason, inbox: false, ...over,
});

const plan = (source: string): MergePlan => {
  const slug = source.replace(/\/+$/, "").split("/").pop()!.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "imported";
  const items: MergeItem[] = [
    item("skills/research/SKILL.md", "03-skills/research/SKILL.md", "union", "yours stays, with the other's new list values", { node_type: "skill", choices: ["union", "keep-yours", "replace"] }),
    item("frameworks/review.md", "01-frameworks/review.md", "keep-yours", "a different file is here; yours stays", { node_type: "framework", choices: ["keep-yours", "replace", "keep-both"], beside: `01-frameworks/review.from-${slug}.md` }),
    item("skills/notes-twin/SKILL.md", "03-skills/notes-twin/SKILL.md", "add", "new here, but it looks like 03-skills/meeting-notes/SKILL.md; added, for an agent or you to judge", { node_type: "skill", choices: ["add", "leave"], inbox: true }),
    item("knowledge/ux/bias.md", "08-knowledge/ux/bias.md", "add", "new here", { node_type: "knowledge", choices: ["add", "leave"] }),
    item("knowledge/ux/sample-size.md", "08-knowledge/ux/sample-size.md", "add", "new here", { node_type: "knowledge", choices: ["add", "leave"] }),
    item("projects/launch/README.md", "07-projects/launch/README.md", "add", "new here", { node_type: "project", choices: ["add", "leave"] }),
    item("ideas/someday.md", `07-projects/${slug}/notes/ideas/someday.md`, "add", "new here", { choices: ["add", "leave"] }),
    item("skills/shared/SKILL.md", "03-skills/shared/SKILL.md", "skip-identical", "the same bytes are already here", { node_type: "skill" }),
    item("ideas/client.md", `07-projects/${slug}/notes/ideas/client.md`, "held", "it names a denied term (example corp)"),
    item("README.md", null, "leave", "the source's own README and references describe it, not you", { node_type: "reference" }),
    item("context/profile.md", null, "leave", "the source's own context stays with it", { node_type: "context" }),
    item(".obsidian/app.json", null, "leave", "the source's own app-config stays with it", { node_type: "app-config" }),
  ];
  const counts: Record<string, number> = {};
  for (const i of items) counts[i.action] = (counts[i.action] ?? 0) + 1;
  counts.inbox = items.filter((i) => i.inbox).length;
  return { source: `…/merges/merge-sample/snapshot/${slug}@20261018`, source_dialect: "wsx-flat", target: "/Users/you/Projects/workspace", slug, items, counts };
};

/** The sample answer for a merge call, or undefined when the method isn't one. */
export function mergeApi(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "merge_plan": {
      const source = String(p.source ?? "");
      if (!source.startsWith("/")) throw new Error("pick a full path to the folder");
      return { id: "merge-sample", plan: plan(source) };
    }
    case "merge_apply":
      // Sample data can't write: the proposal "applies" at once.
      return { id: "009-import-into-this-workspace", title: "Import into this workspace", state: "applied", files: [], written: [] };
    default:
      return undefined;
  }
}
