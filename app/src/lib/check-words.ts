// Each check in plain words (Sean's design decision 2, 2027-01-01): a title that says what is wrong,
// and one line that says why it matters or what the rule is. The check's own name and the engine's
// words stay behind Details. Plain functions, no React, so `npm test` runs them.

/** What a check's words are made from: how many problems, how many files, and the first one's summary. */
export type About = { n: number; files: number; summary: string };

type Words = {
  /** What is wrong: "3 skill descriptions are too long", "A link that goes nowhere". */
  title: (a: About) => string;
  /** One line under the title. */
  line: string | ((a: About) => string);
  /** The open check's paragraph, when it says more than the line. */
  more?: (a: About) => string;
};

const num = (n: number) => n.toLocaleString("en-US");
/** One problem's words, or the many's with the count in front. */
const count = (one: string, many: string) => ({ n }: About) => (n === 1 ? one : `${num(n)} ${many}`);
/** The same by files, for a check that reports many files as one problem. */
const byFile = (one: string, many: string) => ({ files }: About) => (files === 1 ? one : `${num(files)} ${many}`);
const files = (n: number, one: string, many: string) => (n === 1 ? `1 file ${one}` : `${num(n)} files ${many}`);

const WORDS: Record<string, Words> = {
  "batons.index": { title: count("Project history with missing links", "project histories with missing links"), line: "Older months can't be found from the project's notes." },
  "batons.size": { title: count("Project notes that are too long", "sets of project notes are too long"), line: "The limit is 12 KB, so every agent can read them." },
  "batons.template": { title: count("Project notes with no handoff", "sets of project notes with no handoff"), line: "The next agent can't tell where to pick up." },
  "chain.acyclic": { title: count("Skills that wait on each other", "loops of skills that wait on each other"), line: "Each one needs another first, so none can load in order." },
  "changes.ledger": { title: count("A broken line in the change log", "broken lines in the change log"), line: "That change can't be read back." },
  "coverage.accounted": { title: byFile("A file with no place in the layout", "files with no place in the layout"), line: "The workspace's layout doesn't say what it's for." },
  "coverage.should-move": { title: count("A project in the wrong folder", "projects in the wrong folder"), line: "It belongs in Projects, with your other repositories." },
  "coverage.too-large": { title: byFile("A file that is too big to read", "files that are too big to read"), line: "Its text is left out of search and checks." },
  "directions.stale": { title: count("Directions that are out of date", "directions are out of date"), line: "An agent following them would go to the wrong place." },
  "facts.drift": { title: count("A fact that no longer matches", "facts that no longer match"), line: "A copy says something different from the original." },
  "facts.markers": {
    title: count("A broken marker in your project notes", "broken markers in your notes"),
    line: ({ n, summary }) => {
      const open = n === 1 ? /^Line (\d+): .*(doesn't close|never closes|isn't closed)/.exec(summary) : null;
      return open ? `Line ${open[1]} opens a fact and never closes it.` : "Synapse can't read the fact it marks.";
    },
  },
  "facts.view-current": { title: count("A page that is out of date", "pages that are out of date"), line: "The facts it shows have changed since it was made." },
  "identity.present": { title: byFile("A file without a permanent ID", "files without a permanent ID"), line: "Links to it break when it moves." },
  "identity.unique": { title: count("Files that share one ID", "IDs shared by several files"), line: "A link can't tell them apart." },
  "lifecycle.superseded": { title: count("A replaced note that is still in use", "replaced notes that are still in use"), line: "An agent could follow the old one." },
  "links.ambiguous": { title: count("A link that could mean two files", "links that could mean two files"), line: "More than one file has that name." },
  "links.anchor": { title: count("A link to a heading that isn't there", "links to headings that aren't there"), line: "The note opens, but not at the right place." },
  "links.reciprocal": { title: count("A skill that isn't linked back", "skills that aren't linked back"), line: "The other skill doesn't mention it." },
  "links.resolve": { title: count("A link that goes nowhere", "links that go nowhere"), line: ({ n }) => (n === 1 ? "The note it points to is gone." : "The notes they point to are gone.") },
  "obsidian.agent-runner": { title: () => "Copilot can change files in Obsidian", line: "It could edit this workspace without a review." },
  "projects.baton": { title: count("A project with no notes", "projects with no notes"), line: "An agent can't tell where it stands." },
  "projects.name": { title: count("A project with an unclear name", "projects with unclear names"), line: "Its folder doesn't follow the naming rule." },
  "projects.next-action": { title: count("A project with no next step", "projects with no next step"), line: "Its notes don't say what to do next." },
  "projects.readme": { title: count("A project with no README", "projects with no README"), line: "Nothing says what it's for." },
  "projects.stray": { title: byFile("A file outside its project", "files outside their projects"), line: "It sits loose in the projects folder." },
  "projects.wrong-layer": { title: byFile("A file in the wrong folder", "files in the wrong folder"), line: "It belongs with its project." },
  "quality.scaffold": { title: count("A template that was never filled in", "templates that were never filled in"), line: "Placeholder text is still in the file." },
  "quality.stub-marker": { title: count("An unfinished part in a file", "files with unfinished parts"), line: "It's marked as still to write." },
  "session-rules.ended": { title: count("A rule that has run out", "rules that have run out"), line: "Its end date has passed." },
  "session-rules.records": { title: count("A start-up record that can't be read", "start-up records that can't be read"), line: "It doesn't match its format." },
  "session-rules.unjudged": { title: count("A rule nobody has tested", "rules nobody has tested"), line: "Nothing says whether it helps." },
  "session-rules.verdict": { title: count("A rule that didn't help", "rules that didn't help"), line: "Its test found no improvement." },
  "skills.description-length": { title: count("A skill description is too long", "skill descriptions are too long"), line: "The limit is 1,024 characters." },
  "skills.foundation-link": { title: count("A skill with a missing link", "skills with a missing link"), line: "It doesn't link to the skill it builds on." },
  "skills.outline": { title: count("A skill that is only an outline", "skills that are only outlines"), line: "Its steps aren't written yet." },
  "skills.registry-stale": { title: () => "The skills list is out of date", line: "It doesn't match the skills in the workspace." },
  "skills.spec": { title: count("A skill some apps can't read", "skills some apps can't read"), line: "Its header doesn't follow the skill format." },
  "skills.thin-description": { title: count("A skill description says too little", "skill descriptions say too little"), line: "Agents can't tell when to use it." },
  "sources.disconnected": { title: count("An item from a source you disconnected", "items from sources you disconnected"), line: "It gets no more updates." },
  "sources.licence": { title: count("A source changed its license", "sources changed their licenses"), line: "Check that you can still use what you took from it." },
  "sources.local-drift": { title: count("An adopted item you have changed", "adopted items you have changed"), line: "It no longer matches the version you adopted." },
  "sources.lock": { title: () => "The sources list can't be read", line: "Synapse can't tell what came from where." },
  "sources.missing": { title: count("An adopted item is missing", "adopted items are missing"), line: "The sources list names it, but the file is gone." },
  "sources.upstream-drift": { title: count("An update from a source", "updates from your sources"), line: "The original has changed since you adopted it." },
  "structure.schema": { title: byFile("A file header with a wrong value", "file headers with wrong values"), line: "It doesn't fit that kind of file." },
  "tools.manifest": { title: count("A script with no description", "scripts with no description"), line: "Nothing says how to run it." },
  "tools.manifest-honesty": { title: count("A tool that does more than it says", "tools that do more than they say"), line: "Its description leaves out something it does." },
  "tools.run": { title: count("A tool that can't run", "tools that can't run"), line: "Its settings are wrong." },
  "validity.expired": { title: count("A note past its last day", "notes past their last day"), line: "It may no longer be true." },
  "validity.range": { title: count("A note with dates that don't work", "notes with dates that don't work"), line: "Its last day is before its first, or isn't a date." },
  "values.standard-form": { title: count("A date or language written the wrong way", "dates or languages written the wrong way"), line: "Some apps misread it." },
  "walls.persona-content": {
    title: () => "Work details in your personal files",
    line: (a) => `${files(a.files, "names", "name")} your employer's servers, files, or plans.`,
    more: (a) => `${files(a.files, "names", "name")} your employer's servers, files, or product plans. Anyone who can open this repository can read them.`,
  },
};

/** A check's title in plain words, when it has them. */
export const plainTitle = (check: string, a: About): string | undefined => WORDS[check]?.title(a);

const lineOf = (w: Words, a: About) => (typeof w.line === "string" ? w.line : w.line(a));

/** The one line under the title, when the check has one. */
export const plainLine = (check: string, a: About): string | undefined => (WORDS[check] ? lineOf(WORDS[check], a) : undefined);

/** The open check's paragraph: the longer words where there are some, else the same line. */
export const plainMore = (check: string, a: About): string | undefined => (WORDS[check] ? WORDS[check].more?.(a) ?? lineOf(WORDS[check], a) : undefined);

/** Every check with words of its own, for the tests. */
export const WORDED = Object.keys(WORDS);
