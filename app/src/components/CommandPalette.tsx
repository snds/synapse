import { useMemo, useState } from "react";
import { forYou } from "@/lib/remedy";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Command, CommandDialog, CommandGroup, CommandInput, CommandItem, CommandItemAction, CommandList,
  Icon, type IconName,
} from "@unicron/ui";
import { PLACES, useGoTo } from "@/components/Rail";
import { SETTINGS_SECTIONS } from "@/lib/settings";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { filesQuery, overviewQuery, projectsQuery, proposalsQuery, skillsQuery, severityCounts, SOURCE } from "@/lib/engine";
import { setWorstCase, worstCase } from "@/mock/worst";
import { recents, top } from "@/lib/palette";
import { says } from "@/lib/resume";
import { rowTime } from "@/lib/clock-time";
import { harnessWords } from "@/shared/needs-you";
import { harnessesQuery } from "@/shared/queries";
import { byHarness, fixesOf, harnessChangesOf } from "@/shared/review/model";
import { keys } from "@/lib/keys";
import { toast } from "@unicron/ui";
import { errorText, runUpdate, updateOffers, updates, updateStatusQuery, type UpdateOffer } from "@/lib/updates";

/** One offer in the palette: what it says, what it does, and an optional second action (⌘↵). */
type Offer = {
  id: string;
  label: string;
  detail?: string;
  /** Words it is found by that it doesn't show (light and dark, for the themes). */
  keywords?: string;
  icon: IconName;
  run: () => void;
  action?: { label: string; icon: IconName; run: () => void };
};

/** A file's name, with its folder when the name alone says little (every skill is SKILL.md). */
function fileLabel(path: string): string {
  const parts = path.split("/");
  const name = parts.pop() ?? path;
  return /^(SKILL|README|SESSION-STATE|index)\.md$/i.test(name) && parts.length ? `${parts.pop()}/${name}` : name;
}

/** Types an offer written inline, so its icon stays an icon name. */
const offer = (o: Offer): Offer => o;

/**
 * The command palette (⌘K, D84; Sean's review, F7). Before you type it offers what you're likely
 * to want next, not places (the rail has those): the projects you were last in, with Resume on
 * ⌘↵; what needs you; what you opened lately; and the common commands. As you type, one ranking
 * covers commands, places, projects, skills, files and Settings, and the last offer asks what the
 * words would load.
 */
export function CommandPalette({ open, onOpenChange, onTheme, onCopyLink }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onTheme: (t: "light" | "dark" | "system") => void;
  /** Copy a link to what's on screen (D107, ⌘⇧C). */
  onCopyLink: () => void;
}) {
  const [query, setQuery] = useState("");
  const goTo = useGoTo();
  const navigate = useNavigate();
  const queries = useQueryClient();
  const projects = useQuery({ ...projectsQuery, enabled: open });
  const overview = useQuery({ ...overviewQuery, enabled: open });
  const proposals = useQuery({ ...proposalsQuery, enabled: open });
  const harnesses = useQuery({ ...harnessesQuery, enabled: open });
  const skills = useQuery({ ...skillsQuery, enabled: open && query.trim().length > 0 });
  const files = useQuery({ ...filesQuery, enabled: open && query.trim().length > 0 });
  const update = useQuery(updateStatusQuery);
  const close = () => {
    onOpenChange(false);
    setQuery("");
  };
  const dark = typeof document !== "undefined" && document.documentElement.classList.contains("dark");

  // Check for updates, Restart to update (when a build is ready) and Reload app, through the shell.
  const updateCommands = useMemo(() => updateOffers(update.data).map((u: UpdateOffer): Offer => ({
    id: u.id, label: u.label, detail: u.detail, icon: u.icon,
    run: () => void runUpdate(updates, u.action).catch((e) => toast.error(errorText(e))),
  })), [update.data]);

  const commands = useMemo<Offer[]>(() => {
    const refresh = () => void queries.refetchQueries({ queryKey: overviewQuery.queryKey });
    // Light and dark find a theme; they never show as its words (cross-app decisions §5).
    const stone: Offer = { id: "theme-stone", label: "Theme: Stone", icon: "sun", keywords: "light", run: () => onTheme("light") };
    const graphite: Offer = { id: "theme-graphite", label: "Theme: Graphite", icon: "moon", keywords: "dark", run: () => onTheme("dark") };
    return [
      { id: "checks", label: "Run checks now", icon: "checkmark--outline", detail: "Checks", keywords: "health", run: () => { refresh(); goTo("health"); } },
      { id: "refresh", label: "Check again", icon: "renew", detail: "Re-read the workspace", keywords: "refresh index", run: refresh },
      { id: "simulate", label: "What will a request load?", icon: "direction--fork", detail: "The load simulator", run: () => goTo("skills") },
      // The three themes by their names (cross-app decisions §5); light and dark are how each is
      // found. The one that changes the ground comes first, so it is still offered before you type.
      ...(dark ? [stone, graphite] : [graphite, stone]),
      { id: "theme-system", label: "Theme: System", icon: "contrast", detail: "Follows this computer", run: () => onTheme("system") },
      { id: "copy-link", label: "Copy a link to this", icon: "link", detail: `${keys("⌘⇧C")} · for the app and your phone`, run: onCopyLink },
      { id: "merge", label: "Import into this workspace", icon: "workspace--import", detail: "Another workspace, or parts of one", run: () => goTo("merge") },
      ...updateCommands,
      // Browser only: the sample data at its extremes, to judge layouts against what breaks them (F3).
      ...(SOURCE === "sample"
        ? [{
            id: "worst",
            label: worstCase() ? "Use the ordinary sample content" : "Use worst-case sample content",
            icon: "chemistry" as const,
            detail: "Long names, thousands of files, huge histories",
            run: () => {
              setWorstCase(!worstCase());
              void queries.invalidateQueries();
            },
          }]
        : []),
    ];
  }, [dark, goTo, onTheme, queries, updateCommands]);

  const openProject = (path: string, resume = false) => void navigate({ to: "/projects", search: { project: path, resume: resume || undefined } });
  const projectOffer = (p: NonNullable<typeof projects.data>[number]): Offer => ({
    id: `project:${p.path}`,
    label: p.title,
    detail: says(p.fields.next_action) ? p.fields.next_action : rowTime(p.modified * 1000),
    icon: "roadmap",
    run: () => openProject(p.path),
    action: { label: "Resume", icon: "play", run: () => openProject(p.path, true) },
  });

  // Before typing.
  const continueWith = (projects.data ?? []).slice(0, 3).map(projectOffer);
  const needs: Offer[] = updateCommands.filter((o) => o.id === "update-restart");
  // Told apart only once the harness changes are known, so one is never offered as a fix.
  const proposed = (harnesses.data ? proposals.data ?? [] : []).filter((p) => p.state === "proposed");
  const waiting = fixesOf(proposed, harnesses.data?.proposals).length;
  if (waiting) needs.push({ id: "fixes", label: `Review ${waiting} waiting ${waiting === 1 ? "fix" : "fixes"}`, icon: "test-tool", detail: "Checks", run: () => void navigate({ to: "/health", search: { tab: "fixes" } }) });
  const changes = harnessChangesOf(proposed, harnesses.data?.proposals);
  if (changes.length) needs.push({ id: "harness-changes", label: harnessWords({ harnessChanges: changes.length, harnesses: byHarness(changes).length }), icon: "test-tool", detail: "Harnesses", run: () => void navigate({ to: "/harnesses", search: { tab: "review" } }) });
  const counts = overview.data ? severityCounts(forYou(overview.data.issues, overview.data)) : undefined;
  if (counts && counts.critical + counts.high > 0) {
    const level = counts.critical ? "critical" : "high";
    needs.push({ id: "urgent", label: `${counts.critical + counts.high} critical or high ${counts.critical + counts.high === 1 ? "issue" : "issues"}`, icon: "warning--alt", detail: "Checks", run: () => void navigate({ to: "/health", search: { severity: level } }) });
  }
  for (const p of (projects.data ?? []).filter((p) => says(p.fields.blocked_on)).slice(0, 2)) {
    needs.push({ id: `blocked:${p.path}`, label: `${p.title} is blocked`, detail: p.fields.blocked_on, icon: "error", run: () => openProject(p.path) });
  }
  const recent: Offer[] = open
    ? recents().slice(0, 5).map((r) => ({
        id: `recent:${r.kind}:${r.id}`,
        label: r.label,
        detail: r.kind === "file" ? r.id : r.kind === "skill" ? "Skill" : "Project",
        icon: r.kind === "file" ? "document" : r.kind === "skill" ? "skill-level" : "roadmap",
        run: () =>
          r.kind === "file" ? void navigate({ to: "/library", search: { file: r.id } })
          : r.kind === "skill" ? void navigate({ to: "/skills", search: { skill: r.id } })
          : openProject(r.id),
      }))
    : [];

  // While typing: one ranking per kind, groups ordered by their best match.
  const q = query.trim();
  const groups: { heading: string; offers: { offer: Offer; score: number }[] }[] = q
    ? [
        { heading: "Commands", offers: top(commands, q, (c) => [c.label, c.detail, c.keywords], 5).map(({ item, score }) => ({ offer: item, score })) },
        {
          heading: "Places",
          offers: top(PLACES.flatMap((g) => g.items), q, (p) => [p.label], 6).map(({ item, score }) => ({
            offer: offer({ id: `place:${item.id}`, label: `Go to ${item.label}`, icon: item.icon, run: () => goTo(item.id) }),
            score,
          })),
        },
        { heading: "Projects", offers: top(projects.data ?? [], q, (p) => [p.title, p.path], 5).map(({ item, score }) => ({ offer: projectOffer(item), score })) },
        {
          heading: "Skills",
          offers: top(skills.data ?? [], q, (s) => [s.name, s.description], 5).map(({ item, score }) => ({
            offer: offer({ id: `skill:${item.path}`, label: item.name, detail: item.description, icon: "skill-level", run: () => void navigate({ to: "/skills", search: { skill: item.path } }) }),
            score,
          })),
        },
        {
          heading: "Files",
          offers: top((files.data ?? []).filter((f) => f.class !== "excluded"), q, (f) => [f.path.split("/").pop(), f.title, f.path], 8).map(({ item, score }) => ({
            offer: offer({ id: `file:${item.path}`, label: item.title ?? fileLabel(item.path), detail: item.path, icon: "document", run: () => void navigate({ to: "/library", search: { file: item.path } }) }),
            score,
          })),
        },
        {
          heading: "Settings",
          offers: top(SETTINGS_SECTIONS.flatMap((g) => g.items), q, (s) => [s.label, "settings", s.keywords], 4).map(({ item, score }) => ({
            offer: offer({ id: `settings:${item.id}`, label: `Settings: ${item.label}`, icon: item.icon, run: () => void navigate({ to: "/settings", search: { section: item.id === "profile" ? undefined : item.id } }) }),
            score,
          })),
        },
      ]
        .filter((g) => g.offers.length > 0)
        .sort((a, b) => b.offers[0].score - a.offers[0].score)
    : [];

  const item = (o: Offer) => (
    <CommandItem key={o.id} value={o.id} onSelect={() => { o.run(); close(); }}>
      <Icon name={o.icon} tone="muted" />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate">{o.label}</span>
        {o.detail && <span className="truncate text-xs text-muted-foreground">{o.detail}</span>}
      </span>
      {o.action && <CommandItemAction label={o.action.label} icon={o.action.icon} onAction={() => { o.action!.run(); close(); }} />}
    </CommandItem>
  );

  return (
    <CommandDialog
      open={open}
      onOpenChange={(next) => { onOpenChange(next); if (!next) setQuery(""); }}
      size="lg"
      title="Commands"
      description="Search for a place, a project, a skill, a file or a command"
      beforeContent={<TitleBarDragStrip />}
    >
      {/* The palette ranks the results itself: the workspace has thousands of files. */}
      <Command shouldFilter={false} loop>
        <CommandInput value={query} onValueChange={setQuery} placeholder="Search, or pick from below" />
        <CommandList>
          {!q ? (
            <>
              {continueWith.length > 0 && <CommandGroup heading={`Continue (${keys("⌘↵")} resumes)`}>{continueWith.map(item)}</CommandGroup>}
              {needs.length > 0 && <CommandGroup heading="Needs you">{needs.map(item)}</CommandGroup>}
              {recent.length > 0 && <CommandGroup heading="Opened lately">{recent.map(item)}</CommandGroup>}
              <CommandGroup heading="Do">{commands.slice(0, 4).map(item)}</CommandGroup>
            </>
          ) : (
            <>
              {groups.map((g) => (
                <CommandGroup key={g.heading} heading={g.heading}>
                  {g.offers.map((o) => item(o.offer))}
                </CommandGroup>
              ))}
              {/* Always last, even with no match: the words go to Search (cross-app decisions §6). */}
              <CommandGroup heading="Search">
                {item({ id: "search-everything", label: `Search everything for “${q}”`, icon: "search", run: () => void navigate({ to: "/search", search: { q } }) })}
              </CommandGroup>
            </>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
