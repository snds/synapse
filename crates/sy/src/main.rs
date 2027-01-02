//! The `sy` command line (docs/plan/02-architecture.md §5, Stage 1 item 9): the engine for scripts,
//! CI and agents. Every command takes `--json`. Changes are proposals: shown as a diff, saved in the
//! app's data folder, applied whole, and undone the same way.

use std::path::{Path, PathBuf};

mod cleanup_cli;
mod holding_cli;
mod standby;
mod tool_lists;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: sy <command>

Commands:
  index <workspace> --layout <file> [--db <file>] [--json] [--changed <path>]...
                        bring the index up to date (only changed files are read).
                        --changed updates just those files, as the app's file watcher does
  route <workspace> \"<request>\" [--json] [--hints]
                        the skills a request loads (foundations first), in skill-loadset.py's
                        formats; exits 2 when nothing loads. --hints adds the Layer 0 lines
  routing test <workspace> [--cases <file>] [--exceptions <file>] [--json] [--strict] [--all]
                       [--max-tokens <n>] [--no-directions]
                        the routing suite (plan 11): cases written from the workspace itself
                        (own triggers, description phrases, chains, reach, everyday sentences,
                        architecture) plus its routing cases file; exits 1 on a failure, and
                        on a warning too with --strict. --all lists every finding.
                        It runs again on directions (L3.5): every routed item's path, each own
                        trigger's path, the route files' hash check (X8) and the tokens a cold
                        agent spends from directions against today's route files (X9, X10);
                        --no-directions skips that
  routing hubs <workspace> [--exceptions <file>] [--json] [--all]
                        hub depth (plan 11 §7): each hub's sections sorted into routing,
                        standard, duplicate, spoke territory or homeless depth, with the words
                        that could move out and the hub's size after. Read-only.
                        Both read the workspace's accepted exceptions
                        (02-shared-references/routing-exceptions.jsonl, or --exceptions): a
                        finding or section one covers is listed as accepted, not raised again
  health mcp <workspace> [--dialect <name>] [--db <file>]
                        Health's MCP server for a connected agent (D194), on stdio:
                        health_issues, health_issue and health_submit_fix. In a project the
                        workspace's tool lists leave it out of, it waits until an agent opens
                        it (D295; so does mcp <service>). A fix handed back is
                        checked (the issue gone, nothing serious added, no trigger added) and saved
                        for review; nothing is written to the workspace
  health prompt <workspace> <id>
                        one issue as a prompt for an agent, with its file and the rules a fix follows
  check <workspace> --layout <file> | --dialect <name> [--db <file>] [--json] [--all] [--tools] [--fix]
                        run the built-in checks; exits 1 on critical or high issues.
                        --tools also runs each checking tool's read-only, offline run.
                        --fix first applies the mechanical fixes as one proposal (sy undo
                        puts them back): drifted slots, stale views, retyped frontmatter values
  tool list <workspace> --layout <file> [--json]
                        the workspace's tools, from their tool.json manifests
  tool run <workspace> <tool> [<run>] --layout <file> [--param name=value]...
           [--allow-write] [--json]
                        run one of them. A run that writes needs --allow-write. Tools
                        run only from workspaces you name here, which count as yours (D80)

  names <repo> [--vault <dir>] [--json] [--write] [--rename <new>] [--apply-slots]
                        the name ledger (D37, D43): every place the app's name appears, against
                        brand/name-ledger.json; --write refreshes it, --rename prints the impact,
                        --apply-slots sets every name slot in the repo through the writer

  facts <workspace> --layout <file> get|impact <node-id>.<field> [<new value>] [--json]
                        a fact's value from its home, or what a change to it would touch:
                        its slots, the views that show it, and plain-text mentions. With a new
                        value, also a saved proposal that changes the home, slots and views

  propose <workspace> --layout <file> [--json] fix
                                               | set <node-id>.<field> <value>
                                               | frontmatter <file> <key> <value>
                        a change as a saved proposal, shown as a diff, not applied
  apply <workspace> <proposal> [--json]
                        apply a saved proposal, whole, if no file changed since it was made
  undo <workspace> [<proposal>] [--json]
                        put back what an applied proposal wrote (the latest by default)
  surfaces [--endpoints] [--json]
                        the agent apps installed here, from the surface catalog, and which of
                        the places each one reads exist. Read-only: files are never opened.
                        --endpoints also tries local model ports on this computer
  proposals <workspace> [--json]
                        the saved proposals. They live in the app's data folder beside the
                        index; --db names another index, and its proposals sit beside it

  import snapshot <source> --into <folder> [--name <name>] [--commit <rev>] [--json]
                        Import A (Stage 3): a read-only snapshot of a source, at a commit for
                        git (tracked files only, no .git), with a manifest beside it. The
                        source is only read
  import inventory <folder> [--dialect <d>] [--json]
                        Import B: the dialect (detected, with why), every file typed, excluded
                        or unknown, and coverage: the share accounted for and mapped
  import changes <source> <workspace> [--write] [--json]
                        plan 16 §6: one change-ledger row for each rule the imported workspace
                        already has (each routable skill and check tool), unproven, dated by the
                        commit that added it in the source's git history, its window starting
                        now; a skill this device's route log never reached goes on probation.
                        Rows already in the ledger are skipped; --write appends the rest
  import baseline <folder> [--edge <jsonl>] [--out <file>] [--json]
                        Import C: the source's routing answers for a fixed request set, twice
  import compare <baseline.json> <folder> [--json]
                        an output's load and lens sets against a baseline
  import prepass <folder> [--dialect <d>] [--edge <jsonl>] [--json]
                        Import D: files to read deeply, packets, reachability, rule checks
  import scan <snapshot> --out <new folder> [--yes] [--budget-usd <n>] [--total-usd <n>]
              [--timeout-min <n>] [--parallel <n>] [--model <m>] [--deny <file>]
                        Import E: shows the expected cost; with --yes, one read-only Claude
                        Code pass per packet, then the assembly. Raw findings stay in --out,
                        which may not be inside git; the summary passes the deny list first
  import assemble <scan folder> [--deny <file>]
                        assemble a scan's passes again
  import sort <snapshot> [--original <folder>] [--routes <dir>] [--window <days>]
              [--record [--id <id>]] [--json]
                        L6.9: each item of a snapshot live, dead or unsure, with its evidence
                        (route log, change ledger, git, links). --record writes the record
                        beside the snapshot; the workspace is never written
  import layout <snapshot> [--kind <folder>=<kind>]... [--json]
                        L6.9: each top folder, the kind it maps to, how sure and why
  import hold <workspace> <snapshot> [--id <id>]
                        L6.9: saves a proposal connecting the snapshot as a holding area
                        (muted; dead items switched off and left there)
  import batches <workspace> <id> [--json]
                        L6.9: the live items, in the batches they're promoted in
  import promote <workspace> <id> [--batch <n>] [--hold <item>]... [--yes <tool>]...
                 [--confirm <digest>] [--cache <dir>]
                        L6.9: a batch through the adopt gate; with --confirm, one proposal
  cleanup <workspace> [--routes <dir>] [--json]
                        L6.10: the clean-up scan, read only: duplicates, stale items, orphans,
                        misplaced files, oversized batons and broken links, each with its rule
                        and proposal; [x] marks what is safe to remove in one step

  create write-skills <workspace> [--sources] [--yes] [--only <skill>] [--budget-usd <n>] [--total-usd <n>]
                        Stage 3 item 10: an agent with no tools writes each outline skill at the
                        person's level; the cost first, --yes to run, one proposal (sy undo)
  create fit-skills <workspace> [--yes] [--only <skill>] [--budget-usd <n>] [--model <name>]
                        notes on how skills copied from a library should work for you, from your
                        profile; the cost first, --yes to run, one proposal to review
  create <spec.json> --out <new folder> [--only <id>] [--no-git] [--json]
                        Create (Stage 3): a new workspace from a profile (a spec, or one of a
                        {\"profiles\": […]} file such as corpus/t2/profiles.json), written into a
                        new folder, then the Create gate: no critical or high issue
  registry build <workspace> [--check] [--json]
                        Rebuild 03-skills/skills.registry.json from each skill's frontmatter, as a
                        proposal to review and apply (F4). --check only reports, exiting 1 when stale.
  create --persona <id>|blank --name <your name> --out <new folder> [--handle <h>] [--no-git] [--json]
                        skip the interview (L6.6): a starter kit's workspace (its defaults; the
                        catalog items it turns on are listed), or a blank one with the baseline
                        only. With a spec, --persona adds the kit's defaults to it

  harness resolve <workspace> <harness> [--task <request>] [--dialect <d>] [--json]
                        the plan (Stage H): each criterion's supply bound to this workspace, keyed
                        by the harness's hash, the index's hash and the task
  harness brief <workspace> <harness> [--task <request>] [--open <criterion>] [--json]
                        what the agent reads: Level 1 (the criteria and their checks), Level 2
                        (the router's load set narrowed to the criteria's supply, foundations
                        first); --open gives one criterion's Level 3
  harness coverage <workspace> [--json]
                        each built-in harness's supply here, and the criteria nothing supplies
  harness lint [<harness.json>…] [--people a,b] [--json]
                        a harness names no path, brand, person or model; exit 1 on a finding
  harness checks [<workspace>] [--json]
                        the built-in measured checks, what each reads, and each one's self-test on
                        its planted defects; with a workspace, its tools that implement checks and
                        whether each is trusted
  harness trust-tool <workspace> <tool> [--revoke]
                        a person trusts a workspace tool, at its current hash, to decide the checks
                        it implements; at a terminal only. --revoke withdraws it, from anywhere
  calibrate status <workspace> [--tool vqa] [--cadence monthly] [--json]
  calibrate due <workspace> <baton> --who <name> [--tool vqa] [--cadence monthly]
  calibrate start --request <request> --surfaces <a|b> --round <label> --out <folder>
                  [--memory-plugins claude-mem]
  calibrate score <workspace> <comparison.json> [--record] [--json]
                        calibration rounds against the owner's sealed notes (plan 15): whether
                        one is due (and an ask for it), the isolated sessions' settings and
                        prompts, and the per-layer score; only counts are kept
  changes list|due <workspace> [--json]
  changes check <workspace> [--id <change>] [--write] [--json]
  changes propose <workspace> [--db <path>] [--json]
  changes floor <workspace>
  changes stats <workspace> [--json]
  changes replay start <workspace> --change <id> --tasks <tasks.json> --out <folder>
  changes replay score <workspace> --out <folder> --owner <name> [--db <path>]
                        the change ledger (plan 16): each change's guess, tested once its window
                        ends. check runs the due tests (route, repeat, cost; a check test is left
                        to the workspace's own tool) and --write appends the verdicts; propose
                        saves them as a proposal to review, as the service does; floor prints the
                        session_floor a cost test's baseline records; stats gives metrics 22
                        (change yield) and 23 (dead-rule share), tracked, not gated
                        replay (step 6a, before the agent bridge): a held-out task set run in
                        copies before and after a change, graded blind by someone other than its
                        author; score proposes the verdict
  contract show <workspace> [--records <dir>] [--project <name>] [--surface <name>]
                [--today <YYYY-MM-DD>] [--file AGENTS.md] [--json]
  contract plan <workspace> [--records <dir>] [--today <YYYY-MM-DD>] [--file AGENTS.md]
                [--db <path>] [--json]
                        the contract section and notice block (plan 18 §3.3, L0.5): generated
                        from the typed session-rule and notice records in <dir>/session-rules and
                        <dir>/notices (<dir> is <workspace>/.sy unless --records names another),
                        never pasted text. show prints what a session on --project
                        through --surface gets at start, its token count (at most 300, X2) and
                        whether the file's section is in place or was edited by hand. plan saves
                        a proposal that places or replaces only the marked section; 'sy apply'
                        and 'sy undo' take it. Over budget is an error naming what to retire
  summaries list|check <workspace> [--json]
  summaries propose <workspace> [--folder <folder>]... [--db <file>] [--json]
                        summaries (plan 18 §5.2, L3.3): an L0 line and an L1 overview for every
                        workspace item and every folder holding one, in one _summaries.json per
                        folder, each with its source's hash. list shows each folder's entries as
                        fresh, stale, missing or orphan; check fails (exit 1) when one is stale or
                        orphan. propose saves a proposal that drafts only the stale and missing
                        ones from frontmatter, headings and first paragraphs; fresh ones are kept
  directions show <workspace> <item> [--json]
  directions show <workspace> --request \"<request>\" [--json]
  directions check <workspace> [--json]
  directions propose <workspace> [--folder <folder>]... [--db <file>] [--json]
                        directions (plan 18 §5.2, L3.4): what an agent reads, in order, for an
                        item (a path or a skill's name) or a request, each step with its file's
                        hash; what only loads before it is read at L1 from a fresh summary. show
                        prints one; check fails (exit 1) when a step in a route file
                        (_directions/<item>.json) moved, went or changed (X8); propose saves a
                        proposal that writes one small route file per skill, tool and project
  rules list <workspace> [--today <YYYY-MM-DD>] [--json]
  rules add <workspace> <id> --text <rule> --budget <tokens> --scope <workspace|project:NAME|
            surface:NAME> --ends <YYYY-MM-DD> --guess <sentence> [--pattern <slug>]
            [--notice <id>] [--device <name>] [--db <path>] [--json]
  rules review <workspace> [--today <YYYY-MM-DD>] [--device <name>] [--db <path>] [--json]
                        session rules (plan 18 §3.3, L3.8): each has a token budget, a scope and
                        an end date, and a change-ledger row the change evaluator judges it by.
                        Records live in <workspace>/.sy/session-rules. add saves one proposal: the
                        record, its ledger row and the contract section; --pattern gives the row a
                        repeat test, else only the owner can say it holds. review retires a rule
                        judged regressed or dead, and on its end date every rule not judged
                        holds; one that holds runs one more term under a new row
  filing show|add|remove <workspace> [--db <path>] [--json]
                        the filing rules: where agents file work, where context and memories go,
                        and how they know an item is done. show says how the workspace stands;
                        add saves a proposal that adds or updates them, and adds nothing where a
                        file agents read already speaks about this; remove saves a proposal that
                        takes out only what was added and not changed since
  sources list <workspace> [<source>] [--cache <dir>] [--json]
  sources connect <workspace> <kind>|auto <location> [--ref <ref>] [--today <YYYY-MM-DD>]
                  [--cache <dir>] [--db <path>] [--json]
                        connectors (plan 18 §4, L2.1): list reads what each source in
                        sources.lock holds (each item's kind, path and content hash), through a
                        read-only copy in the cache; nothing is written to the workspace. connect
                        saves a proposal that adds a source, muted, ranked last. <kind> is
                        git-repo, plugin-marketplace, skill-index, package-manifest or
                        mcp-registry; auto guesses it from the location
  sources switch <workspace> <source> on|off|follow [--category <name> | --item <key>]
  sources order <workspace> <source>... [--kind <kind> [--clear]]
  sources prefer <workspace> <source>:<key> <source>:<key>... [--note <text>] [--clear]
  sources items <workspace> [--kind <kind>] [--source <id>] [--state on|muted|off] [--live]
                [--db <file> [--stored]] [--cache <dir>] [--json]
                        one index over every source (plan 18 §5.1, L3.2), by kind: the
                        workspace's items and every source's, each with its source, its state
                        (on; muted, which is on but reaches no agent; or off) and its rank.
                        Sources are listed through their connectors into the index; --db keeps
                        it in that file, and --stored reads what the file already holds
  sources index <workspace> [--kind <kind>] [--live] [--cache <dir>] [--json]
                        switches and the order of preference (plan 18 §4.3, L2.2). Switches are
                        tags in sources.lock: no file moves. switch, order and prefer each save a
                        proposal. An item's key is its path in the source, or a marketplace
                        plugin's name. follow drops a category's or item's own switch. order names
                        every source, first used first; --kind sets one kind's own order. prefer
                        orders items that do the same job; --clear drops the list holding the one
                        named. index lists every item in order: on, off, or muted (on, but its
                        source reaches no agent); --live shows only what reaches an agent
  sources adopt <workspace> <source> <item> [--link] [--place <path>] [--cache <dir>] [--json]
  sources adopt <workspace> <source> <item> --hash <hash> [--yes <tool id>]... [--db <path>]
                        the adopt gate (plan 18 §4.3, L2.4). Without --hash it shows every file
                        the item would write, hidden text, the skill scan, the hooks, MCP servers
                        and scripts it brings, its licence, where it lands and its pin. With the
                        hash it showed, it saves one proposal; each tool needs its own --yes.
                        Hidden text stops it. An item adopted already gets an update gate
  sources mute|unmute <workspace> <source>
  sources listen <workspace> <source> <every>|off
  sources check <workspace> [--cache <dir>] [--state <file>] [--db <path>] [--json]
  sources inbox <workspace> [--read <id>] [--state <file>] [--json]
                        mute and listen (plan 18 §4.3, L2.3). A muted source reaches no agent but
                        is still listened to. mute, unmute and listen save a proposal; <every> is
                        a duration like P1D, PT6H or PT30M (once a day when unset). The tray
                        service checks each source when due; check runs every source now. A
                        change goes to the inbox; an adopted item whose source changed gets at
                        most one proposal, never a silent update, and none while muted
  sources drift <workspace> [--state <file>] [--json]
  sources drift <workspace> <source> <item> keep|put-back [--cache <dir>] [--db <path>]
                        the drift audit (plan 18 §4.5, L2.5): each adopted item against its pin.
                        A hand edit is local drift; upstream drift is what the listener saw last.
                        keep records the edit for the change evaluator; put-back rebuilds the
                        pinned bytes and puts them back. Each saves a proposal. sy check runs the
                        same audit as its sources.* checks
  catalog check|show [<persona>]|index|pin [--dir <catalog>] [--mirror <dir>] [--cache <dir>]
                [--today <YYYY-MM-DD>] [--json]
                        the starter-persona catalog (plan 18a, L6.4) in catalog/starter: check
                        tests its rules offline (public sources only, licences per offer, one
                        whole method, pins agree); show prints a persona's bundle, each item with
                        its provenance; index reads every source at its pinned commit and checks
                        each item's licence from its own files and its hash; pin reads each
                        source's branch head and rewrites catalog.lock (needs the network, or
                        --mirror with owner/repo folders)
  harness intent <workspace> [--record] [--json]
                        the intent gate: replays each workspace tool that decides checks against
                        its intent.lock.json; --record trusts each merged version whose lock holds
  harness intent-diff <before.json> <after.json> [--json]
                        a harness change's effect on the gate (tightens, loosens, changes meaning);
                        exit 1 when a loosening or change of meaning isn't in a new amendment
  harness gate <workspace> <harness> --evidence <folder> [--task <request>] [--intent <i>]
               [--mode explore|ship] [--run <id>] [--escape <reason>] [--project <baton> [--item <id>]] [--json]
                        runs the harness's checks on the evidence and writes the verdict: measured,
                        then judges, then people; the retry cap, the escape hatch, and the tamper
                        wall (only a reviewed harness is gated). Ship mode exits 1 unless it passes.
                        The run records its project: --project, else the session's work-list
                        item, else the baton that names this folder's repository
  harness decide <workspace> <run> <criterion> pass|fail [--note <n>]
                        a person's decision on one criterion, at a terminal only
  harness runs <workspace> [<run>] [--json]
                        the run records, or one run with every attempt's verdict
  harness propose <workspace> --file <proposal.json> [--json]
                        an agent's harness proposal with the plan 09 §4.1 evidence: returned when a
                        field is missing, held past the day's cap, else saved for review with the
                        engine's reach and self-interest; applying it bumps the version
  harness start <workspace> <harness> --task <request> --evidence <folder> [--session <id>]
                        opens a run for an agent session and prints its brief; the session's stop
                        hook gates it when the agent tries to finish
  harness hook stop <workspace> [--store <hub dir>]
                        Claude Code's Stop hook (JSON on stdin): a failed verdict keeps the agent
                        working with what to fix; a blocked one lets it stop and says why. Each
                        criterion it decided goes into the hub's stream as a gate event (L4.4)
  harness mcp <workspace>
                        the harness MCP server on stdio: harness_find, harness_brief, harness_open,
                        harness_gate, harness_escalate, harness_propose
  harness ci <workspace> [--list <harness-runs.json>] [--json]
                        the CI floor: gates every run the workspace lists; exit 1 unless all pass
  harness surfaces [--json] [--setup <app> <workspace>]
                        how each agent app reaches the gate, and whether it can block; --setup
                        prints the hook and MCP entries to add to that app's own settings
  harness compile <workspace> --role <id or role.json> [--dialect <d>] [--out <new folder>]
                  [--json]
                        the harness compiler (Stage H): the role's harnesses against this
                        workspace, each gap as a requirement, and the cheapest fill for each:
                        wire an existing file, or a draft in the workspace's own conventions
                        with a research brief. Writes nothing into the workspace; --out saves
                        the plan and the drafts for review. Built-in roles: design-system-lead,
                        product-designer, ux-researcher
  harness accept <workspace> --role <id or role.json> [--only r1,r3] [--db <file>] [--json]
                        the same plan as saved proposals, one per requirement, each with its
                        diff: apply them in order with sy apply, undo any with sy undo
  harness research <workspace> --role <id or role.json> [--only r1,r3] [--yes]
                   [--budget-usd <n>] [--total-usd <n>] [--model <m>] [--db <file>] [--json]
                        the reference track: the cost first; with --yes, an agent with web
                        search and fetch only writes each draft from cited, dated sources,
                        every answer is gated, and each that passes is saved as a proposal

  score <source> <output> [--source-dialect <d>] [--output-dialect <d>] [--plan <plan.json>]
        [--baseline <baseline.json>] [--scan <folder>] [--out <folder>] [--json]
                        the scorecard (Stage 3): metrics 1–8 and 13, each failed gate with the
                        files, edges or requests that differed; --out saves JSON and a page
  score --corpus T2|T4 [--out <folder>] [--json]
                        a copy import of each T2 workspace or T4 fixture, scored

  plan from <folder> --layout <file> [--name <name>] [--dialect <d>] [--out <plan.json>]
                        a folder as a workspace plan (Stage 3): every file as a copy with its
                        hash, links that stay inside, the nodes and edges the index finds
  plan check <plan.json> [--json]
                        what's wrong with a plan, if anything
  plan diff <plan.json> <folder> [--source <dir>] [--json]
                        each planned file added, changed or the same, and the folder's extras
  plan write <plan.json> <new folder> [--source <dir>] [--json]
                        write a plan into a new, empty folder, all or nothing (D103); copies
                        are read from --source and checked against their hashes

  access show <workspace> [--json]
                        Personas & access, read-only (D146): this device, the workspace's
                        identities and owner rules, the gh logins and git setup here, and gaps
  access resolve <workspace> --repo <path|owner/name> [--family claude|cursor|codex|human|*] [--json]
                        the handoff hook: which identity, account and credential route a repo
                        gets, from the workspace's own resolver. Never a token. Exits 0 ready,
                        1 refused by a wall, 2 undetermined, 3 the account isn't signed in here
  status [--repo <folder>]... [--access <dir>] [--json]
                        Watch (Stage 4): what's wrong with this device's accounts and setup:
                        gh sign-ins and token expiry, the active account, where git gets
                        github.com's token, commit identity, leftover shell blocks, the clock,
                        disk encryption, the access policy and process. Looks only, never a
                        token. Exits 0 when nothing is high or critical, 1 otherwise
  doctor [same flags]   the same, with each fix and what was and wasn't checked
  git-credential get|store|erase
                        git's door (Stage 4): asks the access process for the repo's identity's
                        credential; a refusal answers quit=1 so git tries nothing else
  gh [--shim-dir <dir>] -- <gh args>
                        the gh stand-in: runs the real gh with GH_TOKEN for that command only,
                        or refuses and runs nothing. gh auth, --version and --help pass through
  ssh <what git passes>
                        git's SSH command (Stage 4), set for the hosts the rules route: asks the
                        access process which identity owns the repo, then runs ssh offering only
                        that identity's key (its public key at <access>/ssh/<identity>.pub; the
                        private key stays in your SSH agent). Takes only git's own commands
  run -- <command>      runs a command with references in its environment, such as
                        JIRA_API_TOKEN=sy://jira-employer/token, replaced by that identity's
                        token, if the rules give that identity here. One refusal runs nothing
  as <identity> -- <command>
                        runs one command as another identity (GH_TOKEN and GITHUB_TOKEN), for
                        this folder's repo: a person's override, through sy-access. It asks you
                        to confirm with Touch ID or your password every time, is logged, and
                        never crosses a wall. Refused in an agent's shell
  explain [<repo URL | folder>] [--service <name> | --default] [--device <id>] [--json]
                        which identity the access process would give, and why, step by step,
                        from its own policy (the current folder when nothing is named). Hands
                        out nothing and logs nothing
  mcp <service> [--surface <id>]
                        the gateway's relay (Stage 4): an agent app runs it as a local MCP
                        server; the access process picks the identity for this folder's repo,
                        holds the token, applies the tool policy and talks to the real server
  access doors [--apply | --uninstall]
                        installing git's helper, the gh stand-in, and from the access policy
                        each repo's commit identity and sy ssh (Stage 4): with no flag, the
                        changes it would make, writing nothing; --apply makes them, each backed
                        up and recorded; --uninstall puts every byte back. Refused in an agent's
                        shell: only a person installs or removes them
  access surfaces [--workspace <folder>] [--project <folder>] [--apply | --uninstall]
                        the gateway's entries in each agent app's MCP config (Stage 4 item 13),
                        and with --workspace, Synapse's own sy-health server for that workspace
                        (D194). With --project, that project's own configs (.mcp.json…) instead,
                        only the services its repo's routes cover; a config git tracks is left
                        alone, and one Synapse writes is kept out of git (D201). Installs
                        listed in instances.toml get only their persona's services (D204). With no flag,
                        the changes it would make; --apply makes them, backed up and recorded;
                        --uninstall takes them out
  sealed init <persona> --key <age1…>...
  sealed set <persona> <node.field> --identity <key file>   (the value on stdin)
  sealed remove <persona> <node.field> --identity <key file>
  sealed list [<persona>]
  sealed slots <file>
  sealed sweep <workspace> --identity <key file>
                        sealed facts (Stage 4 item 15, D207): each persona's sensitive values,
                        encrypted in the app's data folder, never in git. init makes a persona's
                        store, opened by each --key given (the device key, a recovery key); set
                        reads a value from stdin and never prints it; list and slots name slots
                        and stand-ins only; sweep lists every file and line in a workspace where
                        a sealed value sits in plain text (A10). All but list and slots are
                        refused in an agent's shell. Take --sealed <dir> for another folder
  access hosted [--done <item> | --on <item>] [--json]
                        the hosted surfaces checklist (Stage 4 item 13, D200): claude.ai's and
                        ChatGPT's own connectors for the services the gateway routes, and each
                        cloud environment in hosted.toml, with its repos, their personas and the
                        GitHub connection each needs, and a reminder date per item. --done
                        records that you checked an item today (a connector: it's off); --on
                        records a connector that's still on. Refused in an agent's shell
  uninstall [--apply] [--json]
                        everything Synapse wrote outside its folders (Stage 4 item 11, D208): the
                        doors, its MCP entries in agent apps (user and project configs) and the
                        workspace's rules and skills the app placed. With no flag, the list,
                        newest first; --apply turns off \"Keep these tools in every agent app\",
                        then undoes each write, newest first, byte for byte where nothing else
                        changed the file. Refused in an agent's shell
  access check <policy.toml> [--json]
                        the access policy's checks (Stage 4): the schema, references, two
                        equally specific rules, routes a wall always refuses, unreachable
                        identities. Exits 0 clean or warnings only, 1 errors
  access explain <policy.toml> (--url <repo URL> | --service <name> | --default)
                 [--repo <folder>] [--remote <url>]... [--device <id>] [--surface <id>]
                 [--as <identity>] [--json]
                        the rule tester: each step of a decision (context, class, rule,
                        walls, limits) and the identity released or why not. Hands out
                        nothing. --device defaults to the policy's device for this hostname.
                        Exits 0 released, 1 refused
  setup request <workspace> <installer>[=ARG] --why <text> [--uninstall] [--from <app>] [--json]
                        ask the app to run one of the workspace's installers (D147). It runs
                        nothing: the app previews it, then you approve it there, or a standing
                        permission you gave for that installer runs it
  setup status <workspace> [--json]
                        the installers, the pinned rules, waiting requests, permissions, runs
  setup <app> <workspace> [--apply | --uninstall] [--installs <dir>] [--json]
                        wire an agent app to Synapse (L5.2): its hooks run `sy prime` at each
                        session start and keep the session registered; Claude Code is enforced,
                        Codex and Cursor advised, apps with no hooks advised through their rules.
                        Shows the plan, with the MCP entry and contract section's state, and
                        writes nothing; --apply writes it (a person's shell only), --uninstall
                        takes Synapse's hooks out, byte for byte while the file is as left
  setup detected <workspace> [--only <app,app>] [--skip <app,app>] [--apply [--expect <id>]]
                 [--installs <dir>] [--json]
                        find the agent apps installed here (L6.1), say how each was found and
                        whether it's enforced or advised, and plan wiring them all at once, as
                        `sy setup <app>` does for one. Writes nothing; --apply writes the whole
                        plan (a person's shell only), and nothing if a file changed since the
                        plan or the plan id isn't --expect's
  setup git <repo> [--apply | --uninstall] [--store <dir>] [--installs <dir>] [--json]
                        the commit guard (L5.6): a block in the repo's pre-commit and commit-msg
                        hooks. A commit staging a file paused for its session stops, and so does
                        one with a stale lease trailer; the hard stop for advised apps (D266).
                        Shows the plan; --apply writes it (a person's shell only)
  prime <app> <workspace> [--hook] [--session <id>] [--project <name>] [--store <dir>]
                        what a session hears at start: registers it with the hub, prints the
                        notices for its project and app not yet seen, and marks them seen.
                        --hook reads the app's hook input on stdin. Always exits 0: without
                        the hub, the session goes on

  sessions check [<repo>] [--base <branch>] [--days <n>] [--json]
                        where work is happening in a repo and what would collide (plan 13, W0):
                        every worktree and each recent remote branch no worktree holds, with
                        one file changed in two places, a base that moved under changed files,
                        and one decision number added twice. Read-only; exits 1 on a collision
  sessions begin [--dir <path>] [--id <id>] [--surface <app>] [--agent <name>] [--model <m>]
                 [--item <id> --checklist <file> | --github <owner/repo>] [--pr <ref>] [--json]
                        register a session (W1) and print its id; heartbeat <id> [--attended]
                        keeps its claims, end <id> releases them; list [<repo>] shows them
  sessions item <id> <item> --checklist <file> | --github <owner/repo>
                        the work-list item a session is on: the score then counts how many open
                        items wait on it (critical path) and whether its goal is the current one
  sessions claim <id> item|paths|branch|main|baton [<value>…]
                        hold something. A conflict with a live session's claim is refused, with
                        who would continue and why; exits 1. release <id> [<kind>] lets go
  sessions reserve <repo> <file> [--prefix D] [--id <session>]
                        the next free number in a file, counting every place's additions and
                        what's already reserved (D for decisions)
  sessions check-paths <id> <path>…
                        may this session write these? The lower-scored of two places writing one
                        file is paused, with the deciding factor; exits 1 when one is paused
  sessions pin|unpin <id>
                        put a session first, or not: a person's word, at a terminal only
  sessions ledger [--all] [--json]
                        the hub's history in git (L5.1): what every session began, claimed,
                        released and had paused, newest last. Writes any entries still waiting
                        first. Shows the last 50 unless --all
  sessions events [--since <n>] [--follow] [--json]
                        the hub's event stream (L5.8): this machine's events after number n
                        (0 for all), in order, each with its family. --follow keeps waiting for
                        new ones, one JSON line each with --json. Local only: every repository
                        shows here; the persona walls apply when events leave the machine
  sessions lease take <session> <kind> <path> [--shared] [--for <seconds>] [--json]
                        lease an item (<kind> skill, rule, baton…), a pattern or a branch, for
                        900 s unless --for. A clash is refused with who would continue on the
                        score and why; exits 1. renew <lease>, release <lease>, release-all
                        <session>, list [--json] (with contested pairs, scored)
  sessions guard pre-commit [--staged-z] | commit-msg <file>
                        the commit guard's checks, run by the hooks `sy setup git` places. Exits 1
                        to stop the commit; fails open
  sessions watch [on|off <app>] [--json]
                        look once at the session logs of apps with no hooks (L5.3): Claude Code,
                        Codex and Cursor. Only who, where and when is kept, never a prompt; a
                        session seen there is begun or renewed. on|off switches one app
  sessions handoff offer <session> --to <app> --next <text> [--to-session <id>]
                 [--last <text>] [--blocked <text>] [--pass <lease>,…] [--let-go <lease>,…]
                 [--project <name>] [--baton <path> --root <workspace> [--db <file>]] [--json]
                        hand a session's work to another app (L5.7): the baton's Live handoff
                        fields as a proposal saved for review, a ready prompt, and a notice for
                        the other live sessions. Leases named in --pass wait for the next
                        session; --let-go ones are released now. accept <handoff> --id
                        <session> takes it over and passes the leases (a new grant each);
                        cancel <handoff> [--why <text>]; list shows them; notices --id
                        <session> prints the handoff notices that session hasn't seen
  sessions tree [<repo>] [--json]
                        the family tree (L5.7): which session started, forked, opened a side
                        chat from or took over from which, across apps, with offered handoffs
  sessions link <session> <parent> fork|side-chat|took-over [--via <text>]
                        record where a session began; a parent is set once
  work list|next <workspace> <baton> [--github owner/repo] [--json]
                        a project's work list (plan 13, W2): its checklist beside the baton, or
                        a repository's open issues through gh. Each item with what it waits on
                        and how many wait on it; next is what's ready to start. Exits 1 when the
                        checklist has an error (a loop, a repeated id)
  work add <workspace> <baton> --title \"<line>\" [--id <id>] [--goal <id>] [--needs a,b]
           [--priority <n>] [--ask <who>]
                        a proposal adding an item, placed after what it needs, then by goal,
                        priority and age. Saved for review; sy apply writes it
  work view <workspace> <baton> [--github owner/repo]
                        a proposal bringing the baton's next-items view up to date. The baton
                        needs the view's two marker lines once; the message says which
  asks list <workspace> <baton> [--open] [--json]
                        a project's open questions (plan 14, A0): asks.md beside the baton, each
                        a decide, answer, do or wait ask with who answers and how long it's been
                        open. Checks ids, kinds, dates, stale asks, answers with no words, drops
                        with no reason, blocks= against the checklist, and each reference's file
                        and anchor. Exits 1 on an error
  asks check <workspace> <baton> [--json]
                        only the problems (plan 14 §12.5), including links and refs= to files
                        that aren't there or anchors they lack. Exits 1 on any problem
  asks add <workspace> <baton> --question \"<line>\" --kind decide|answer|do|wait --who <name>
           [--id <id>] [--from <session>] [--blocks a,b] [--refs \"path#anchor | path\"] [--options \"a | b\"] [--rec \"<line>\"]
                        a proposal filing an ask at the end of the file. Saved for review
  asks answer <workspace> <baton> <id> --answer \"<words>\" --by <name> [--via <how>]
                        a proposal recording the answer word for word. Only the ask's who may
                        answer: an agent passes that person's own words with --by them and
                        --via session:<id>. --via defaults to cli
  asks drop <workspace> <baton> <id> --reason \"<line>\" --by <name>
                        a proposal dropping an ask, with its reason; it stays in the file
  asks view <workspace> <baton>
                        a proposal bringing the baton's open-asks view up to date (A1): up to
                        seven asks that need a person, those blocking work first, then the
                        oldest. The baton needs the view's two marker lines once
  asks copy <workspace> <baton> [--dry-run]
                        copies the open asks to GitHub (plan 14 §6, A3), once copies are on: the
                        asks header names copies=\"github:owner/name\" (and logins=\"sean=snds\").
                        A decide or answer ask becomes a Discussions Q&A thread, a do ask an
                        issue; wait asks aren't copied. No Discussions: no copy, and it says so.
                        This publishes the questions there. Then a proposal links each copy
                        (copy=). --dry-run lists what it would copy and calls nothing
  asks sync <workspace> <baton>
                        reads each copy back: the answer marked on a discussion, or the comment
                        the ask's who closed an issue with. Only who's words count; anything
                        else is reported. A proposal records them, via=github
  sessions hooks        the Claude Code hook entries to paste into its settings (not written, D142);
                        sessions hook <event> [--surface <app>] is what they run (`sy setup`
                        writes them). Every hook fails open. PreToolUse and Stop log their
                        decision in the hub's stream, with the harness run the session is in
                        (--runs <dir>, else the working folder's run store; L4.4)
                        All of them take --store <dir> for another registry folder

Options:
  --version   print the version
  --help      print this help";

/// Runs the command line and returns (exit code, text for stdout or stderr).
fn run(args: &[String]) -> (u8, String) {
    match args.first().map(String::as_str) {
        Some("index") => index(&args[1..]),
        Some("route") => route(&args[1..]),
        Some("routing") => routing(&args[1..]),
        Some("check") => check(&args[1..]),
        Some("health") => health(&args[1..]),
        Some("tool") => tool(&args[1..]),
        Some("names") => names(&args[1..]),
        Some("facts") => facts(&args[1..]),
        Some("sealed") => sealed(&args[1..]),
        Some("propose") => propose(&args[1..]),
        Some("apply") => apply_saved(&args[1..]),
        Some("undo") => undo_saved(&args[1..]),
        Some("proposals") => proposals(&args[1..]),
        Some("surfaces") => surfaces(&args[1..]),
        Some("plan") => plan(&args[1..]),
        Some("import") => import(&args[1..]),
        Some("cleanup") => cleanup_cli::run(&args[1..]),
        Some("score") => score(&args[1..]),
        Some("create") => create(&args[1..]),
        Some("registry") => registry_cmd(&args[1..]),
        Some("harness") => harness(&args[1..]),
        Some("access") => access(&args[1..]),
        Some(cmd @ ("status" | "doctor")) => watch(cmd, &args[1..]),
        Some("git-credential") => git_credential(&args[1..]),
        Some("gh") => gh_door(&args[1..]),
        Some("ssh") => ssh_door(&args[1..]),
        Some("run") => run_door(&args[1..]),
        Some("as") => as_door(&args[1..]),
        Some("explain") => explain(&args[1..]),
        Some("uninstall") => uninstall_all(&args[1..]),
        Some("mcp") => mcp_relay(&args[1..]),
        Some("linear-mirror") => linear_mirror(&args[1..]),
        Some("setup") => setup(&args[1..]),
        Some("prime") => prime(&args[1..]),
        Some("sessions") => sessions(&args[1..]),
        Some("work") => work(&args[1..]),
        Some("asks") => asks(&args[1..]),
        Some("calibrate") => calibrate(&args[1..]),
        Some("changes") => changes(&args[1..]),
        Some("contract") => contract(&args[1..]),
        Some("sources") => sources(&args[1..]),
        Some("catalog") => catalog(&args[1..]),
        Some("rules") => rules(&args[1..]),
        Some("filing") => filing(&args[1..]),
        Some("summaries") => summaries_cmd(&args[1..]),
        Some("directions") => directions_cmd(&args[1..]),
        Some("--version") | Some("-V") => (
            0,
            format!(
                "sy {} (model {})",
                env!("CARGO_PKG_VERSION"),
                sy_model::MODEL_VERSION
            ),
        ),
        None | Some("--help") | Some("-h") => (0, USAGE.to_owned()),
        Some(other) => (
            2,
            format!("sy: '{other}' isn't available yet. Run 'sy --help' for the plan."),
        ),
    }
}

/// The value after `--name`, if given.
fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// `sy index <workspace> --layout <file> [--db <file>] [--json]`. The index lives in the app's data
/// folder unless --db names another file. The layout comes from --layout until workspaces carry a
/// workspace.json.
/// Opens the index for `<workspace> --layout <file> [--db <file>]`, as `index` and `check` take
/// them. The error is (exit code, message), prefixed with the command's name.
fn open_index(
    cmd: &str,
    args: &[String],
) -> Result<(sy_index::Index, std::path::PathBuf), (u8, String)> {
    let Some(root) = args.first().filter(|a| !a.starts_with("--")) else {
        return Err((
            2,
            format!("sy {cmd}: name the workspace folder. Run 'sy --help'."),
        ));
    };
    let root = std::path::Path::new(root);
    // A layout file, or a dialect's built-in layout (Stage 3: `--dialect wsx` composes wsx's).
    let layout = match (flag(args, "--layout"), flag(args, "--dialect")) {
        (Some(layout_file), _) => std::fs::read_to_string(layout_file)
            .map_err(|e| e.to_string())
            .and_then(|t| sy_model::layout::Layout::from_json(&t))
            .map_err(|e| {
                (
                    2,
                    format!("sy {cmd}: can't read the layout {layout_file}: {e}"),
                )
            })?,
        (None, Some(d)) => {
            sy_plan::dialect::layout(d).map_err(|e| (2, format!("sy {cmd}: {e}")))?
        }
        // F2: the workspace's own workspace.json, when it carries one.
        (None, None) => match workspace_layout(root) {
            Some(Ok(l)) => l,
            Some(Err(e)) => {
                return Err((
                    2,
                    format!(
                        "sy {cmd}: can't read {}/workspace.json: {e}",
                        root.display()
                    ),
                ));
            }
            None => {
                return Err((
                    2,
                    format!(
                        "sy {cmd}: {} has no workspace.json, so name its layout: --layout <file> or --dialect <name>",
                        root.display()
                    ),
                ));
            }
        },
    };
    let db = match flag(args, "--db") {
        Some(p) => std::path::PathBuf::from(p),
        None => sy_index::Index::default_path(root).ok_or_else(|| {
            (
                2,
                format!("sy {cmd}: can't find the folder {}", root.display()),
            )
        })?,
    };
    let ix = sy_index::Index::open(&db, root, layout).map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    Ok((ix, db))
}

/// The layout in `<root>/workspace.json`: None when there's no such file (F2).
fn workspace_layout(root: &std::path::Path) -> Option<Result<sy_model::layout::Layout, String>> {
    let text = std::fs::read_to_string(root.join("workspace.json")).ok()?;
    Some(sy_model::layout::Layout::from_json(&text))
}

fn index(args: &[String]) -> (u8, String) {
    let (mut ix, db) = match open_index("index", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    // `--changed <path>` (repeatable): update just those files, as the app's file watcher does.
    let changed: Vec<&str> = args
        .iter()
        .enumerate()
        .filter(|(_, a)| *a == "--changed")
        .filter_map(|(i, _)| args.get(i + 1).map(String::as_str))
        .collect();
    let result = (|| -> sy_index::index::Result<_> {
        let report = if changed.is_empty() {
            ix.refresh()?
        } else {
            ix.update_paths(&changed)?
        };
        let coverage = ix.coverage()?;
        let invalid = ix.invalid_frontmatter()?;
        let nested = ix.nested_repos()?;
        Ok((report, coverage, invalid, nested))
    })();
    let (r, c, invalid, nested) = match result {
        Ok(x) => x,
        Err(e) => return (1, format!("sy index: {e}")),
    };
    if args.iter().any(|a| a == "--json") {
        let json = format!(
            "{{\"db\":{:?},\"seen\":{},\"parsed\":{},\"unchanged\":{},\"removed\":{},\"moved\":{},\"millis\":{},\"files\":{},\"typed\":{},\"excluded\":{},\"unknown\":{},\"frontmatter\":{},\"frontmatter_invalid\":{},\"edges\":{},\"links\":{},\"nested_repos\":{}}}",
            db.display().to_string(),
            r.seen,
            r.parsed,
            r.unchanged,
            r.removed,
            r.moved.len(),
            r.millis,
            c.files,
            c.typed,
            c.excluded,
            c.unknown,
            c.markdown_with_frontmatter,
            c.frontmatter_invalid,
            c.edges,
            c.links,
            c.nested_repos
        );
        return (0, json);
    }
    let mut out = format!(
        "Indexed {} files in {} ms: {} read, {} unchanged, {} removed, {} moved.\n\
         Coverage: {} typed, {} excluded, {} unknown ({:.1}% accounted for).\n\
         Frontmatter: {} files, {} invalid. Edges: {}. Links: {}.\nIndex: {}",
        r.seen,
        r.millis,
        r.parsed,
        r.unchanged,
        r.removed,
        r.moved.len(),
        c.typed,
        c.excluded,
        c.unknown,
        100.0 * (c.typed + c.excluded) as f64 / c.files.max(1) as f64,
        c.markdown_with_frontmatter,
        c.frontmatter_invalid,
        c.edges,
        c.links,
        db.display()
    );
    for (path, why) in invalid {
        out.push_str(&format!("\n  invalid frontmatter: {path}: {why}"));
    }
    for path in nested {
        out.push_str(&format!("\n  nested repository, not indexed (a separate project; it belongs in Projects): {path}"));
    }
    (0, out)
}

/// The workspace's saved proposals: in the app's data folder beside the index (`<index>.proposals`),
/// or beside the file `--db` names.
fn open_store(
    cmd: &str,
    args: &[String],
) -> Result<(PathBuf, sy_write::store::Store), (u8, String)> {
    let Some(root) = args.first().filter(|a| !a.starts_with("--")) else {
        return Err((
            2,
            format!("sy {cmd}: name the workspace folder. Run 'sy --help'."),
        ));
    };
    let root = PathBuf::from(root);
    let db = match flag(args, "--db") {
        Some(p) => PathBuf::from(p),
        None => sy_index::Index::default_path(&root).ok_or_else(|| {
            (
                2,
                format!("sy {cmd}: can't find the folder {}", root.display()),
            )
        })?,
    };
    Ok((
        root,
        sy_write::store::Store::at(&db.with_extension("proposals")),
    ))
}

/// Now, with this device's offset, for a saved proposal's `created`.
fn now() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// `sy health mcp|prompt` (D194): Health's issues for a connected agent, and the fix it hands back
/// checked by Synapse and saved for review.
fn health(args: &[String]) -> (u8, String) {
    let sub = args.first().map(String::as_str);
    let rest = args.get(1..).unwrap_or_default();
    let pos = positionals(rest, &["--dialect", "--db", "--layout"]);
    let Some(root) = pos.first() else {
        return (
            2,
            "sy health: name the workspace folder. Run 'sy --help'.".to_owned(),
        );
    };
    let rootp = std::path::Path::new(root);
    if sub == Some("mcp") {
        use std::io::IsTerminal;
        let name = sy_access::surfaces::name(sy_access::surfaces::HEALTH);
        // A person at a terminal gets the server itself, as before.
        let start = if std::io::stdin().is_terminal() {
            tool_lists::Start::Now
        } else {
            tool_lists::decide(&name, &[rootp.to_path_buf()], &tool_lists::chat_folders())
        };
        let tool_lists::Start::Wait(about) = start else {
            return match health_mcp(rest, std::io::stdin().lock(), std::io::stdout().lock()) {
                Ok(()) => (0, String::new()),
                Err(e) => e,
            };
        };
        let rest = rest.to_vec();
        standby::serve(
            &name,
            about
                .as_deref()
                .unwrap_or("Workspace health: its open issues, and fixes handed back for review."),
            standby::stdin_lines(),
            std::io::stdout().lock(),
            std::sync::Arc::new(move |app, out| {
                let input = std::io::BufReader::new(standby::Input::new(app));
                health_mcp(&rest, input, out).map_err(|(_, e)| e)
            }),
        );
        return (0, String::new());
    }
    let (ix, db, _) = match health_index(rest, rootp) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let layout = ix.layout().clone();
    drop(ix);
    match sub {
        Some("prompt") => {
            let Some(id) = pos.get(1) else {
                return (
                    2,
                    "sy health prompt: name the issue's id (sy check --json lists them)".to_owned(),
                );
            };
            let mut ix = match sy_index::Index::open(&db, rootp, layout.clone()) {
                Ok(ix) => ix,
                Err(e) => return (1, format!("sy health prompt: {e}")),
            };
            if let Err(e) = ix.refresh() {
                return (1, format!("sy health prompt: {e}"));
            }
            let report = match sy_check::run(&ix) {
                Ok(r) => r,
                Err(e) => return (1, format!("sy health prompt: {e}")),
            };
            match sy_plan::handoff::find(&report, id) {
                Some(i) => (0, sy_plan::handoff::prompt(rootp, id, i)),
                None => (1, format!("sy health prompt: no open issue {id}")),
            }
        }
        _ => (
            2,
            "sy health: mcp <workspace> or prompt <workspace> <id>. Run 'sy --help'.".to_owned(),
        ),
    }
}

/// The workspace's index, in its own dialect unless one is named, as the app picks it; and where
/// Health's proposals are kept.
fn health_index(
    args: &[String],
    root: &std::path::Path,
) -> Result<(sy_index::Index, std::path::PathBuf, sy_write::store::Store), (u8, String)> {
    let mut with_dialect = args.to_vec();
    if flag(args, "--dialect").is_none() && flag(args, "--layout").is_none() {
        with_dialect.extend([
            "--dialect".to_owned(),
            sy_plan::dialect::detect(root).dialect,
        ]);
    }
    let (ix, db) = open_index("health", &with_dialect)?;
    let store = sy_write::store::Store::at(&db.with_extension("proposals"));
    Ok((ix, db, store))
}

/// Health's MCP server on `input` and `output`, for the workspace `args` starts with.
fn health_mcp(
    args: &[String],
    input: impl std::io::BufRead,
    output: impl std::io::Write,
) -> Result<(), (u8, String)> {
    let pos = positionals(args, &["--dialect", "--db", "--layout"]);
    let root = std::path::Path::new(pos.first().map_or("", |r| r.as_ref()));
    let (ix, db, store) = health_index(args, root)?;
    let layout = ix.layout().clone();
    drop(ix);
    sy_plan::handoff::HealthMcp {
        root,
        layout: &layout,
        db: &db,
        store: &store,
        now,
    }
    .serve(input, output)
    .map_err(|e| (1, format!("sy health mcp: {e}")))
}

/// The checks' report, with the tools' runs when `--tools` is given.
fn check_report(ix: &sy_index::Index, args: &[String]) -> Result<sy_check::CheckReport, String> {
    let mut report = sy_check::run(ix).map_err(|e| e.to_string())?;
    // F4: a registry that no longer matches its skills routes their old triggers, silently.
    if let Ok(sy_plan::registry::Plan::Stale { changed, .. }) = sy_plan::registry::plan(ix.root())
        && ix.root().join(sy_plan::registry::REGISTRY).is_file()
    {
        report.issues.push(sy_check::Issue {
            check: "skills.registry-stale".to_owned(),
            severity: sy_check::Severity::Medium,
            category: "broken-chain".to_owned(),
            nodes: vec![sy_plan::registry::REGISTRY.to_owned()],
            count: 1,
            line: None,
            summary: format!(
                "The skills registry doesn't match the skills' frontmatter, so routing uses the old triggers for {}.",
                changed.join(", ")
            ),
            fix: "Run 'sy registry build <workspace>' and apply its proposal.".to_owned(),
            fix_kind: "mechanical".to_owned(),
        });
        report.issues.sort_by(|a, b| {
            (a.severity, &a.check, &a.nodes).cmp(&(b.severity, &b.check, &b.nodes))
        });
    }
    if args.iter().any(|a| a == "--tools") {
        let policy = sy_check::tools::Policy {
            allow_write: false,
            trusted: true,
            minimal_env: false,
        };
        let (issues, _) = sy_check::run_tools(ix, policy).map_err(|e| e.to_string())?;
        report.issues.extend(issues);
        report.issues.sort_by(|a, b| {
            (a.severity, &a.check, &a.nodes).cmp(&(b.severity, &b.check, &b.nodes))
        });
    }
    Ok(report)
}

/// `sy registry build <workspace> [--check] [--json]` (F4).
fn registry_cmd(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let (Some("build"), Some(ws)) = (
        args.first().map(String::as_str),
        args.get(1).filter(|a| !a.starts_with("--")),
    ) else {
        return (
            2,
            "usage: sy registry build <workspace> [--check] [--json]".to_owned(),
        );
    };
    let root = std::path::Path::new(ws);
    let plan = match sy_plan::registry::plan(root) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy registry: {e}")),
    };
    match plan {
        sy_plan::registry::Plan::Current => (0, "The registry matches the skills.".to_owned()),
        sy_plan::registry::Plan::NotOurs(why) => (2, format!("sy registry: {why}")),
        sy_plan::registry::Plan::Stale { text, changed } => {
            if args.iter().any(|a| a == "--check") {
                return (
                    1,
                    format!(
                        "The registry is stale for {}. Run 'sy registry build {ws}'.",
                        changed.join(", ")
                    ),
                );
            }
            let path = sy_plan::registry::REGISTRY;
            let before = std::fs::read(root.join(path)).unwrap_or_default();
            let p = sy_write::Proposal {
                title: "Rebuild the skills registry from the skills' frontmatter".to_owned(),
                why: format!("The registry no longer matched: {}.", changed.join(", ")),
                changes: vec![sy_write::Change::new(path, before, text.into_bytes())],
            };
            let rest: Vec<String> = args[1..].to_vec();
            save_and_show("registry", &rest, &p, json)
        }
    }
}

/// What `--fix` did, for the report.
#[derive(serde::Serialize)]
struct FixSummary {
    proposal: Option<String>,
    files: Vec<String>,
    fixed: Vec<(String, String)>,
    left: Vec<sy_check::fixes::Left>,
}

/// `--fix`: the checks' mechanical fixes as one proposal, saved, shown and applied.
fn fix(
    ix: &mut sy_index::Index,
    args: &[String],
    report: &sy_check::CheckReport,
    json: bool,
) -> Result<FixSummary, (u8, String)> {
    let err = |e: String| (1, format!("sy check: {e}"));
    let snap = sy_check::Snapshot::read(ix).map_err(|e| err(e.to_string()))?;
    let rules = sy_write::linter::Rules::load(&snap.root);
    let f = sy_check::fixes::fixes(&snap, &report.issues, &rules);
    let mut summary = FixSummary {
        proposal: None,
        files: f.proposal.changes.iter().map(|c| c.path.clone()).collect(),
        fixed: f.fixed,
        left: f.left,
    };
    if f.proposal.changes.is_empty() {
        return Ok(summary);
    }
    let (_, store) = open_store("check", args)?;
    let mut saved = store.save(&f.proposal, &now()).map_err(err)?;
    if !json {
        print!("{}", f.proposal.diff());
    }
    let done =
        sy_write::apply(&snap.root, &f.proposal, sy_write::proposal::QUIET).map_err(|e| {
            (
                1,
                format!(
                    "sy check: nothing written: {e}. The fixes are saved as proposal {}.",
                    saved.id
                ),
            )
        })?;
    saved.state = sy_write::store::State::Applied;
    saved.written = done.written.iter().map(|c| c.path.clone()).collect();
    saved.created_dirs = done.created_dirs.clone();
    store.update(&saved).map_err(err)?;
    summary.proposal = Some(saved.id);
    ix.refresh().map_err(|e| err(e.to_string()))?;
    Ok(summary)
}

/// `sy check <workspace> --layout <file> [--db <file>] [--json] [--all] [--tools] [--fix]`:
/// refreshes the index, then runs the built-in checks. Exits 1 when a critical or high issue is
/// found. `--fix` first applies the mechanical fixes as one proposal (undo restores them), then
/// reports what is left.
fn check(args: &[String]) -> (u8, String) {
    let (mut ix, _) = match open_index("check", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if let Err(e) = ix.refresh() {
        return (1, format!("sy check: {e}"));
    }
    let json = args.iter().any(|a| a == "--json");
    let mut report = match check_report(&ix, args) {
        Ok(r) => r,
        Err(e) => return (1, format!("sy check: {e}")),
    };
    let mut fixed = None;
    if args.iter().any(|a| a == "--fix") {
        match fix(&mut ix, args, &report, json) {
            Ok(summary) => fixed = Some(summary),
            Err(e) => return e,
        }
        report = match check_report(&ix, args) {
            Ok(r) => r,
            Err(e) => return (1, format!("sy check: {e}")),
        };
    }
    let blocking = report
        .issues
        .iter()
        .any(|i| i.severity <= sy_check::Severity::High);
    let code = u8::from(blocking);
    if json {
        let value = match &fixed {
            Some(f) => serde_json::json!({"fix": f, "report": report}),
            None => serde_json::to_value(&report).unwrap_or_default(),
        };
        let json = serde_json::to_string_pretty(&value).unwrap_or_default();
        if code != 0 {
            println!("{json}");
            return (code, "sy check: found critical or high issues".to_owned());
        }
        return (0, json);
    }
    let mut out = String::new();
    if let Some(f) = &fixed {
        let ws = args.first().map_or("<workspace>", String::as_str);
        out.push_str(&match &f.proposal {
            Some(id) => format!(
                "Fixed {} issues in {} files (proposal {id}). Undo: sy undo {ws} {id}\n",
                f.fixed.len(),
                f.files.len()
            ),
            None => "Nothing to fix automatically.\n".to_owned(),
        });
        let mut later = 0;
        for l in &f.left {
            if sy_check::fixes::FIXABLE.contains(&l.check.as_str()) {
                out.push_str(&format!(
                    "  left for review: {} {}: {}\n",
                    l.check, l.path, l.why
                ));
            } else {
                later += 1;
            }
        }
        if later > 0 {
            out.push_str(&format!(
                "  {later} other issues have mechanical fixes that the migration or a later pass makes.\n"
            ));
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    for i in &report.issues {
        *counts.entry(i.severity).or_insert(0usize) += 1;
    }
    let summary: Vec<String> = counts
        .iter()
        .map(|(s, n)| format!("{n} {s:?}").to_lowercase())
        .collect();
    out.push_str(&format!(
        "Checked {} files: {}.{}",
        report.files,
        if summary.is_empty() {
            "no issues".to_owned()
        } else {
            summary.join(", ")
        },
        if report.migrated {
            ""
        } else {
            " Not migrated yet: model v1 rules are grouped as \"migration pending\" (D88)."
        }
    ));
    let all = args.iter().any(|a| a == "--all");
    let limit = if all { usize::MAX } else { 40 };
    for i in report.issues.iter().take(limit) {
        let place = match i.nodes.as_slice() {
            [one] => one.clone(),
            many => format!(
                "{} files, e.g. {}",
                i.count,
                many.first().cloned().unwrap_or_default()
            ),
        };
        out.push_str(&format!(
            "\n  {:?} {} {place}: {}",
            i.severity, i.check, i.summary
        ));
    }
    if report.issues.len() > limit {
        out.push_str(&format!(
            "\n  … {} more (--all shows every issue)",
            report.issues.len() - limit
        ));
    }
    // A failing check exits 1, with the report on stdout so it can still be read or piped.
    if code != 0 {
        println!("{out}");
        return (code, "sy check: found critical or high issues".to_owned());
    }
    (0, out)
}

/// The arguments that aren't flags or flag values.
fn positionals<'a>(args: &'a [String], with_value: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if with_value.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.as_str());
        }
    }
    out
}

/// The tools in a refreshed index, with issues for manifests that don't parse.
fn load_tools(
    cmd: &str,
    args: &[String],
) -> Result<(sy_check::Snapshot, Vec<sy_check::tools::Tool>), (u8, String)> {
    let (mut ix, _) = open_index(cmd, args)?;
    ix.refresh().map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    let snap = sy_check::Snapshot::read(&ix).map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    let schemas = sy_model::schema::Schemas::load().map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    let (tools, broken) = sy_check::tools::discover(&snap, &schemas);
    for b in &broken {
        eprintln!("warning: {}: {}", b.nodes[0], b.summary);
    }
    Ok((snap, tools))
}

/// `sy tool list|run …`
fn tool(args: &[String]) -> (u8, String) {
    match args.first().map(String::as_str) {
        Some("list") => tool_list(&args[1..]),
        Some("run") => tool_run(&args[1..]),
        _ => (
            2,
            "sy tool: use 'tool list <workspace> --layout <file>' or 'tool run <workspace> <tool> [<run>] --layout <file>'. Run 'sy --help'.".to_owned(),
        ),
    }
}

fn tool_list(args: &[String]) -> (u8, String) {
    let (_, tools) = match load_tools("tool list", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let json = args.iter().any(|a| a == "--json");
    let mut rows = Vec::new();
    let mut out = format!("{} tools with manifests.", tools.len());
    for t in &tools {
        let m = &t.manifest;
        let runs: Vec<serde_json::Value> = t
            .runs()
            .into_iter()
            .filter_map(|r| {
                let (safety, network, output, timeout) = t.traits(r)?;
                Some(serde_json::json!({"run": r, "safety": safety, "network": network, "output": output, "timeout_s": timeout}))
            })
            .collect();
        out.push_str(&format!("\n\n{}  ({})", m.name, t.entry_path));
        if !m.implements.is_empty() {
            out.push_str(&format!("\n  implements: {}", m.implements.join(", ")));
        }
        for r in &runs {
            out.push_str(&format!(
                "\n  {:<15} {}, {}, {}",
                r["run"].as_str().unwrap_or(""),
                r["safety"].as_str().unwrap_or(""),
                if r["network"] == true {
                    "network"
                } else {
                    "offline"
                },
                r["output"].as_str().unwrap_or("")
            ));
        }
        rows.push(serde_json::json!({"name": m.name, "manifest": t.manifest_path, "entry": t.entry_path, "implements": m.implements, "runs": runs}));
    }
    if json {
        return (0, serde_json::to_string_pretty(&rows).unwrap_or_default());
    }
    (0, out)
}

fn tool_run(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--layout", "--db", "--param"]);
    let [_, name, rest @ ..] = pos.as_slice() else {
        return (
            2,
            "sy tool run: name the workspace and the tool. Run 'sy --help'.".to_owned(),
        );
    };
    let run = rest.first().copied();
    let mut values = std::collections::BTreeMap::new();
    for (i, a) in args.iter().enumerate() {
        if a == "--param" {
            let Some((k, v)) = args.get(i + 1).and_then(|kv| kv.split_once('=')) else {
                return (2, "sy tool run: --param takes name=value".to_owned());
            };
            values.insert(k.to_owned(), v.to_owned());
        }
    }
    let (snap, tools) = match load_tools("tool run", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let Some(t) = tools.iter().find(|t| t.manifest.name == *name) else {
        let names: Vec<&str> = tools.iter().map(|t| t.manifest.name.as_str()).collect();
        return (
            2,
            format!(
                "sy tool run: no tool named '{name}'. Tools: {}",
                names.join(", ")
            ),
        );
    };
    let plan = match t.plan(run, &values) {
        Ok(p) => p,
        Err(e) => return (2, format!("sy tool run: {e}")),
    };
    let policy = sy_check::tools::Policy {
        allow_write: args.iter().any(|a| a == "--allow-write"),
        trusted: true,
        minimal_env: false,
    };
    let result = match sy_check::tools::execute(&snap.root, &plan, policy) {
        Ok(r) => r,
        Err(e) => return (2, format!("sy tool run: {e}")),
    };
    let code = u8::from(!result.passed);
    let text = if args.iter().any(|a| a == "--json") {
        serde_json::to_string_pretty(&result).unwrap_or_default()
    } else {
        let mut out = format!(
            "{} {}: {}, {}. {} in {} ms.",
            plan.tool,
            plan.run,
            match plan.safety {
                sy_check::tools::Safety::ReadOnly => "read-only",
                sy_check::tools::Safety::WritesWorkspace => "writes the workspace",
                sy_check::tools::Safety::WritesOutside => "writes outside the workspace",
            },
            if plan.network {
                "uses the network"
            } else {
                "offline"
            },
            if result.timed_out {
                format!("Stopped at its {} s timeout", plan.timeout_s)
            } else {
                match result.exit_code {
                    Some(c) => format!("Exit {c}"),
                    None => "Ended without an exit code".to_owned(),
                }
            },
            result.millis
        );
        if !result.stdout.trim().is_empty() {
            out.push_str(&format!("\n{}", result.stdout.trim_end()));
        }
        if !result.passed && !result.stderr.trim().is_empty() {
            out.push_str(&format!("\n{}", result.stderr.trim_end()));
        }
        out
    };
    if code != 0 {
        println!("{text}");
        return (
            code,
            format!("sy tool run: {} {} failed", plan.tool, plan.run),
        );
    }
    (0, text)
}

/// `sy names <repo> [--vault <dir>] [--json] [--write] [--rename <new>]`: the name ledger, as
/// `scripts/name-ledger.py` runs it (E7). The repo holds `brand/brand.json` and the ledger.
fn names(args: &[String]) -> (u8, String) {
    use sy_check::names;
    let pos = positionals(args, &["--vault", "--rename"]);
    let Some(repo) = pos.first() else {
        return (
            2,
            "sy names: name the repo that holds brand/. Run 'sy --help'.".to_owned(),
        );
    };
    let repo = std::path::Path::new(repo);
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let brand: serde_json::Value = match read(repo.join("brand/brand.json"))
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(v) => v,
        Err(e) => return (2, format!("sy names: {e}")),
    };
    let ledger: names::Ledger = match read(repo.join("brand/name-ledger.json")) {
        Ok(t) => match serde_json::from_str(&t) {
            Ok(l) => l,
            Err(e) => return (2, format!("sy names: brand/name-ledger.json: {e}")),
        },
        Err(_) => names::Ledger::default(),
    };
    let terms = names::Terms {
        current: brand["name"].as_str().unwrap_or_default().to_owned(),
        former: brand["former_names"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["name"].as_str().map(str::to_owned))
            .collect(),
    };
    let fact = format!("{}.name", brand["id"].as_str().unwrap_or_default());
    let mut roots = vec![("repo", repo.to_path_buf())];
    if let Some(v) = flag(args, "--vault") {
        roots.push(("vault", std::path::PathBuf::from(v)));
    }
    let mut results = std::collections::BTreeMap::new();
    for (name, root) in &roots {
        let Some(files) = sy_check::git_tracked(root) else {
            return (
                2,
                format!(
                    "sy names: {} isn't a git repository (the ledger scans tracked files)",
                    root.display()
                ),
            );
        };
        results.extend(names::scan(
            name,
            root,
            &files,
            &terms,
            &fact,
            &ledger.pinned_paths,
        ));
    }
    if args.iter().any(|a| a == "--json") {
        let flat: std::collections::BTreeMap<String, &names::FileHits> = results
            .iter()
            .map(|((r, p), h)| (format!("{r}:{p}"), h))
            .collect();
        return (0, serde_json::to_string_pretty(&flat).unwrap_or_default());
    }
    if args.iter().any(|a| a == "--apply-slots") {
        // As name-ledger.py does: the repo's Markdown slots only, now as one proposal.
        let Some(files) = sy_check::git_tracked(repo) else {
            return (2, "sy names: the repo isn't a git repository".to_owned());
        };
        let md: Vec<String> = files.into_iter().filter(|f| f.ends_with(".md")).collect();
        let (node, field) = fact.split_once('.').unwrap_or((fact.as_str(), "name"));
        let changes = match sy_write::set_slots(repo, &md, node, field, &terms.current) {
            Ok(c) => c,
            Err(e) => return (1, format!("sy names: {e}")),
        };
        if changes.is_empty() {
            return (0, "slots updated in 0 file(s)".to_owned());
        }
        let proposal = sy_write::Proposal {
            title: format!("Set every {fact} slot to {:?}", terms.current),
            why: "name ledger: slot drift".to_owned(),
            changes,
        };
        print!("{}", proposal.diff());
        return match sy_write::apply(repo, &proposal, sy_write::proposal::QUIET) {
            Ok(done) => (
                0,
                format!("slots updated in {} file(s)", done.written.len()),
            ),
            Err(e) => (1, format!("sy names: nothing written: {e}")),
        };
    }
    if let Some(new) = flag(args, "--rename") {
        return (
            0,
            names::rename_review(&results, &ledger, &terms, new)
                .trim_end()
                .to_owned(),
        );
    }
    if args.iter().any(|a| a == "--write") {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let out = names::rewrite(&results, &ledger, roots.len() > 1, &today);
        let path = repo.join("brand/name-ledger.json");
        return match std::fs::write(&path, names::ledger_json(&out)) {
            Ok(()) => (
                0,
                format!("wrote brand/name-ledger.json: {} files", out.files.len()),
            ),
            Err(e) => (1, format!("sy names: {e}")),
        };
    }
    let root_names: Vec<&str> = roots.iter().map(|(n, _)| *n).collect();
    let v = names::check(&results, &ledger, &root_names, &terms);
    let mut sorted_roots = root_names.clone();
    sorted_roots.sort_unstable();
    let former: Vec<String> = terms.former.iter().map(|f| names::py_str(f)).collect();
    let mut out = format!(
        "fact {fact} = {}; former [{}]; scanned {}\n{} files with appearances; totals {}",
        names::py_str(&terms.current),
        former.join(", "),
        sorted_roots.join(", "),
        v.files,
        names::py_counts(&v.totals)
    );
    for (label, items) in [
        ("ERROR", &v.errors),
        ("WARN", &v.warnings),
        ("INFO", &v.info),
    ] {
        for line in items {
            out.push_str(&format!("\n{label} {line}"));
        }
    }
    if !v.info.is_empty() {
        out.push_str("\nCounts changed: run --write to refresh the ledger after review.");
    }
    if v.errors.is_empty() {
        out.push_str("\nname ledger: OK");
        (0, out)
    } else {
        println!("{out}");
        (1, format!("name ledger: {} error(s)", v.errors.len()))
    }
}

/// `sy facts <workspace> --layout <file> get|impact <node-id>.<field> [<new value>] [--json]`.
/// With a new value, the impact review comes with a saved proposal that makes the change.
fn facts(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--layout", "--db"]);
    let (Some(verb), Some(fact)) = (pos.get(1), pos.get(2)) else {
        return (2, "sy facts: use 'facts <workspace> --layout <file> get|impact <node-id>.<field>'. Run 'sy --help'.".to_owned());
    };
    let Some((node, field)) = fact.split_once('.') else {
        return (2, format!("sy facts: {fact} isn't <node-id>.<field>"));
    };
    let (mut ix, _) = match open_index("facts", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if let Err(e) = ix.refresh() {
        return (1, format!("sy facts: {e}"));
    }
    let snap = match sy_check::Snapshot::read(&ix) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy facts: {e}")),
    };
    let json = args.iter().any(|a| a == "--json");
    match *verb {
        "get" => match sy_check::facts::resolve(&snap, node, field) {
            Ok(r) if json => (0, serde_json::to_string_pretty(&r).unwrap_or_default()),
            Ok(r) => (0, format!("{}\n  home: {} ({})", r.value, r.path, r.home)),
            Err(e) => (1, format!("sy facts: {e}")),
        },
        "impact" => {
            let result = match pos.get(3) {
                Some(value) => {
                    let rules = sy_write::linter::Rules::load(&snap.root);
                    sy_check::fixes::fact_update(&snap, node, field, value, &rules)
                        .map(|(i, p)| (i, Some(p)))
                }
                None => sy_check::facts::impact(&snap, node, field).map(|i| (i, None)),
            };
            let (i, proposal) = match result {
                Ok(x) => x,
                Err(e) => return (1, format!("sy facts: {e}")),
            };
            let saved = match &proposal {
                Some(p) => match save_and_show("facts", args, p, json) {
                    (0, text) => Some(text),
                    failed => return failed,
                },
                None => None,
            };
            if json {
                let proposal: serde_json::Value = saved
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or_default();
                return (
                    0,
                    serde_json::to_string_pretty(
                        &serde_json::json!({"impact": i, "proposal": proposal}),
                    )
                    .unwrap_or_default(),
                );
            }
            let mut out = format!(
                "# Impact review: {}\n\nHome: {} ({}) = {:?}\n",
                i.fact, i.home.path, i.home.home, i.home.value
            );
            out.push_str(&format!(
                "\n## Slots ({}): updated with the fact\n",
                i.slots.len()
            ));
            for (p, line, text, current) in &i.slots {
                out.push_str(&format!(
                    "- {p}:{line} {:?}{}\n",
                    text,
                    if *current { "" } else { " (already drifted)" }
                ));
            }
            out.push_str(&format!("\n## Views ({}): regenerated\n", i.views.len()));
            for (p, line, id) in &i.views {
                out.push_str(&format!("- {p}:{line} {id}\n"));
            }
            out.push_str(&format!(
                "\n## Mentions ({}): not changed; review each file\n",
                i.mentions.len()
            ));
            for (p, n) in &i.mentions {
                out.push_str(&format!("- {p} ({n})\n"));
            }
            if !i.history.is_empty() {
                out.push_str(&format!(
                    "\n## History ({}): left alone (model §7.3)\n",
                    i.history.len()
                ));
                for (p, n) in &i.history {
                    out.push_str(&format!("- {p} ({n})\n"));
                }
            }
            if let Some(text) = saved {
                out.push_str(&format!("\n{text}"));
            }
            (0, out.trim_end().to_owned())
        }
        other => (2, format!("sy facts: '{other}' isn't get or impact")),
    }
}

/// A saved proposal, for `--json`: its ID, state, files and diff.
fn saved_json(s: &sy_write::store::Saved) -> serde_json::Value {
    let diff = s.proposal().map(|p| p.diff()).unwrap_or_default();
    let files: Vec<&str> = s.changes.iter().map(|c| c.path.as_str()).collect();
    serde_json::json!({"id": s.id, "title": s.title, "why": s.why, "created": s.created,
        "state": s.state, "files": files, "written": s.written, "diff": diff})
}

/// Plan 12's review context for a proposal, kept with it (Stage L L1.5).
fn review_of(root: &std::path::Path, p: &sy_write::Proposal) -> sy_write::store::Review {
    let edits: Vec<sy_route::review::Edit> = p
        .effective()
        .map(|c| sy_route::review::Edit {
            path: &c.path,
            before: &c.before,
            after: &c.after,
        })
        .collect();
    let mut context = sy_route::review::context(root, &edits);
    if sy_harness::review::touches_harness(&edits) {
        context = harness_review_context(root, &edits, context);
    }
    sy_write::store::Review::from_value(serde_json::to_value(&context).unwrap_or_default())
        .unwrap_or(sy_write::store::Review {
            needed: context.needed,
            reason: context.reason,
            parts: serde_json::Value::Array(vec![]),
        })
}

/// Saves a proposal and shows it: the diff, its ID and how to apply it.
fn save_and_show(cmd: &str, args: &[String], p: &sy_write::Proposal, json: bool) -> (u8, String) {
    if p.changes.is_empty() {
        return (
            0,
            if json {
                "null".to_owned()
            } else {
                "Nothing to change.".to_owned()
            },
        );
    }
    let (_, store) = match open_store(cmd, args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    // A sources proposal (a switch, an order, a preference, a mute) is a write of the sources
    // layer: it arrives with its review context and an `adopt` record (Stage L L1.5, X3).
    let meta = if cmd == "sources" {
        let ws = std::path::Path::new(args.first().map_or(".", String::as_str));
        let device = flag(args, "--device").unwrap_or("unknown");
        sy_write::store::Meta {
            fence: None,
            review: Some(review_of(ws, p)),
            record: Some(sy_write::store::Record {
                class: "preference".to_owned(),
                guess: format!(
                    "{}: the items agents load follow the sources' switches and order as set here.",
                    p.title
                ),
                note: Some("A sources switch, order or mute (L2.2, L2.3).".to_owned()),
                ..sy_source::listen::adopt_record(p, "synapse", device)
            }),
            notice: None,
            asked: None,
        }
    } else {
        sy_write::store::Meta::default()
    };
    let saved = match store.save_with(p, &now(), &meta) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy {cmd}: {e}")),
    };
    // Review context (plan 12, D136): what a reviewer needs beside the diff, or why nothing.
    let ws = args.first().map_or("<workspace>", String::as_str);
    let edits: Vec<sy_route::review::Edit> = p
        .effective()
        .map(|c| sy_route::review::Edit {
            path: &c.path,
            before: &c.before,
            after: &c.after,
        })
        .collect();
    let mut context = sy_route::review::context(std::path::Path::new(ws), &edits);
    if sy_harness::review::touches_harness(&edits) {
        context = harness_review_context(std::path::Path::new(ws), &edits, context);
    }
    if json {
        let mut v = saved_json(&saved);
        v["context"] = serde_json::to_value(&context).unwrap_or_default();
        return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    (
        0,
        format!(
            "{}\nProposal {}: {} ({} files).\nWhy: {}\n{}\nApply it: sy apply {ws} {}",
            p.diff().trim_end(),
            saved.id,
            saved.title,
            saved.changes.len(),
            saved.why,
            context.lines().join("\n"),
            saved.id
        ),
    )
}

/// `sy propose <workspace> --layout <file> fix | set <node-id>.<field> <value> |
/// frontmatter <file> <key> <value>`: a proposal, saved for review, not applied.
fn propose(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--layout", "--db"]);
    let json = args.iter().any(|a| a == "--json");
    let (mut ix, _) = match open_index("propose", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if let Err(e) = ix.refresh() {
        return (1, format!("sy propose: {e}"));
    }
    let snap = match sy_check::Snapshot::read(&ix) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy propose: {e}")),
    };
    let rules = sy_write::linter::Rules::load(&snap.root);
    let proposal = match pos.get(1..).unwrap_or_default() {
        ["fix"] => match check_report(&ix, args) {
            Ok(report) => sy_check::fixes::fixes(&snap, &report.issues, &rules).proposal,
            Err(e) => return (1, format!("sy propose: {e}")),
        },
        ["set", fact, value] => {
            let Some((node, field)) = fact.split_once('.') else {
                return (2, format!("sy propose: {fact} isn't <node-id>.<field>"));
            };
            match sy_check::fixes::fact_update(&snap, node, field, value, &rules) {
                Ok((_, p)) => p,
                Err(e) => return (1, format!("sy propose: {e}")),
            }
        }
        ["frontmatter", file, key, value] => {
            let value = sy_write::frontmatter::FmValue::Text((*value).to_owned());
            match sy_write::set_frontmatter(&snap.root, file, key, &value) {
                Ok(c) => sy_write::Proposal {
                    title: format!("Set {key} in {file}"),
                    why: "requested".to_owned(),
                    changes: vec![c],
                },
                Err(e) => return (1, format!("sy propose: {e}")),
            }
        }
        _ => {
            return (
                2,
                "sy propose: use 'propose <workspace> --layout <file> fix', 'set <node-id>.<field> <value>' or 'frontmatter <file> <key> <value>'. Run 'sy --help'.".to_owned(),
            );
        }
    };
    save_and_show("propose", args, &proposal, json)
}

/// `sy filing show|add|remove <workspace>`: the filing rules in a workspace (`sy_plan::filing`).
fn filing(args: &[String]) -> (u8, String) {
    use sy_plan::filing::{self as f, State};
    let rest = args.get(1..).unwrap_or_default();
    let json = rest.iter().any(|a| a == "--json");
    let pos = positionals(rest, &["--db"]);
    let (Some(sub @ ("show" | "add" | "remove")), [root]) =
        (args.first().map(String::as_str), pos.as_slice())
    else {
        return (
            2,
            "usage: sy filing show|add|remove <workspace> [--db <path>] [--json]".to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    if !root.is_dir() {
        return (1, format!("sy filing: {} isn't a folder", root.display()));
    }
    // open_store and save_and_show take the workspace first.
    let mut store_args = vec![root.display().to_string()];
    if let Some(db) = flag(rest, "--db") {
        store_args.extend(["--db".to_owned(), db.to_owned()]);
    }
    if sub == "remove" {
        return match f::remove(root) {
            Err(e) => (1, format!("sy filing: {e}")),
            Ok(None) => (0, "The filing rules aren't installed here.".to_owned()),
            Ok(Some((p, left))) => {
                let (code, mut out) = save_and_show("filing", &store_args, &p, json);
                if !json && !left.is_empty() {
                    out.push_str(&format!(
                        "\nLeft, because they changed: {}",
                        left.join(", ")
                    ));
                }
                (code, out)
            }
        };
    }
    let state = match f::look(root) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy filing: {e}")),
    };
    if let (State::Ready { proposal }, "add") = (&state, sub) {
        return save_and_show("filing", &store_args, proposal, json);
    }
    let (word, text, more) = match &state {
        State::Current { version } => (
            "current",
            format!("The filing rules are installed, version {version}."),
            serde_json::json!({"version": version}),
        ),
        State::Newer { version } => (
            "newer",
            format!(
                "The filing rules here are version {version}, newer than this app's {}. Update the app.",
                f::version()
            ),
            serde_json::json!({"version": version}),
        ),
        State::Own { path } => (
            "own",
            format!("This workspace keeps the filing rules itself, in {path}. Nothing to add."),
            serde_json::json!({"path": path}),
        ),
        State::MayClash { said } => (
            "may-clash",
            format!(
                "Not added: agents' instructions here already speak about this, so the rules might contradict them.\n{}",
                said.iter()
                    .map(|s| format!("  {}:{}: {}", s.path, s.line, s.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
            serde_json::json!({"said": said}),
        ),
        State::Edited { version, files } => (
            "edited",
            format!(
                "Not updated from version {version}: these files changed since they were installed.\n  {}",
                files.join("\n  ")
            ),
            serde_json::json!({"version": version, "files": files}),
        ),
        State::Ready { proposal } => (
            "ready",
            format!(
                "{}\n{}\n`sy filing add {}` saves this as a proposal.",
                proposal.title,
                proposal.why,
                root.display()
            ),
            serde_json::json!({"title": proposal.title}),
        ),
    };
    let held = matches!(state, State::MayClash { .. } | State::Edited { .. });
    let code = u8::from(sub == "add" && held);
    if json {
        let mut v = more;
        v["state"] = serde_json::json!(word);
        return (code, v.to_string());
    }
    (code, text)
}

/// `sy contract show|plan <workspace> --records <dir> …` (Stage L item L0.5): the contract
/// section and the session-start notice block, from typed records only (LS6, X2).
fn contract(args: &[String]) -> (u8, String) {
    use sy_surface::contract as c;
    let usage = "sy contract: use 'contract show <workspace> [--records <dir>] [--project <name>] [--surface <name>]' or 'contract plan <workspace> [--records <dir>]'. Run 'sy --help'.";
    let sub = args.first().map(String::as_str);
    let rest = args.get(1..).unwrap_or_default();
    let pos = positionals(
        rest,
        &[
            "--records",
            "--project",
            "--surface",
            "--today",
            "--file",
            "--db",
        ],
    );
    let Some(root_s) = pos.first() else {
        return (2, usage.to_owned());
    };
    let root = std::path::Path::new(root_s);
    // The records live in the workspace (L3.8); --records names another folder.
    let default_records = root.join(sy_model::notice::RECORDS);
    let records = flag(rest, "--records")
        .map(std::path::PathBuf::from)
        .unwrap_or(default_records);
    let json = rest.iter().any(|a| a == "--json");
    let today = flag(rest, "--today")
        .map(str::to_owned)
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    if !sy_model::notice::is_date(&today) {
        return (2, format!("sy contract: --today {today} isn't YYYY-MM-DD"));
    }
    let file = flag(rest, "--file").unwrap_or(c::CONTRACT_FILE);
    let (rules, notices) = match c::load(&records) {
        Ok(x) => x,
        Err(e) => return (1, format!("sy contract: {e}")),
    };
    match sub {
        Some("show") => {
            let project = flag(rest, "--project");
            let surface = flag(rest, "--surface");
            let start = match c::session_start(&rules, &notices, project, surface, &today) {
                Ok(s) => s,
                Err(e) => return (1, format!("sy contract: {e}")),
            };
            let found = std::fs::read_to_string(root.join(file))
                .map_err(|e| e.to_string())
                .and_then(|t| c::inspect(&t).map(|(f, _)| f));
            let state = match &found {
                Ok(c::Found::Missing) => "no contract section yet".to_owned(),
                Ok(c::Found::InPlace { .. }) => "in place".to_owned(),
                Ok(c::Found::HandEdited { .. }) => {
                    "edited by hand; 'sy contract plan' replaces it".to_owned()
                }
                Err(e) => format!("can't read it: {e}"),
            };
            if json {
                let v = serde_json::json!({
                    "section": start.section, "notices": start.notices, "shown": start.shown,
                    "tokens": start.tokens, "budget": c::BUDGET, "file": file, "file_state": state,
                });
                return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
            }
            let mut out = format!(
                "Session start adds {} of {} tokens. {file}: {state}.\n",
                start.tokens,
                c::BUDGET
            );
            out.push_str(&format!(
                "\n{}",
                start
                    .section
                    .as_deref()
                    .unwrap_or("No session rule is in force.\n")
            ));
            out.push_str(&format!(
                "\n{}",
                start
                    .notices
                    .as_deref()
                    .unwrap_or("No notice is waiting for this session.\n")
            ));
            (0, out.trim_end().to_owned())
        }
        Some("plan") => match c::propose(root, file, &rules, &today) {
            Ok(c::Plan {
                proposal: Some(p), ..
            }) => save_and_show("contract", rest, &p, json),
            Ok(_) => (
                0,
                if json {
                    "null".to_owned()
                } else {
                    format!("{file}'s contract section is already up to date.")
                },
            ),
            Err(e) => (1, format!("sy contract: {e}")),
        },
        _ => (2, usage.to_owned()),
    }
}

/// `sy rules list|add|review <workspace> …` (Stage L item L3.8, plan 18 §3.3, T1): session rules
/// with a token budget, a scope and an end date, each judged by its change-ledger row. Review
/// retires the rules the change evaluator doesn't say still hold. Every change is a proposal.
fn rules(args: &[String]) -> (u8, String) {
    use sy_harness::changes as c;
    use sy_model::notice::{Level, RuleState, Scope};
    use sy_surface::rules as r;
    let usage = "sy rules: use 'rules list <workspace>', 'rules add <workspace> <id> --text … --budget … --scope … --ends … --guess …' or 'rules review <workspace>'. Run 'sy --help'.";
    let sub = args.first().map(String::as_str);
    let rest = args.get(1..).unwrap_or_default();
    let pos = positionals(
        rest,
        &[
            "--text",
            "--budget",
            "--scope",
            "--ends",
            "--guess",
            "--pattern",
            "--notice",
            "--today",
            "--file",
            "--db",
            "--device",
        ],
    );
    let Some(root_s) = pos.first() else {
        return (2, usage.to_owned());
    };
    let root = std::path::Path::new(root_s);
    if !root.is_dir() {
        return (2, format!("sy rules: can't find the folder {root_s}"));
    }
    let json = rest.iter().any(|a| a == "--json");
    let today = flag(rest, "--today")
        .map(str::to_owned)
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    if !sy_model::notice::is_date(&today) {
        return (2, format!("sy rules: --today {today} isn't YYYY-MM-DD"));
    }
    let file = flag(rest, "--file").unwrap_or(sy_surface::contract::CONTRACT_FILE);
    let device = flag(rest, "--device").unwrap_or("unknown");
    let who = r::Who::engine(device);
    let now = chrono::Utc::now();
    let ts = c::stamp(now);
    let rules = match sy_model::notice::load(&root.join(sy_model::notice::RECORDS)) {
        Ok((rules, _)) => rules,
        Err(e) => return (1, format!("sy rules: {e}")),
    };
    let ledger = c::load(root);
    let routes = std::env::var_os("HOME")
        .map(|h| c::read_routes(&c::route_log_dir(std::path::Path::new(&h))))
        .unwrap_or_default();
    let states = c::state(&ledger, &routes);
    // Each active rule's verdict, by its change id. A recorded closing verdict counts at any time;
    // once the end date has come, an open change is evaluated now and its verdict recorded with
    // the review.
    let mut judged = std::collections::BTreeMap::new();
    let mut verdict_rows = Vec::new();
    for rule in rules.iter().filter(|x| x.state == RuleState::Active) {
        let Some(id) = rule.change.as_deref() else {
            continue;
        };
        let Some(st) = states.iter().find(|st| st.id() == id) else {
            continue;
        };
        let ended = today.as_str() >= rule.ends.as_str();
        if !ended && st.closed.is_none() {
            continue;
        }
        let Some((o, recorded)) = c::judge(st, root) else {
            continue;
        };
        if !recorded {
            verdict_rows.push(c::verdict_row(&o, now, device));
        }
        if let Some(v) = r::Verdict::parse(&o.verdict) {
            judged.insert(
                id.to_owned(),
                r::Judged {
                    verdict: v,
                    evidence: o.evidence,
                },
            );
        }
    }
    match sub {
        Some("list") => {
            let decisions = r::review(&rules, &judged, &today);
            let mut sorted: Vec<&sy_model::notice::SessionRule> = rules.iter().collect();
            sorted.sort_by(|a, b| a.id.cmp(&b.id));
            let rows: Vec<serde_json::Value> = sorted
                .iter()
                .map(|x| {
                    let verdict = x
                        .change
                        .as_ref()
                        .and_then(|id| judged.get(id))
                        .map_or("open", |j| j.verdict.word());
                    let next = decisions.iter().find(|d| d.rule == x.id);
                    serde_json::json!({
                        "id": x.id, "state": x.state, "scope": x.scope,
                        "budget_tokens": x.budget_tokens,
                        "tokens": sy_surface::contract::tokens(&sy_surface::contract::rule_line(x)),
                        "ends": x.ends, "in_force": x.in_force(&today), "change": x.change,
                        "verdict": verdict, "review": next,
                    })
                })
                .collect();
            if json {
                return (0, serde_json::to_string_pretty(&rows).unwrap_or_default());
            }
            if rows.is_empty() {
                return (0, "No session rules yet.".to_owned());
            }
            let lines: Vec<String> = sorted
                .iter()
                .zip(&rows)
                .map(|(x, row)| {
                    let scope = match (&x.scope.level, &x.scope.name) {
                        (Level::Workspace, _) => "workspace".to_owned(),
                        (Level::Project, n) => format!("project {}", n.as_deref().unwrap_or("")),
                        (Level::Surface, n) => format!("surface {}", n.as_deref().unwrap_or("")),
                    };
                    let state = if x.state == RuleState::Retired {
                        "retired".to_owned()
                    } else if x.in_force(&today) {
                        format!("until {}", x.ends)
                    } else {
                        format!("ended {}", x.ends)
                    };
                    let next = match decisions.iter().find(|d| d.rule == x.id) {
                        Some(d) => match &d.action {
                            r::Action::Retire => "; review retires it".to_owned(),
                            r::Action::Renew { ends, .. } => {
                                format!("; review renews it to {ends}")
                            }
                        },
                        None => String::new(),
                    };
                    format!(
                        "{:<28} {:<20} {:>3}/{:<3} tokens  {:<16} verdict {}{next}",
                        x.id,
                        scope,
                        row["tokens"],
                        x.budget_tokens,
                        state,
                        row["verdict"].as_str().unwrap_or("open")
                    )
                })
                .collect();
            (0, lines.join("\n"))
        }
        Some("add") => {
            let Some(id) = pos.get(1) else {
                return (2, usage.to_owned());
            };
            let (Some(text), Some(budget), Some(scope), Some(ends), Some(guess)) = (
                flag(rest, "--text"),
                flag(rest, "--budget"),
                flag(rest, "--scope"),
                flag(rest, "--ends"),
                flag(rest, "--guess"),
            ) else {
                return (
                    2,
                    "sy rules add: --text, --budget, --scope, --ends and --guess are all required: every rule carries a budget, a scope and an end date, and the guess it is judged by".to_owned(),
                );
            };
            let Ok(budget_tokens) = budget.parse::<u32>() else {
                return (
                    2,
                    format!("sy rules add: --budget {budget} isn't a number of tokens"),
                );
            };
            let scope = match scope.split_once(':') {
                None if scope == "workspace" => Scope::workspace(),
                Some(("project", n)) => Scope {
                    level: Level::Project,
                    name: Some(n.to_owned()),
                },
                Some(("surface", n)) => Scope {
                    level: Level::Surface,
                    name: Some(n.to_owned()),
                },
                _ => {
                    return (
                        2,
                        format!(
                            "sy rules add: --scope {scope} isn't workspace, project:NAME or surface:NAME"
                        ),
                    );
                }
            };
            let new = r::NewRule {
                id: (*id).to_owned(),
                text: text.to_owned(),
                budget_tokens,
                scope,
                ends: ends.to_owned(),
                guess: guess.to_owned(),
                pattern: flag(rest, "--pattern").map(str::to_owned),
                notice: flag(rest, "--notice").map(str::to_owned),
            };
            let (rule, row) = match r::new_rule(&new, &rules, &today, &ts, who) {
                Ok(x) => x,
                Err(e) => return (1, format!("sy rules add: {e}")),
            };
            let change = rule.change.clone().unwrap_or_default();
            if states.iter().any(|st| st.id() == change) {
                return (
                    1,
                    format!(
                        "sy rules add: the change ledger already has a change {change}; pick another id or end date"
                    ),
                );
            }
            let mut after = rules.clone();
            after.push(rule.clone());
            let mut changes = match r::plan(root, file, &rules, &after, &today) {
                Ok(x) => x,
                Err(e) => return (1, format!("sy rules add: {e}")),
            };
            changes.extend(c::ledger_change(root, &[row]));
            let p = sy_write::Proposal {
                title: format!("Add session rule {}", rule.id),
                why: format!(
                    "A session-start rule of at most {} tokens until {}, judged by change {change} in the change ledger.",
                    rule.budget_tokens, rule.ends
                ),
                changes,
            };
            save_and_show("rules", rest, &p, json)
        }
        Some("review") => {
            let decisions = r::review(&rules, &judged, &today);
            if decisions.is_empty() {
                return (
                    0,
                    if json {
                        "null".to_owned()
                    } else {
                        "No session rule needs a review.".to_owned()
                    },
                );
            }
            let after = r::after_review(&rules, &decisions);
            let mut changes = match r::plan(root, file, &rules, &after, &today) {
                Ok(x) => x,
                Err(e) => return (1, format!("sy rules review: {e}")),
            };
            let mut rows = verdict_rows;
            for d in &decisions {
                let r::Action::Renew { ends, change } = &d.action else {
                    continue;
                };
                let Some(rule) = rules.iter().find(|x| x.id == d.rule) else {
                    continue;
                };
                let window = r::days_between(&today, ends).unwrap_or(r::DEFAULT_TERM_DAYS);
                let earlier = rule
                    .change
                    .as_deref()
                    .and_then(|id| states.iter().find(|st| st.id() == id));
                rows.push(match earlier {
                    Some(st) => r::renewal_row(&st.change, change, window, &ts, who),
                    None => r::change_row(
                        rule,
                        change,
                        "If agents keep reading this rule, its mistake stays away.",
                        serde_json::json!({"type": "none"}),
                        window,
                        &ts,
                        who,
                    ),
                });
            }
            changes.extend(c::ledger_change(root, &rows));
            let why: Vec<String> = decisions
                .iter()
                .map(|d| format!("{}: {}", d.rule, d.why))
                .collect();
            let p = sy_write::Proposal {
                title: format!(
                    "Review {} session rule{}",
                    decisions.len(),
                    if decisions.len() == 1 { "" } else { "s" }
                ),
                why: why.join(" "),
                changes,
            };
            save_and_show("rules", rest, &p, json)
        }
        _ => (2, usage.to_owned()),
    }
}

/// `sy sources list|connect <workspace> …` (Stage L item L2.1): what each connected source holds,
/// and connecting a new one (muted, as a proposal). Listing never writes the workspace.
fn sources(args: &[String]) -> (u8, String) {
    let usage = "sy sources: use 'sources list|connect|switch|order|prefer|index|items <workspace> …'. Run 'sy --help'.";
    let sub = args.first().map(String::as_str);
    let rest = args.get(1..).unwrap_or_default();
    let pos = positionals(
        rest,
        &[
            "--cache",
            "--ref",
            "--today",
            "--db",
            "--category",
            "--item",
            "--kind",
            "--note",
            "--state",
            "--read",
            "--source",
            "--place",
            "--hash",
            "--yes",
            "--device",
        ],
    );
    let Some(root_s) = pos.first() else {
        return (2, usage.to_owned());
    };
    let root = std::path::Path::new(root_s);
    let json = rest.iter().any(|a| a == "--json");
    if let Some(s @ ("switch" | "order" | "prefer" | "index")) = sub {
        return sources_switches(s, root, rest, &pos[1..], json);
    }
    if let Some(s @ ("mute" | "unmute" | "listen" | "check" | "inbox")) = sub {
        return sources_listen(s, root, rest, &pos[1..], json);
    }
    if sub == Some("adopt") {
        return sources_adopt(root, rest, &pos[1..], json);
    }
    if sub == Some("drift") {
        return sources_drift(root, rest, &pos[1..], json);
    }
    let lock = match sy_write::sources::read(root) {
        Ok(l) => l.unwrap_or_default(),
        Err(e) => return (1, format!("sy sources: {e}")),
    };
    match sub {
        Some("list") => {
            let Some(cache) = flag(rest, "--cache")
                .map(PathBuf::from)
                .or_else(sy_source::Context::default_cache)
            else {
                return (
                    2,
                    "sy sources: no cache folder; pass --cache <dir>".to_owned(),
                );
            };
            let cx = sy_source::Context::new(root, cache);
            let chosen: Vec<&sy_model::sources::Source> = match pos.get(1) {
                Some(id) => match lock.source(id) {
                    Some(s) => vec![s],
                    None => return (2, format!("sy sources: no source {id} in sources.lock")),
                },
                None => lock.sources.iter().collect(),
            };
            let results: Vec<_> = chosen
                .iter()
                .map(|s| (*s, sy_source::list(s, &cx)))
                .collect();
            let failed = results.iter().any(|(_, r)| r.is_err());
            if json {
                let v: Vec<serde_json::Value> = results
                    .iter()
                    .map(|(s, r)| match r {
                        Ok(l) => serde_json::json!({"source": s.id, "muted": s.muted, "listing": l}),
                        Err(e) => serde_json::json!({"source": s.id, "muted": s.muted, "error": e.to_string()}),
                    })
                    .collect();
                return (
                    u8::from(failed),
                    serde_json::to_string_pretty(&v).unwrap_or_default(),
                );
            }
            if results.is_empty() {
                return (0, "No sources are connected.".to_owned());
            }
            let mut out = String::new();
            for (s, r) in &results {
                let muted = if s.muted { ", muted" } else { "" };
                match r {
                    Ok(l) => {
                        let at = l
                            .commit
                            .as_deref()
                            .map(|c| format!(" at {}", &c[..c.len().min(12)]))
                            .unwrap_or_default();
                        out.push_str(&format!(
                            "{} ({}{muted}): {} items{at}\n",
                            s.id,
                            l.format,
                            l.items.len()
                        ));
                        for i in &l.items {
                            let kind = serde_json::to_value(i.kind)
                                .ok()
                                .and_then(|v| v.as_str().map(str::to_owned))
                                .unwrap_or_default();
                            let hash = i.hash.as_deref().map_or("elsewhere", |h| &h[7..19]);
                            out.push_str(&format!("  {kind:<10} {hash:<12} {}\n", i.path));
                        }
                        for n in &l.notes {
                            out.push_str(&format!("  note: {n}\n"));
                        }
                    }
                    Err(e) => out.push_str(&format!("{}{muted}: can't list it: {e}\n", s.id)),
                }
            }
            (u8::from(failed), out.trim_end().to_owned())
        }
        Some("items") => sources_items(root, &lock, rest, json),
        Some("connect") => {
            let (Some(kind_s), Some(location)) = (pos.get(1), pos.get(2)) else {
                return (2, usage.to_owned());
            };
            let kind = if *kind_s == "auto" {
                let Some(cache) = flag(rest, "--cache")
                    .map(PathBuf::from)
                    .or_else(sy_source::Context::default_cache)
                else {
                    return (
                        2,
                        "sy sources: no cache folder; pass --cache <dir>".to_owned(),
                    );
                };
                match sy_source::detect(location, &sy_source::Context::new(root, cache)) {
                    Ok(k) => k,
                    Err(e) => return (2, format!("sy sources: {e}; name the kind")),
                }
            } else {
                let Ok(k) = serde_json::from_value::<sy_model::sources::SourceKind>(
                    serde_json::Value::String((*kind_s).to_owned()),
                ) else {
                    return (2, format!("sy sources: {kind_s} isn't a kind of source"));
                };
                k
            };
            let today = flag(rest, "--today")
                .map(str::to_owned)
                .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
            let (new, source) =
                match sy_source::connect(&lock, kind, location, flag(rest, "--ref"), &today) {
                    Ok(x) => x,
                    Err(e) => return (2, format!("sy sources: {e}")),
                };
            match sy_write::sources::propose(
                root,
                &new,
                &format!("Connect {}", source.id),
                "A new source starts muted: nothing from it reaches an agent until you adopt it.",
            ) {
                Ok(Some(p)) => save_and_show("sources", rest, &p, json),
                Ok(None) => (0, "Nothing to change.".to_owned()),
                Err(e) => (1, format!("sy sources: {e}")),
            }
        }
        _ => (2, usage.to_owned()),
    }
}

/// `sy sources switch|order|prefer|index <workspace> …` (Stage L item L2.2): switches and the
/// order of preference. The first three save a proposal on sources.lock; index lists every item of
/// every source with its switch, in order.
fn sources_switches(
    sub: &str,
    root: &std::path::Path,
    rest: &[String],
    pos: &[&str],
    json: bool,
) -> (u8, String) {
    use sy_source::switches::{self, Set, Target};
    let lock = match sy_write::sources::read(root) {
        Ok(Some(l)) => l,
        Ok(None) => return (2, "sy sources: there is no sources.lock yet".to_owned()),
        Err(e) => return (1, format!("sy sources: {e}")),
    };
    let kind = match flag(rest, "--kind") {
        Some(k) => match sy_model::sources::ItemKind::parse(k) {
            Some(k) => Some(k),
            None => return (2, format!("sy sources: {k} isn't a kind of item")),
        },
        None => None,
    };
    let clear = rest.iter().any(|a| a == "--clear");
    let item_ref = |s: &str| -> Result<sy_model::sources::ItemRef, String> {
        let (source, path) = s
            .split_once(':')
            .filter(|(s, p)| !s.is_empty() && !p.is_empty())
            .ok_or_else(|| format!("{s}: name an item as <source>:<key>"))?;
        Ok(sy_model::sources::ItemRef {
            source: source.to_owned(),
            path: path.to_owned(),
            kind: None,
            name: None,
        })
    };
    let edit = match sub {
        "switch" => {
            let (Some(id), Some(set)) = (pos.first(), pos.get(1)) else {
                return (
                    2,
                    "sy sources: use 'sources switch <workspace> <source> on|off|follow [--category <name> | --item <key>]'".to_owned(),
                );
            };
            let Some(set) = Set::parse(set) else {
                return (2, format!("sy sources: {set} isn't on, off or follow"));
            };
            let target = match (flag(rest, "--category"), flag(rest, "--item")) {
                (Some(_), Some(_)) => {
                    return (
                        2,
                        "sy sources: name a category or an item, not both".to_owned(),
                    );
                }
                (Some(c), None) => Target::Category(c),
                (None, Some(i)) => Target::Item(i),
                (None, None) => Target::Source,
            };
            switches::switch(&lock, id, target, set)
        }
        "order" => match (kind, clear) {
            (Some(k), true) => switches::clear_order_kind(&lock, k),
            (None, true) => {
                return (
                    2,
                    "sy sources: --clear clears one --kind's order".to_owned(),
                );
            }
            (Some(k), false) => switches::order_kind(&lock, k, pos),
            (None, false) => switches::order(&lock, pos),
        },
        "prefer" => {
            let refs: Result<Vec<_>, _> = pos.iter().map(|s| item_ref(s)).collect();
            let refs = match refs {
                Ok(r) => r,
                Err(e) => return (2, format!("sy sources: {e}")),
            };
            if clear {
                let [one] = refs.as_slice() else {
                    return (2, "sy sources: --clear names one item".to_owned());
                };
                switches::unprefer(&lock, one)
            } else {
                switches::prefer(&lock, &refs, flag(rest, "--note"))
            }
        }
        _ => return sources_index(root, &lock, rest, kind, json),
    };
    let edit = match edit {
        Ok(e) => e,
        Err(e) => return (2, format!("sy sources: {e}")),
    };
    match sy_write::sources::propose(root, &edit.lock, &edit.title, &edit.why) {
        Ok(Some(p)) => save_and_show("sources", rest, &p, json),
        Ok(None) => (0, "Nothing to change.".to_owned()),
        Err(e) => (1, format!("sy sources: {e}")),
    }
}

/// `sy sources adopt <workspace> <source> <item> …` (Stage L item L2.4): the adopt gate. Shows the
/// gate, or, given the hash it showed and a `--yes` for each tool, saves one proposal.
fn sources_adopt(
    root: &std::path::Path,
    rest: &[String],
    pos: &[&str],
    json: bool,
) -> (u8, String) {
    use sy_source::adopt;
    let (Some(source), Some(item)) = (pos.first(), pos.get(1)) else {
        return (
            2,
            "sy sources: use 'sources adopt <workspace> <source> <item>'".to_owned(),
        );
    };
    let Some(cache) = flag(rest, "--cache")
        .map(PathBuf::from)
        .or_else(sy_source::Context::default_cache)
    else {
        return (
            2,
            "sy sources: no cache folder; pass --cache <dir>".to_owned(),
        );
    };
    let lock = match sy_write::sources::read(root) {
        Ok(Some(l)) => l,
        Ok(None) => return (2, "sy sources: there is no sources.lock yet".to_owned()),
        Err(e) => return (1, format!("sy sources: {e}")),
    };
    let layout = sy_plan::dialect::layout(&sy_plan::dialect::detect(root).dialect).ok();
    let cx = sy_source::Context::new(root, cache);
    let ask = adopt::Ask {
        source: (*source).to_owned(),
        item: (*item).to_owned(),
        link: rest.iter().any(|a| a == "--link"),
        place: flag(rest, "--place").map(str::to_owned),
        hidden_seen: false,
    };
    let Some(hash) = flag(rest, "--hash") else {
        let g = match adopt::preview(root, &cx, &lock, layout.as_ref(), &ask) {
            Ok(g) => g,
            Err(e) => return (1, format!("sy sources: {e}")),
        };
        let code = u8::from(!g.blocked.is_empty());
        if json {
            return (code, serde_json::to_string_pretty(&g).unwrap_or_default());
        }
        let mut out = format!(
            "{} {} from {}\n",
            if g.update { "Update" } else { "Adopt" },
            g.name,
            g.source
        );
        for f in &g.files {
            out.push_str(&format!("  {:?} {} ({} lines)\n", f.what, f.path, f.lines));
        }
        for h in &g.hidden {
            out.push_str(&format!(
                "  hidden: {} line {} col {}: {} {}: {}\n",
                h.file, h.line, h.column, h.code, h.name, h.excerpt
            ));
        }
        for c in &g.comments {
            out.push_str(&format!(
                "  comment: {} line {}: {}\n",
                c.file, c.line, c.text
            ));
        }
        for n in &g.scan {
            out.push_str(&format!(
                "  scan: {} line {}: {} ({})\n",
                n.file,
                n.line,
                n.kind.word(),
                n.found
            ));
        }
        for t in &g.tools {
            out.push_str(&format!(
                "  needs --yes {}: {} {}: {}\n",
                t.id,
                t.kind.word(),
                t.name,
                t.detail.join("; ")
            ));
        }
        out.push_str(&format!(
            "  licence: {}{}\n",
            g.licence.spdx,
            g.licence
                .warning
                .as_deref()
                .map(|w| format!(" ({w})"))
                .unwrap_or_default()
        ));
        if let Some(p) = &g.place {
            out.push_str(&format!("  lands at: {p}\n"));
        }
        out.push_str(&format!("  hash: {}\n", g.hash));
        for b in &g.blocked {
            out.push_str(&format!("  stopped: {b}\n"));
        }
        return (code, out.trim_end().to_owned());
    };
    let consent: Vec<String> = rest
        .windows(2)
        .filter(|w| w[0] == "--yes")
        .map(|w| w[1].clone())
        .collect();
    let today = now().get(..10).unwrap_or_default().to_owned();
    let answer = adopt::Answer {
        hash: hash.to_owned(),
        consent,
    };
    let a = match adopt::propose(root, &cx, &lock, layout.as_ref(), &ask, &answer, &today) {
        Ok(a) => a,
        Err(e) => return (1, format!("sy sources: {e}")),
    };
    let mut ws_args = vec![root.to_string_lossy().into_owned()];
    ws_args.extend(rest.iter().cloned());
    let (_, store) = match open_store("sources", &ws_args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let device = flag(rest, "--device").unwrap_or("unknown");
    let meta = sy_write::store::Meta {
        fence: None,
        review: Some(review_of(root, &a.proposal)),
        record: Some(sy_write::store::Record {
            note: Some("Adopted through the gate (L2.4).".to_owned()),
            ..sy_source::listen::adopt_record(&a.proposal, "synapse", device)
        }),
        notice: None,
        asked: None,
    };
    match store.save_with(&a.proposal, &now(), &meta) {
        Ok(saved) if json => (
            0,
            serde_json::to_string_pretty(&saved_json(&saved)).unwrap_or_default(),
        ),
        Ok(saved) => (
            0,
            format!(
                "{}\n\nSaved as proposal {}. Apply it with: sy apply {} {}",
                a.proposal.diff(),
                saved.id,
                root.display(),
                saved.id
            ),
        ),
        Err(e) => (1, format!("sy sources: {e}")),
    }
}

/// `sy sources drift <workspace> [<source> <item> keep|put-back]` (Stage L item L2.5): the drift
/// audit, and the two answers to a hand edit, each a proposal with a `drift` record.
fn sources_drift(
    root: &std::path::Path,
    rest: &[String],
    pos: &[&str],
    json: bool,
) -> (u8, String) {
    use sy_source::drift;
    let lock = match sy_write::sources::read(root) {
        Ok(Some(l)) => l,
        Ok(None) => return (0, "No sources.lock: nothing is adopted.".to_owned()),
        Err(e) => return (1, format!("sy sources: {e}")),
    };
    let (Some(source), Some(item), Some(what)) = (pos.first(), pos.get(1), pos.get(2)) else {
        if !pos.is_empty() {
            return (
                2,
                "sy sources: use 'sources drift <workspace> [<source> <item> keep|put-back]'"
                    .to_owned(),
            );
        }
        let state = match flag(rest, "--state")
            .map(PathBuf::from)
            .or_else(|| sy_source::listen::state_path(root))
        {
            Some(p) => match sy_source::listen::State::load(&p) {
                Ok(s) => Some(s),
                Err(e) => return (1, format!("sy sources: {e}")),
            },
            None => None,
        };
        let found = drift::audit(root, &lock, state.as_ref());
        if json {
            return (0, serde_json::to_string_pretty(&found).unwrap_or_default());
        }
        if found.is_empty() {
            return (0, "Every adopted item matches its pin.".to_owned());
        }
        let lines: Vec<String> = found
            .iter()
            .map(|d| {
                let kind = serde_json::to_value(d.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                format!("{kind}: {}", d.summary)
            })
            .collect();
        return (0, lines.join("\n"));
    };
    let proposal = match *what {
        "keep" => {
            let today = now().get(..10).unwrap_or_default().to_owned();
            drift::keep(root, &lock, source, item, &today)
        }
        "put-back" => {
            let Some(cache) = flag(rest, "--cache")
                .map(PathBuf::from)
                .or_else(sy_source::Context::default_cache)
            else {
                return (
                    2,
                    "sy sources: no cache folder; pass --cache <dir>".to_owned(),
                );
            };
            drift::put_back(
                root,
                &lock,
                source,
                item,
                &sy_source::Context::new(root, cache),
            )
        }
        other => return (2, format!("sy sources: {other}: use keep or put-back")),
    };
    let p = match proposal {
        Ok(p) => p,
        Err(e) => return (1, format!("sy sources: {e}")),
    };
    let mut ws_args = vec![root.to_string_lossy().into_owned()];
    ws_args.extend(rest.iter().cloned());
    let (_, store) = match open_store("sources", &ws_args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let device = flag(rest, "--device").unwrap_or("unknown");
    let meta = sy_write::store::Meta {
        fence: None,
        review: Some(review_of(root, &p)),
        record: Some(drift::drift_record(&p, "synapse", device)),
        notice: None,
        asked: None,
    };
    match store.save_with(&p, &now(), &meta) {
        Ok(saved) if json => (
            0,
            serde_json::to_string_pretty(&saved_json(&saved)).unwrap_or_default(),
        ),
        Ok(saved) => (
            0,
            format!(
                "{}\n\nSaved as proposal {}. Apply it with: sy apply {} {}",
                p.diff(),
                saved.id,
                root.display(),
                saved.id
            ),
        ),
        Err(e) => (1, format!("sy sources: {e}")),
    }
}

/// `sy sources mute|unmute|listen|check|inbox <workspace> …` (Stage L item L2.3): mute and the
/// listener. mute, unmute and listen save a proposal on sources.lock; check runs one pass of the
/// listener now; inbox shows what it found. Nothing here writes the workspace directly.
fn sources_listen(
    sub: &str,
    root: &std::path::Path,
    rest: &[String],
    pos: &[&str],
    json: bool,
) -> (u8, String) {
    use sy_source::listen;
    let state = match flag(rest, "--state")
        .map(PathBuf::from)
        .or_else(|| listen::state_path(root))
    {
        Some(p) => p,
        None => {
            return (
                2,
                "sy sources: no data folder; pass --state <file>".to_owned(),
            );
        }
    };
    match sub {
        "inbox" => {
            if let Some(id) = flag(rest, "--read") {
                return match listen::State::with(&state, |s| s.mark_read(&[id])) {
                    Ok(0) => (2, format!("sy sources: no inbox entry {id}")),
                    Ok(_) => (0, format!("Marked {id} read.")),
                    Err(e) => (1, format!("sy sources: {e}")),
                };
            }
            let st = match listen::State::load(&state) {
                Ok(s) => s,
                Err(e) => return (1, format!("sy sources: {e}")),
            };
            if json {
                return (
                    0,
                    serde_json::to_string_pretty(&st.inbox).unwrap_or_default(),
                );
            }
            if st.inbox.is_empty() {
                return (0, "The listener's inbox is empty.".to_owned());
            }
            let mut out = String::new();
            for e in st.inbox.iter().rev() {
                let tags = [
                    (!e.read).then_some("new"),
                    e.muted.then_some("muted"),
                    e.adopted().then_some("adopted"),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
                out.push_str(&format!("{} {} [{}] {}\n", e.at, e.source, tags, e.id));
                for c in &e.changes {
                    let how = match c.how {
                        listen::How::Added => "added",
                        listen::How::Changed => "changed",
                        listen::How::Removed => "removed",
                    };
                    let p = c
                        .proposal
                        .as_deref()
                        .map(|p| format!(" (proposal {p})"))
                        .unwrap_or_default();
                    out.push_str(&format!("  {how:<8} {}{p}\n", c.path));
                }
            }
            (0, out.trim_end().to_owned())
        }
        "check" => {
            let Some(cache) = flag(rest, "--cache")
                .map(PathBuf::from)
                .or_else(sy_source::Context::default_cache)
            else {
                return (
                    2,
                    "sy sources: no cache folder; pass --cache <dir>".to_owned(),
                );
            };
            let (_, store) = match open_store("sources", rest) {
                Ok(x) => x,
                Err(e) => return e,
            };
            let cx = sy_source::Context::new(root, cache);
            // Each update arrives with its review context and an `adopt` record (L1.5, X3).
            let device = flag(rest, "--device").unwrap_or("unknown").to_owned();
            let meta = |p: &sy_write::Proposal| sy_write::store::Meta {
                fence: None,
                review: Some(review_of(root, p)),
                record: Some(listen::adopt_record(p, "synapse", &device)),
                notice: None,
                asked: None,
            };
            let with = listen::WithMeta {
                store: &store,
                meta: &meta,
            };
            let pass = match listen::run(root, &cx, &state, &with, chrono::Utc::now(), true) {
                Ok(p) => p,
                Err(e) => return (1, format!("sy sources: {e}")),
            };
            let code = u8::from(!pass.failed.is_empty());
            if json {
                return (
                    code,
                    serde_json::to_string_pretty(&pass).unwrap_or_default(),
                );
            }
            let mut out = format!(
                "Checked {} source{}: {} new in the inbox, {} proposal{}.",
                pass.checked.len(),
                if pass.checked.len() == 1 { "" } else { "s" },
                pass.entries.len(),
                pass.proposals.len(),
                if pass.proposals.len() == 1 { "" } else { "s" },
            );
            for (id, e) in &pass.failed {
                out.push_str(&format!("\n{id}: {e}"));
            }
            (code, out)
        }
        _ => {
            let lock = match sy_write::sources::read(root) {
                Ok(Some(l)) => l,
                Ok(None) => return (2, "sy sources: there is no sources.lock yet".to_owned()),
                Err(e) => return (1, format!("sy sources: {e}")),
            };
            let Some(id) = pos.first() else {
                return (
                    2,
                    format!("sy sources: use 'sources {sub} <workspace> <source>'"),
                );
            };
            let edit = match sub {
                "mute" => listen::mute(&lock, id, true),
                "unmute" => listen::mute(&lock, id, false),
                _ => match pos.get(1) {
                    Some(every) => listen::listen_every(&lock, id, every),
                    None => {
                        return (
                            2,
                            "sy sources: use 'sources listen <workspace> <source> <every>|off'"
                                .to_owned(),
                        );
                    }
                },
            };
            let edit = match edit {
                Ok(e) => e,
                Err(e) => return (2, format!("sy sources: {e}")),
            };
            match sy_write::sources::propose(root, &edit.lock, &edit.title, &edit.why) {
                Ok(Some(p)) => save_and_show("sources", rest, &p, json),
                Ok(None) => (0, "Nothing to change.".to_owned()),
                Err(e) => (1, format!("sy sources: {e}")),
            }
        }
    }
}

/// `sy sources index`: every item of every connected source, in order, with its switch.
fn sources_index(
    root: &std::path::Path,
    lock: &sy_model::sources::SourcesLock,
    rest: &[String],
    kind: Option<sy_model::sources::ItemKind>,
    json: bool,
) -> (u8, String) {
    let Some(cache) = flag(rest, "--cache")
        .map(PathBuf::from)
        .or_else(sy_source::Context::default_cache)
    else {
        return (
            2,
            "sy sources: no cache folder; pass --cache <dir>".to_owned(),
        );
    };
    let cx = sy_source::Context::new(root, cache);
    let mut listings = Vec::new();
    let mut failed = Vec::new();
    for (id, r) in sy_source::list_all(lock, &cx) {
        match r {
            Ok(l) => listings.push(l),
            Err(e) => failed.push(format!("{id}: can't list it: {e}")),
        }
    }
    let ix = sy_source::switches::index(lock, &listings);
    let live_only = rest.iter().any(|a| a == "--live");
    let shown: Vec<&sy_index::sources::Entry> = ix
        .entries()
        .iter()
        .filter(|e| kind.is_none_or(|k| e.kind == k) && (!live_only || e.live))
        .collect();
    let code = u8::from(!failed.is_empty());
    if json {
        let v = serde_json::json!({"items": shown, "notes": ix.notes, "failed": failed});
        return (code, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let mut out = String::new();
    let mut last = None;
    for e in &shown {
        if last != Some(e.kind) {
            out.push_str(&format!(
                "{}:
",
                e.kind.as_str()
            ));
            last = Some(e.kind);
        }
        let state = match (e.on, e.muted) {
            (true, false) => "on",
            (true, true) => "muted",
            (false, _) => "off",
        };
        out.push_str(&format!(
            "  {state:<6} {:<24} {}
",
            e.source, e.path
        ));
    }
    if shown.is_empty() {
        out.push_str("No items.\n");
    }
    for n in ix.notes.iter().chain(&failed) {
        out.push_str(&format!("note: {n}\n"));
    }
    (code, out.trim_end().to_owned())
}

/// `sy sources items`: the one index over every source (Stage L item L3.2), by kind. The workspace
/// is indexed with the dialect it fits; every other source is listed through its connector, unless
/// `--stored` reads the listings a `--db` index already holds.
fn sources_items(
    root: &std::path::Path,
    lock: &sy_model::sources::SourcesLock,
    rest: &[String],
    json: bool,
) -> (u8, String) {
    use sy_index::items::{ItemQuery, ItemState};
    let fail = |e: String| (1, format!("sy sources: {e}"));
    let kind = match flag(rest, "--kind") {
        Some(k) => match sy_model::sources::ItemKind::parse(k) {
            Some(k) => Some(k),
            None => return (2, format!("sy sources: {k} isn't an item kind")),
        },
        None => None,
    };
    let state = match flag(rest, "--state").map(str::parse::<ItemState>) {
        Some(Ok(s)) => Some(s),
        Some(Err(e)) => return (2, format!("sy sources: {e}")),
        None => None,
    };
    let stored = rest.iter().any(|a| a == "--stored");
    let (dialect, _) = sy_index::Dialects::builtin().detect(root);
    // A file only when --db names one: the default index file is the tray service's, read with
    // its own layout, and opening it with another would rebuild its cache.
    let opened = match flag(rest, "--db") {
        Some(db) => sy_index::Index::open(std::path::Path::new(db), root, dialect),
        None if stored => return (2, "sy sources: --stored needs --db <file>".to_owned()),
        None => sy_index::Index::open_in_memory(root, dialect),
    };
    let mut ix = match opened {
        Ok(ix) => ix,
        Err(e) => return fail(e.to_string()),
    };
    let synced = ix
        .refresh_delta()
        .and_then(|(_, d)| ix.sync_items(Some(&d)));
    if let Err(e) = synced {
        return fail(e.to_string());
    }
    let mut failed = Vec::new();
    if !stored {
        let Some(cache) = flag(rest, "--cache")
            .map(PathBuf::from)
            .or_else(sy_source::Context::default_cache)
        else {
            return (
                2,
                "sy sources: no cache folder; pass --cache <dir>".to_owned(),
            );
        };
        let cx = sy_source::Context::new(root, cache);
        match sy_source::indexed::refresh(&mut ix, lock, &cx, None) {
            Ok(done) => failed.extend(
                done.into_iter()
                    .filter_map(|r| r.result.err().map(|e| format!("{}: {e}", r.source))),
            ),
            Err(e) => return fail(e),
        }
    }
    let q = ItemQuery {
        kind,
        source: flag(rest, "--source").map(str::to_owned),
        state,
        live: rest.iter().any(|a| a == "--live"),
        text: None,
    };
    let (items, kinds, sources, notes) = match (
        ix.items(&q),
        ix.item_kinds(q.source.as_deref()),
        ix.item_sources(),
        ix.item_notes(),
    ) {
        (Ok(i), Ok(k), Ok(s), Ok(n)) => (i, k, s, n),
        (Err(e), ..) | (_, Err(e), ..) | (_, _, Err(e), _) | (.., Err(e)) => {
            return fail(e.to_string());
        }
    };
    let code = u8::from(!failed.is_empty());
    if json {
        let v = serde_json::json!({
            "items": items, "kinds": kinds, "sources": sources, "notes": notes, "failed": failed
        });
        return (code, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let mut out = String::new();
    for k in &kinds {
        let shown: Vec<_> = items.iter().filter(|i| i.kind == k.kind).collect();
        if shown.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{} ({} on, {} muted, {} off):\n",
            k.kind.as_str(),
            k.on,
            k.muted,
            k.off
        ));
        for i in shown {
            out.push_str(&format!(
                "  {:<6} {:<24} {}\n",
                i.state.as_str(),
                i.source,
                i.path
            ));
        }
    }
    if items.is_empty() {
        out.push_str("No items.\n");
    }
    out.push_str("sources:\n");
    for s in &sources {
        let muted = if s.muted { ", muted" } else { "" };
        let err = s
            .error
            .as_deref()
            .map(|e| format!(" (last listing failed: {e})"))
            .unwrap_or_default();
        out.push_str(&format!(
            "  {} ({}{muted}): {} items, {} on, {} live{err}\n",
            s.id,
            serde_json::to_value(s.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            s.items,
            s.on,
            s.live
        ));
    }
    for n in notes.iter().chain(&failed) {
        out.push_str(&format!("note: {n}\n"));
    }
    (code, out.trim_end().to_owned())
}

/// `sy catalog check|show|index|pin` (Stage L item L6.4): the starter-persona catalog. Only `pin`
/// writes, and only `catalog.lock` in the catalog's own folder, never a workspace.
fn catalog(args: &[String]) -> (u8, String) {
    use sy_source::catalog::{self as cat, bundle, index};
    let usage = "sy catalog: use 'catalog check', 'catalog show [<persona>]', 'catalog index' or 'catalog pin'. Run 'sy --help'.";
    let sub = args.first().map(String::as_str);
    let rest = args.get(1..).unwrap_or_default();
    let pos = positionals(rest, &["--dir", "--mirror", "--cache", "--today"]);
    let json = rest.iter().any(|a| a == "--json");
    let dir = PathBuf::from(flag(rest, "--dir").unwrap_or(cat::DIR));
    let c = match cat::Catalog::load(&dir) {
        Ok(c) => c,
        Err(problems) => {
            return (
                1,
                format!(
                    "sy catalog: {} can't be read:\n- {}",
                    dir.display(),
                    problems.join("\n- ")
                ),
            );
        }
    };
    let context = || -> Result<sy_source::Context, String> {
        let cache = flag(rest, "--cache")
            .map(PathBuf::from)
            .or_else(sy_source::Context::default_cache)
            .ok_or_else(|| "sy catalog: no cache folder; pass --cache <dir>".to_owned())?;
        Ok(sy_source::Context::new(&dir, cache))
    };
    let opts = index::Options {
        mirror: flag(rest, "--mirror").map(PathBuf::from),
    };
    let show_index = |ix: &index::Index| -> String {
        let mut out = String::new();
        for r in &ix.items {
            let state = serde_json::to_value(&r.verdict)
                .ok()
                .and_then(|v| v.get("state").and_then(|s| s.as_str().map(str::to_owned)))
                .unwrap_or_default();
            let found = r.detected.as_ref().map_or("", |d| d.spdx.as_str());
            out.push_str(&format!(
                "  {state:<20} {:<16} {}/{}\n",
                found, r.source, r.path
            ));
            match &r.verdict {
                index::Verdict::LicenceDiffers { declared, found } => {
                    out.push_str(&format!(
                        "      declared {declared}, its files say {found}\n"
                    ));
                }
                index::Verdict::Drift { pinned, now } => {
                    out.push_str(&format!("      pinned {pinned}, now {now}\n"));
                }
                index::Verdict::SourceFailed { message }
                | index::Verdict::Unreadable { message } => {
                    out.push_str(&format!("      {message}\n"));
                }
                _ => {}
            }
        }
        out
    };
    match sub {
        Some("check") => {
            let problems = c.check();
            let copied = c.copied_items();
            let unpinned: Vec<String> = copied
                .keys()
                .filter(|(s, p)| c.pin(s, p).is_none())
                .map(|(s, p)| format!("{s}/{p}"))
                .collect();
            if json {
                let v = serde_json::json!({
                    "ok": problems.is_empty(),
                    "problems": problems,
                    "personas": c.starters().count(),
                    "sources": c.sources.len(),
                    "items": copied.len(),
                    "unpinned": unpinned,
                });
                return (
                    u8::from(!problems.is_empty()),
                    serde_json::to_string_pretty(&v).unwrap_or_default(),
                );
            }
            let head = format!(
                "{} starter kits, {} sources, {} items to copy, {} pinned.",
                c.starters().count(),
                c.sources.len(),
                copied.len(),
                copied.len() - unpinned.len()
            );
            if problems.is_empty() {
                (0, format!("{head}\nThe catalog meets its rules."))
            } else {
                (
                    1,
                    format!(
                        "{head}\n{} problems:\n- {}",
                        problems.len(),
                        problems.join("\n- ")
                    ),
                )
            }
        }
        Some("show") => {
            let list = match pos.first() {
                Some(key) => match bundle::bundle(&c, key) {
                    Ok(b) => vec![b],
                    Err(e) => return (2, format!("sy catalog: {e}")),
                },
                None => bundle::bundles(&c),
            };
            if json {
                return (0, serde_json::to_string_pretty(&list).unwrap_or_default());
            }
            let mut out = String::new();
            for b in &list {
                out.push_str(&format!(
                    "{}. {}{}: {}\n   method: {}; filing: {}; done gate: {}\n   {} skills and {} connectors on, {} add-ons, {} Synapse defaults, {} links\n",
                    b.number,
                    b.name,
                    if b.default { " (the default)" } else { "" },
                    b.summary,
                    b.method,
                    b.filing,
                    b.gate,
                    b.counts.skills,
                    b.counts.connectors,
                    b.counts.add_ons,
                    b.counts.defaults,
                    b.counts.links
                ));
                if !pos.is_empty() {
                    for i in &b.items {
                        let p = &i.provenance;
                        out.push_str(&format!(
                            "   {} {:<28} {:<14} {}@{} {}\n",
                            if i.on { "on " } else { "off" },
                            i.name,
                            p.licence,
                            p.location,
                            &p.commit[..p.commit.len().min(12)],
                            p.path
                        ));
                    }
                    for d in &b.defaults {
                        out.push_str(&format!("   on  {:<28} starter-default\n", d.id));
                    }
                    for l in &b.links {
                        out.push_str(&format!("   link {}: {}\n", l.name, l.why));
                    }
                }
            }
            (0, out.trim_end().to_owned())
        }
        Some("index") => {
            let cx = match context() {
                Ok(cx) => cx,
                Err(e) => return (2, e),
            };
            let ix = index::index(&c, &cx, &opts, index::At::Pinned);
            let bad = !ix.ok(true);
            if json {
                return (
                    u8::from(bad),
                    serde_json::to_string_pretty(&ix).unwrap_or_default(),
                );
            }
            let head = if bad {
                "Some items don't match their manifest or their pin:"
            } else {
                "Every item matches its manifest and its pin:"
            };
            (
                u8::from(bad),
                format!("{head}\n{}", show_index(&ix).trim_end()),
            )
        }
        Some("pin") => {
            let cx = match context() {
                Ok(cx) => cx,
                Err(e) => return (2, e),
            };
            let problems = c.check();
            // Pins can fix a stale lock, so only the manifests' own rules stop a pin.
            let blocking: Vec<&String> = problems
                .iter()
                .filter(|p| !p.starts_with(cat::LOCK))
                .collect();
            if !blocking.is_empty() {
                return (
                    1,
                    format!(
                        "sy catalog: fix the manifests first:\n- {}",
                        blocking
                            .iter()
                            .map(|s| s.as_str())
                            .collect::<Vec<_>>()
                            .join("\n- ")
                    ),
                );
            }
            let today = flag(rest, "--today")
                .map(str::to_owned)
                .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
            let pinned = match index::pin(&c, &cx, &opts, &today) {
                Ok(p) => p,
                Err(e) => return (1, format!("sy catalog: {e}")),
            };
            let path = match index::write_lock(&dir, &pinned.lock) {
                Ok(p) => p,
                Err(e) => return (1, format!("sy catalog: {e}")),
            };
            let bad = !pinned.index.ok(false);
            if json {
                return (
                    u8::from(bad),
                    serde_json::to_string_pretty(&pinned).unwrap_or_default(),
                );
            }
            let mut out = format!(
                "Pinned {} of {} items in {}.\n",
                pinned.lock.entries.len(),
                pinned.index.items.len(),
                path.display()
            );
            if !pinned.kept.is_empty() {
                out.push_str(&format!(
                    "Kept the old pin (source unreachable): {}\n",
                    pinned.kept.join(", ")
                ));
            }
            if !pinned.dropped.is_empty() {
                out.push_str(&format!(
                    "Dropped from the bundles: {}\n",
                    pinned.dropped.join(", ")
                ));
            }
            if bad {
                out.push_str("Not pinned:\n");
                let problems = index::Index {
                    items: pinned.index.problems().cloned().collect(),
                };
                out.push_str(&show_index(&problems));
            }
            (u8::from(bad), out.trim_end().to_owned())
        }
        _ => (2, usage.to_owned()),
    }
}

/// `sy apply <workspace> <proposal> [--db <file>] [--json]`: applies a saved proposal, all or
/// nothing, if no file changed since it was made.
fn apply_saved(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--db", "--runs"]);
    let Some(id) = pos.get(1) else {
        return (
            2,
            "sy apply: name the workspace and the proposal. 'sy proposals <workspace>' lists them."
                .to_owned(),
        );
    };
    let (root, store) = match open_store("apply", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let mut saved = match store.load(id) {
        Ok(s) => s,
        Err(e) => return (2, format!("sy apply: {e}")),
    };
    if saved.state == sy_write::store::State::Applied {
        return (2, format!("sy apply: {id} is already applied"));
    }
    // With its change-ledger row, when it carries an evaluator record (Stage L L1.5).
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let done = match sy_write::ledger::apply(&root, &mut saved, sy_write::proposal::QUIET, &ts) {
        Ok(d) => d,
        Err(e) => return (1, format!("sy apply: nothing written: {e}")),
    };
    saved.state = sy_write::store::State::Applied;
    saved.written = done.written.iter().map(|c| c.path.clone()).collect();
    saved.created_dirs = done.created_dirs.clone();
    if let Err(e) = store.update(&saved) {
        return (
            1,
            format!("sy apply: applied, but the record wasn't saved: {e}"),
        );
    }
    // A reviewed harness proposal: its new hash is what the gate now accepts (Stage H item 11).
    if let Ok(runs) = harness_runs_dir("apply", &root, args)
        && let Err(e) =
            sy_harness::propose::record_applied(&root, &runs, &saved.written, id, &now())
    {
        return (
            1,
            format!("sy apply: applied, but the harness approval wasn't recorded: {e}"),
        );
    }
    // A course correction (Stage L L3.7): its notice was written with it; its directions are
    // proposed again from where its files are now, as a linked proposal.
    let follow = if sy_write::correction::is_correction(&saved) {
        Some(sy_direct::corrections::save_follow_up(
            &store,
            &root,
            &saved,
            &now(),
        ))
    } else {
        None
    };
    if args.iter().any(|a| a == "--json") {
        let mut v = saved_json(&saved);
        match &follow {
            Some(Ok(Some(f))) => v["follow_up"] = serde_json::json!(f.id),
            Some(Err(e)) => v["follow_up_error"] = serde_json::json!(e),
            _ => {}
        }
        return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let ws = args.first().map_or("<workspace>", String::as_str);
    let mut out = format!(
        "Applied {id}: {} files written. Undo: sy undo {ws} {id}",
        saved.written.len()
    );
    if let Some(n) = &saved.notice {
        out.push_str(&format!(
            "\nNotice {} written: the next agent is told what changed.",
            n.id
        ));
    }
    match follow {
        Some(Ok(Some(f))) => out.push_str(&format!(
            "\nIts directions are proposed again as {}: sy apply {ws} {}",
            f.id, f.id
        )),
        Some(Err(e)) => out.push_str(&format!("\nIts directions couldn't be proposed: {e}")),
        _ => {}
    }
    (0, out)
}

/// `sy undo <workspace> [<proposal>] [--db <file>] [--json]`: puts back what an applied proposal
/// wrote (the latest, when none is named), if nothing changed those files since.
fn undo_saved(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--db"]);
    let (root, store) = match open_store("undo", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let mut saved = match pos.get(1) {
        Some(id) => match store.load(id) {
            Ok(s) => s,
            Err(e) => return (2, format!("sy undo: {e}")),
        },
        None => match store.list().map(|l| {
            l.into_iter()
                .rev()
                .find(|s| s.state == sy_write::store::State::Applied)
        }) {
            Ok(Some(s)) => s,
            Ok(None) => return (2, "sy undo: no applied proposal to undo".to_owned()),
            Err(e) => return (1, format!("sy undo: {e}")),
        },
    };
    if saved.state != sy_write::store::State::Applied {
        return (2, format!("sy undo: {} isn't applied", saved.id));
    }
    // The ledger is append-only: a row the proposal wrote gets a closing verdict (L1.5).
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    if let Err(e) = sy_write::ledger::undo(&root, &saved, &ts) {
        return (1, format!("sy undo: nothing written: {e}"));
    }
    saved.state = sy_write::store::State::Undone;
    if let Err(e) = store.update(&saved) {
        return (
            1,
            format!("sy undo: undone, but the record wasn't saved: {e}"),
        );
    }
    if args.iter().any(|a| a == "--json") {
        return (
            0,
            serde_json::to_string_pretty(&saved_json(&saved)).unwrap_or_default(),
        );
    }
    (
        0,
        format!(
            "Undid {}: {} files put back.",
            saved.id,
            saved.written.len()
        ),
    )
}

/// `sy proposals <workspace> [--db <file>] [--json]`: the saved proposals, oldest first.
fn proposals(args: &[String]) -> (u8, String) {
    let (_, store) = match open_store("proposals", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let list = match store.list() {
        Ok(l) => l,
        Err(e) => return (1, format!("sy proposals: {e}")),
    };
    if args.iter().any(|a| a == "--json") {
        let rows: Vec<serde_json::Value> = list.iter().map(saved_json).collect();
        return (0, serde_json::to_string_pretty(&rows).unwrap_or_default());
    }
    if list.is_empty() {
        return (0, "No saved proposals.".to_owned());
    }
    let rows: Vec<String> = list
        .iter()
        .map(|s| {
            format!(
                "{:<40} {:<9} {} files  {}",
                s.id,
                format!("{:?}", s.state).to_lowercase(),
                s.changes.len(),
                s.created
            )
        })
        .collect();
    (0, rows.join("\n"))
}

/// `sy surfaces [--endpoints] [--json]`: the agent apps on this computer (Stage 2 item 13).
fn surfaces(args: &[String]) -> (u8, String) {
    let catalog = match sy_surface::catalog() {
        Ok(c) => c,
        Err(e) => return (1, format!("sy surfaces: {e}")),
    };
    let env = sy_surface::Env::here(args.iter().any(|a| a == "--endpoints"));
    let apps = sy_surface::probe(&catalog, &env);
    if args.iter().any(|a| a == "--json") {
        return (0, serde_json::to_string_pretty(&apps).unwrap_or_default());
    }
    let found: Vec<&sy_surface::AgentApp> = apps.iter().filter(|a| a.detected).collect();
    let mut out = format!(
        "{} of {} agent apps found on this computer ({}).",
        found.len(),
        apps.len(),
        sy_surface::OS
    );
    for a in found {
        let here = a.locations.iter().filter(|l| l.exists).count();
        let version = a
            .detect
            .iter()
            .find_map(|d| d.version.clone())
            .map(|v| format!(" {v}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "\n  {}{version}: {here} of {} places it reads exist",
            a.label,
            a.locations.len()
        ));
        for l in a.locations.iter().filter(|l| l.over_limit) {
            out.push_str(&format!("\n    over its size limit: {}", l.path));
        }
    }
    (0, out)
}

/// Python's `json.dumps` of a string (ensure_ascii): non-ASCII as `\\uXXXX`, surrogate pairs above
/// the BMP, so `close_out` reads exactly as `skill-loadset.py` writes it.
fn py_json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `sy route <workspace> "<request>" [--json] [--hints] [--project=<id>|outside] [--chat=<id>]
/// [--can-ask]`: the load set, in `skill-loadset.py`'s
/// formats (text, or JSON with `--json`), exiting 2 when nothing loads, as it does. `--hints` adds
/// the Layer 0 hint lines and timings.
fn route(args: &[String]) -> (u8, String) {
    let positional: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let [root, request] = positional[..] else {
        return (
            2,
            "sy route: name the workspace folder and the request. Run 'sy --help'.".to_owned(),
        );
    };
    if request.trim().is_empty() {
        return (2, "sy route: the request is empty".to_owned());
    }
    let start = std::time::Instant::now();
    let router = sy_route::Router::load(std::path::Path::new(root));
    let loaded = start.elapsed();
    let value = |name: &str| {
        let mut all = args.iter();
        all.find_map(|a| a.strip_prefix(name).map(str::to_owned))
    };
    let asking = sy_route::integrations::Asking {
        project: value("--project="),
        chat: value("--chat="),
        can_ask: if args.iter().any(|a| a == "--can-ask") {
            sy_route::order::CanAsk::Line
        } else {
            sy_route::order::CanAsk::None
        },
        ..sy_route::integrations::Asking::default()
    };
    let (project, caller) = asking.split();
    let route = router.route_for(request, &project, &caller);
    let answered = start.elapsed() - loaded;
    let ls = &route.load_set;
    let close_out = format!(
        "python3 09-tools/close-out-dispatch.py --from-prompt {} --run",
        py_json_str(request)
    );
    let code = if ls.load.is_empty() { 2 } else { 0 };
    let text = if args.iter().any(|a| a == "--json") {
        let list = |v: &[String]| -> String {
            if v.is_empty() {
                "[]".to_owned()
            } else {
                let items: Vec<String> = v
                    .iter()
                    .map(|x| format!("    {}", py_json_str(x)))
                    .collect();
                format!("[\n{}\n  ]", items.join(",\n"))
            }
        };
        format!(
            "{{\n  \"matched\": {},\n  \"load\": {},\n  \"paths\": {},\n  \"suggest\": {},\n  \"lenses\": {},{}\n  \"close_out\": {}\n}}",
            list(&ls.matched),
            list(&ls.load),
            list(&ls.paths),
            list(&ls.suggest),
            list(&ls.lenses),
            route.integrated.as_ref().map_or_else(String::new, |i| {
                let v = serde_json::to_string(i).unwrap_or_default();
                format!("\n  \"integrated\": {v},")
            }),
            py_json_str(&close_out)
        )
    } else {
        let join = |v: &[String]| {
            if v.is_empty() {
                "(none)".to_owned()
            } else {
                v.join(", ")
            }
        };
        let mut lines = vec![
            "# skill-loadset".to_owned(),
            String::new(),
            format!("matched: {}", join(&ls.matched)),
            "load:".to_owned(),
        ];
        if ls.paths.is_empty() {
            lines.push(if router.reference_tools {
                "  (none — try python3 09-tools/vault-retrieve.py \"…\")".to_owned()
            } else {
                "  (none — no skill's triggers match; search the workspace's files)".to_owned()
            });
        } else {
            lines.extend(ls.paths.iter().map(|p| format!("  {p}")));
        }
        if let Some(i) = route.integrated.as_ref().filter(|i| !i.lines.is_empty()) {
            lines.push("integrations:".to_owned());
            lines.extend(i.lines.iter().map(|l| format!("  {l}")));
        }
        lines.push(format!("suggest: {}", join(&ls.suggest)));
        lines.push(format!("lenses (after produce): {}", join(&ls.lenses)));
        lines.push(format!("close_out: {close_out}"));
        lines.push(String::new());
        lines.push("Read the load paths foundation-first. Do not ingest skills.registry.json. After producing, run close_out — exit 0 is not verified for SKIP classes.".to_owned());
        let mut t = lines.join("\n");
        if args.iter().any(|a| a == "--hints") {
            t.push_str("\n\n# Layer 0 hints\n");
            for w in &router.warnings {
                t.push_str(&format!("warning: {w}\n"));
            }
            for line in route.hints.lines.iter().chain(&route.hints.followthrough) {
                t.push_str(&format!("{line}\n"));
            }
            t.push_str(&format!(
                "Read {} skills in {:.1} ms; answered in {:.2} ms.",
                router.skill_count(),
                loaded.as_secs_f64() * 1000.0,
                answered.as_secs_f64() * 1000.0
            ));
        }
        t
    };
    if code != 0 {
        println!("{text}");
        return (code, String::new());
    }
    (0, text)
}

/// `sy routing test <workspace> [--cases <file>] [--json] [--strict] [--all] [--max-tokens <n>]`:
/// the routing suite (plan 11). The cases file defaults to the workspace's own
/// `02-shared-references/skill-routing-cases.jsonl` when it has one.
fn routing(args: &[String]) -> (u8, String) {
    use sy_route::suite::{self, Severity};
    let usage = "sy routing test|hubs: name the workspace folder. Run 'sy --help'.".to_owned();
    if args.first().map(String::as_str) == Some("hubs") {
        return routing_hubs(&args[1..]);
    }
    if args.first().map(String::as_str) != Some("test") {
        return (2, usage);
    }
    let rest = &args[1..];
    let valued = ["--cases", "--max-tokens", "--exceptions"];
    let mut positional = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        if valued.contains(&rest[i].as_str()) {
            i += 2;
            continue;
        }
        if !rest[i].starts_with("--") {
            positional.push(&rest[i]);
        }
        i += 1;
    }
    let [root] = positional[..] else {
        return (2, usage);
    };
    let root = std::path::Path::new(root);
    if !root.is_dir() {
        return (
            2,
            format!("sy routing test: {} is not a folder", root.display()),
        );
    }
    let mut budget = suite::Budget::default();
    if let Some(n) = flag(rest, "--max-tokens") {
        match n.parse() {
            Ok(n) => budget.tokens_p95 = n,
            Err(_) => {
                return (
                    2,
                    format!("sy routing test: --max-tokens takes a number, not {n}"),
                );
            }
        }
    }
    // The same suite on directions too (Stage L item L3.5: X9, X10 and the route files' X8
    // check), unless `--no-directions`, which a workspace's CI uses (D276).
    let options = sy_direct::suite::Options {
        directions: !rest.iter().any(|a| a == "--no-directions"),
        cases: flag(rest, "--cases").map(PathBuf::from),
        exceptions: flag(rest, "--exceptions").map(PathBuf::from),
        budget,
    };
    let (report, directions, exceptions) = match sy_direct::suite::workspace(root, &options, &now())
    {
        Ok(r) => (r.report, r.directions, r.exceptions),
        Err(e) => return (2, format!("sy routing test: {e}")),
    };
    let strict = rest.iter().any(|a| a == "--strict");
    let code = if report.failed() > 0 || (strict && report.warned() > 0) {
        1
    } else {
        0
    };
    if rest.iter().any(|a| a == "--json") {
        let mut j = serde_json::to_value(&report).unwrap_or_default();
        if let Some(d) = &directions {
            j["directions"] = serde_json::to_value(d).unwrap_or_default();
        }
        return (code, serde_json::to_string_pretty(&j).unwrap_or_default());
    }
    let m = &report.metrics;
    let pct = |x: f64| format!("{:.1}%", x * 100.0);
    let mut out = vec![
        format!(
            "Routing suite on {} ({} dialect): {}",
            root.display(),
            report.dialect,
            report.status.to_uppercase()
        ),
        format!(
            "  {} skills, {} triggers; {} failures, {} warnings",
            m.skills,
            m.triggers,
            report.failed(),
            report.warned()
        ),
        format!("  own triggers reach their skill: {}", pct(m.own_recall)),
        format!(
            "  description phrases reach their skill: {}",
            m.description_recall
                .map_or("no quoted phrases".to_owned(), |r| format!(
                    "{} of {} ({})",
                    (r * m.description_phrases as f64).round(),
                    m.description_phrases,
                    pct(r)
                ))
        ),
        format!(
            "  reach: {} direct, {} through a chain, {} as a lens, {} by a curated route, {} only through hub prose, {} unreachable",
            m.reach.direct,
            m.reach.via_chain,
            m.reach.as_lens,
            m.reach.curated,
            m.reach.hub_prose,
            m.reach.unreachable
        ),
        format!(
            "  everyday sentences that load a skill: {}",
            pct(m.noise_fire_rate)
        ),
        format!(
            "  your routing cases: {} of {}",
            m.hand_passed, m.hand_cases
        ),
        format!(
            "  accepted exceptions: {} finding(s) and {} hub section(s), by {} exception(s)",
            report.accepted.len(),
            m.accepted_sections,
            exceptions
        ),
        format!(
            "  tokens per answer p50 / p95 / max: {} / {} / {} (budget p95 {}); longest chain {}",
            m.tokens_p50, m.tokens_p95, m.tokens_max, report.budget.tokens_p95, m.chain_max
        ),
        format!(
            "  time per answer p95 / max: {} / {} µs",
            m.micros_p95, m.micros_max
        ),
        format!(
            "  answers loading a foundation late (across chains): {}",
            m.foundation_late
        ),
    ];
    if let Some(d) = &directions {
        let t = &d.tokens;
        let pct = |saved: f64| format!("{:.1}%", saved * 100.0);
        out.push(format!(
            "  directions: {} routed items; {} of {} skills read a fresh summary; route files {}, {} stale, {} out of date",
            d.routed, t.with_summaries, t.skills, d.route_files.files, d.route_files.stale, d.route_files.out_of_date
        ));
        out.push(format!(
            "  tokens to reach every skill: today {} (route files {} each time), directions {} ({} saved; {} against the chain's files alone), from the route files {}",
            t.by_skill.today, t.map, t.by_skill.call, pct(t.saving), pct(t.saving_over_floor), t.by_skill.route_file
        ));
        out.push(format!(
            "  tokens to answer every own trigger: today {}, directions {}",
            t.by_request.today, t.by_request.call
        ));
    }
    out.extend([
        String::new(),
        "Family        run   pass  fail  warn".to_owned(),
    ]);
    for (name, t) in &report.families {
        out.push(format!(
            "{name:<12} {:>5} {:>6} {:>5} {:>5}",
            t.run, t.passed, t.failed, t.warned
        ));
    }
    let all = rest.iter().any(|a| a == "--all");
    let mut shown: std::collections::BTreeMap<(Severity, &str), usize> = Default::default();
    let mut hidden: std::collections::BTreeMap<(Severity, String), usize> = Default::default();
    for f in &report.findings {
        let n = shown.entry((f.severity, f.family.as_str())).or_default();
        if !all && *n >= 12 {
            *hidden.entry((f.severity, f.family.clone())).or_default() += 1;
            continue;
        }
        if *n == 0 {
            out.push(String::new());
            out.push(format!(
                "{} — {}",
                f.family,
                match f.severity {
                    Severity::Fail => "failures",
                    Severity::Warn => "warnings",
                    Severity::Info => "notes",
                }
            ));
        }
        *n += 1;
        let who = f
            .skill
            .as_deref()
            .map(|s| format!("{s}: "))
            .unwrap_or_default();
        let ask = f
            .utterance
            .as_deref()
            .map(|u| format!(" — \"{u}\""))
            .unwrap_or_default();
        out.push(format!("  {who}{}{ask}", f.message));
    }
    if all && !report.accepted.is_empty() {
        out.push(String::new());
        out.push("accepted — exceptions".to_owned());
        for a in &report.accepted {
            let who = a
                .finding
                .skill
                .as_deref()
                .map(|s| format!("{s}: "))
                .unwrap_or_default();
            out.push(format!(
                "  {who}{} (accepted: {}, {})",
                a.finding.message, a.exception, a.reason
            ));
        }
    }
    for ((sev, fam), n) in hidden {
        out.push(format!(
            "  (+{n} more {fam} {}; --all lists them)",
            match sev {
                Severity::Fail => "failures",
                Severity::Warn => "warnings",
                Severity::Info => "notes",
            }
        ));
    }
    (code, out.join("\n"))
}

/// `sy routing hubs <workspace> [--json] [--all]`: hub depth (plan 11 §7). Read-only; exits 0.
fn routing_hubs(args: &[String]) -> (u8, String) {
    use sy_route::hubs::{self, Kind};
    let mut positional: Vec<&String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--exceptions" {
            i += 2;
            continue;
        }
        if !args[i].starts_with("--") {
            positional.push(&args[i]);
        }
        i += 1;
    }
    let [root] = positional[..] else {
        return (
            2,
            "sy routing hubs: name the workspace folder. Run 'sy --help'.".to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    if !root.is_dir() {
        return (
            2,
            format!("sy routing hubs: {} is not a folder", root.display()),
        );
    }
    let exceptions = match load_exceptions(root, args) {
        Ok(e) => e,
        Err(e) => return (2, format!("sy routing hubs: {e}")),
    };
    let report = hubs::review_with(root, &hubs::Limits::default(), &exceptions);
    if args.iter().any(|a| a == "--json") {
        return (0, serde_json::to_string_pretty(&report).unwrap_or_default());
    }
    let all = args.iter().any(|a| a == "--all");
    let kind = |k: Kind| match k {
        Kind::Routing => "routing",
        Kind::Contract => "contract",
        Kind::Standard => "standard",
        Kind::Duplicate => "duplicate",
        Kind::Territory => "territory",
        Kind::Homeless => "homeless",
    };
    let mut out = vec![format!(
        "Hub depth on {}: {} hubs with spokes; {} carry words that could move to a spoke",
        root.display(),
        report.hubs.len(),
        report.hubs.iter().filter(|h| h.movable > 0).count()
    )];
    for h in &report.hubs {
        if h.movable == 0 && !h.sections.iter().any(|s| s.heavy) && !all {
            continue;
        }
        out.push(String::new());
        out.push(format!(
            "{}: {} words, {} spokes; {} could move, {} words after",
            h.name, h.words, h.spokes, h.movable, h.after
        ));
        for s in &h.sections {
            if let Some(a) = &s.accepted {
                if all {
                    out.push(format!("  accepted  {:>5}w  {}  ({a})", s.words, s.heading));
                }
                continue;
            }
            if !s.kind.movable() && !s.heavy && !all {
                continue;
            }
            let to = s
                .target
                .as_deref()
                .map(|t| format!(" → {t}"))
                .unwrap_or_default();
            out.push(format!(
                "  {:<9} {:>5}w  {}{to}  (wording {:.0}%, subject {:.2})",
                if s.heavy { "heavy" } else { kind(s.kind) },
                s.words,
                s.heading,
                s.shared_wording * 100.0,
                s.subject
            ));
            if let Some(c) = &s.context {
                out.push(format!("            {}", c.reason));
                if c.needed {
                    for e in &c.evidence {
                        out.push(format!("            · {e}"));
                    }
                    out.push(format!(
                        "            · loads with {} skills that chain through this hub",
                        c.loaded_with
                    ));
                    if !c.referrers.is_empty() {
                        out.push(format!(
                            "            · pointed at by: {}",
                            c.referrers.join(", ")
                        ));
                    }
                    if !c.governed_by.is_empty() {
                        out.push(format!(
                            "            · governed by: {}",
                            c.governed_by.join(", ")
                        ));
                    }
                }
            }
        }
    }
    let accepted: usize = report
        .hubs
        .iter()
        .flat_map(|h| &h.sections)
        .filter(|s| s.accepted.is_some())
        .count();
    if accepted > 0 {
        out.push(String::new());
        out.push(format!(
            "{accepted} section(s) accepted as they are by the workspace's exceptions (--all lists them)"
        ));
    }
    for id in &report.unused_exceptions {
        out.push(format!(
            "exception `{id}` matches no section any more; remove it"
        ));
    }
    (0, out.join("\n"))
}

/// The workspace's accepted exceptions: `--exceptions <file>`, else its exceptions file when it
/// has one (none is fine).
fn load_exceptions(
    root: &std::path::Path,
    args: &[String],
) -> Result<Vec<sy_route::exceptions::Exception>, String> {
    let named = flag(args, "--exceptions");
    let path = named
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(sy_route::exceptions::EXCEPTIONS));
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            sy_route::exceptions::read(&text).map_err(|e| format!("{}: {e}", path.display()))
        }
        Err(_) if named.is_none() => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// `sy import changes`: the imported workspace's existing rules, as unproven ledger rows.
fn import_changes(args: &[String], source: &str, workspace: &str, json: bool) -> (u8, String) {
    use sy_harness::changes as c;
    let (src, dest) = (
        std::path::Path::new(source),
        std::path::Path::new(workspace),
    );
    if !src.is_dir() || !dest.is_dir() {
        return (
            2,
            "sy import changes <source> <workspace>: both must be folders".to_owned(),
        );
    }
    let routes = std::env::var_os("HOME")
        .map(|h| c::read_routes(&c::route_log_dir(std::path::Path::new(&h))))
        .unwrap_or_default();
    let existing = c::load(dest);
    let out = c::import_rows(src, dest, &existing, &routes, chrono::Utc::now());
    let mut rows = out.changes.clone();
    rows.extend(out.probation.clone());
    if args.iter().any(|a| a == "--write") && !rows.is_empty() {
        let path = dest.join(c::LEDGER);
        let before = std::fs::read_to_string(&path).unwrap_or_default();
        if let Some(dir) = path.parent()
            && let Err(e) = std::fs::create_dir_all(dir)
        {
            return (1, format!("sy import changes: {e}"));
        }
        if let Err(e) = std::fs::write(&path, c::appended(&before, &rows)) {
            return (1, format!("sy import changes: {e}"));
        }
    }
    if json {
        return (
            0,
            serde_json::json!({"changes": out.changes, "probation": out.probation, "dated": out.dated}).to_string(),
        );
    }
    if out.changes.is_empty() {
        return (
            0,
            "Every rule is already in the ledger; nothing to add.".to_owned(),
        );
    }
    let mut text = format!(
        "{} rule(s) start unproven ({} dated by the source's git history); their window starts now.",
        out.changes.len(),
        out.dated
    );
    if routes.is_empty() {
        text.push_str("\nNo route log on this device, so no rule is called never-fired.");
    } else if !out.probation.is_empty() {
        let ids: Vec<&str> = out
            .probation
            .iter()
            .filter_map(|r| r["id"].as_str())
            .collect();
        text.push_str(&format!(
            "\n{} skill(s) this device's route log never reached go on probation, never retire: {}",
            ids.len(),
            ids.join(", ")
        ));
    }
    if !args.iter().any(|a| a == "--write") {
        text.push_str("\nNothing written; add --write to append them to the ledger.");
    }
    (0, text)
}

/// `sy import snapshot|inventory` (Stage 3 item 3): Import's stages A and B.
fn import(args: &[String]) -> (u8, String) {
    // Import through the holding area (Stage L item L6.9).
    if let Some(r) = holding_cli::dispatch(args) {
        return r;
    }
    let json = args.iter().any(|a| a == "--json");
    let pos = positionals(
        args,
        &[
            "--into",
            "--name",
            "--commit",
            "--dialect",
            "--edge",
            "--out",
            "--scan",
            "--budget-usd",
            "--total-usd",
            "--timeout-min",
            "--parallel",
            "--model",
            "--deny",
            "--agent-program",
        ],
    );
    match pos.as_slice() {
        ["changes", source, workspace] => import_changes(args, source, workspace, json),
        ["snapshot", source] => {
            let Some(into) = flag(args, "--into") else {
                return (2, "sy import snapshot: --into <folder> is required (where the snapshot goes)".to_owned());
            };
            let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            match sy_plan::snapshot::take(
                std::path::Path::new(source),
                std::path::Path::new(into),
                flag(args, "--name"),
                flag(args, "--commit"),
                &stamp,
            ) {
                Ok((dest, m)) if json => (0, serde_json::json!({"snapshot": dest, "manifest": m}).to_string()),
                Ok((dest, m)) => (
                    0,
                    format!(
                        "{}: {} files ({} markdown), {} links{}{}{}",
                        dest.display(),
                        m.files,
                        m.markdown_files,
                        m.links,
                        m.commit.as_ref().map(|c| format!(", commit {}", &c[..7.min(c.len())])).unwrap_or_default(),
                        if m.uncommitted_left_out { "; changes not yet committed were left out" } else { "" },
                        match m.ignored_left_out { 0 => String::new(), 1 => "; 1 file its .gitignore keeps local was left out".to_owned(), n => format!("; {n} files its .gitignore keeps local were left out") }
                    ),
                ),
                Err(e) => (1, format!("sy import snapshot: {e}")),
            }
        }
        ["inventory", folder] => match sy_plan::inventory::inventory(std::path::Path::new(folder), flag(args, "--dialect")) {
            Ok(inv) if json => (0, serde_json::to_string_pretty(&inv).unwrap_or_default()),
            Ok(inv) => {
                let c = &inv.coverage;
                let mut out = format!(
                    "{} ({}): {} files, {} typed, {} excluded, {} unknown, {} links\naccounted for {:.1}%, mapped {:.1}%",
                    inv.dialect.dialect,
                    if inv.dialect.evidence.is_empty() { "nothing recognized".to_owned() } else { inv.dialect.evidence.join(", ") },
                    c.files, c.typed, c.excluded, c.unknown, inv.links,
                    inv.accounted * 100.0, inv.mapped * 100.0
                );
                for (kind, n) in &inv.by_type {
                    out.push_str(&format!("\n  {kind:<16} {n}"));
                }
                for u in inv.unknown.iter().take(20) {
                    out.push_str(&format!("\nunknown: {u}"));
                }
                if inv.unknown.len() > 20 {
                    out.push_str(&format!("\n… {} more unknown", inv.unknown.len() - 20));
                }
                (0, out)
            }
            Err(e) => (1, format!("sy import inventory: {e}")),
        },
        ["baseline", folder] => {
            let edge = match edge_cases(flag(args, "--edge")) {
                Ok(e) => e,
                Err(e) => return (1, format!("sy import baseline: {e}")),
            };
            let b = sy_route::baseline::baseline(std::path::Path::new(folder), &edge);
            if let Some(out) = flag(args, "--out")
                && let Err(e) = std::fs::write(out, serde_json::to_string(&b).unwrap_or_default())
            {
                return (1, format!("sy import baseline: {out}: {e}"));
            }
            if json && flag(args, "--out").is_none() {
                return (0, serde_json::to_string(&b).unwrap_or_default());
            }
            let found = b.inputs.values().filter(|h| h.is_some()).count();
            (
                if b.stable { 0 } else { 1 },
                format!(
                    "{} requests, answered twice: {}; {found} of {} routing inputs found",
                    b.rows.len(),
                    if b.stable { "the same both times" } else { "THE ANSWERS DIFFERED" },
                    b.inputs.len()
                ),
            )
        }
        ["compare", baseline_file, folder] => {
            let b: sy_route::baseline::Baseline = match std::fs::read_to_string(baseline_file)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
            {
                Ok(b) => b,
                Err(e) => return (1, format!("sy import compare: {baseline_file}: {e}")),
            };
            let root = std::path::Path::new(folder);
            let router = sy_route::Router::load(root);
            let e = sy_route::baseline::compare(&b.rows, root, &|s| router.tier(s) == Some("foundation"));
            let same = e.load_exact == e.requests && e.lenses_exact == e.requests && e.foundations_out_of_order == 0;
            if json {
                return (if same { 0 } else { 1 }, serde_json::to_string_pretty(&e).unwrap_or_default());
            }
            let mut out = format!(
                "{} requests: load sets {:.1}% the same, lenses {:.1}%, {} with a foundation later than the source put it",
                e.requests,
                e.load_share() * 100.0,
                e.lens_share() * 100.0,
                e.foundations_out_of_order
            );
            if e.baseline_foundations_late > 0 {
                out.push_str(&format!(
                    "\nthe source itself loads a foundation after another skill in {} requests",
                    e.baseline_foundations_late
                ));
            }
            if !e.differing.is_empty() {
                out.push_str(&format!("\ndiffering: {}", e.differing.join(", ")));
            }
            (if same { 0 } else { 1 }, out)
        }
        ["prepass", folder] => {
            let root = std::path::Path::new(folder);
            let dialect = flag(args, "--dialect").map_or_else(|| sy_plan::dialect::detect(root).dialect, str::to_owned);
            let edge = match edge_cases(flag(args, "--edge")) {
                Ok(e) => e,
                Err(e) => return (1, format!("sy import prepass: {e}")),
            };
            match sy_plan::prepass::prepass(root, &dialect, &edge) {
                Ok(p) if json => (0, serde_json::to_string_pretty(&p).unwrap_or_default()),
                Ok(p) => {
                    let mut out = format!(
                        "{}: {} files to read deeply in {} packets, {} counted only\nbaseline: {} requests, {}",
                        p.dialect,
                        p.deep,
                        p.packets.len(),
                        p.inventory_only,
                        p.baseline_requests,
                        if p.baseline_stable { "stable" } else { "NOT STABLE" }
                    );
                    for k in &p.packets {
                        out.push_str(&format!("\n  {:<4} {:>3} files  {}", k.id, k.files.len(), k.label));
                    }
                    let first = if p.reach.has_router {
                        format!("{} routed", p.reach.routed)
                    } else {
                        format!(
                            "no router, so the tool picks: {} by description, {} applied by the tool, {} commands run by name",
                            p.reach.described, p.reach.applied, p.reach.invoked
                        )
                    };
                    out.push_str(&format!(
                        "\nskills: {first}, {} in a reached skill's bundle, {} named by a reached skill, {} unreachable",
                        p.reach.bundled,
                        p.reach.named,
                        p.unreachable.len()
                    ));
                    for name in p.unreachable.iter().take(20) {
                        out.push_str(&format!("\n  {name}"));
                    }
                    if p.unreachable.len() > 20 {
                        out.push_str(&format!("\n  … {} more", p.unreachable.len() - 20));
                    }
                    if p.foundations_late > 0 {
                        out.push_str(&format!(
                            "\nfoundations late: {} requests load a foundation after another skill",
                            p.foundations_late
                        ));
                    }
                    out.push_str("\nrule checks:");
                    if p.rule_findings.is_empty() {
                        out.push_str(" none found");
                    }
                    for r in &p.rule_findings {
                        out.push_str(&format!("\n  {:<8} {:<28} {}", format!("{:?}", r.severity), r.check, r.count));
                    }
                    (0, out)
                }
                Err(e) => (1, format!("sy import prepass: {e}")),
            }
        }
        ["scan", snapshot] => import_scan(args, snapshot),
        ["assemble", dir] => {
            let dir = std::path::Path::new(dir);
            let (jobs, results, rules) = match sy_plan::scan::load(dir) {
                Ok(x) => x,
                Err(e) => return (1, format!("sy import assemble: {e}")),
            };
            let scan = jobs.first().map_or_else(|| sy_plan::scan::scan_id("scan"), |j| j.scan.clone());
            finish_scan(dir, &scan, &jobs, &results, &rules, flag(args, "--deny"))
        }
        _ => (
            2,
            "usage: sy import snapshot <source> --into <folder> [--name <n>] [--commit <rev>]\n       sy import inventory <folder> [--dialect <d>]\n       sy import baseline <folder> [--edge <jsonl>] [--out <file>]\n       sy import compare <baseline.json> <folder>\n       sy import prepass <folder> [--dialect <d>] [--edge <jsonl>]\n       sy import scan <snapshot> --out <new folder> [--yes] [--budget-usd <per pass>] [--total-usd <n>] [--timeout-min <n>] [--parallel <n>] [--model <m>] [--deny <file>]\n       sy import assemble <scan folder> [--deny <file>]"
                .to_owned(),
        ),
    }
}

/// `sy create <spec.json> --out <new folder> [--only <id>] [--json]` (Stage 3 item 9): a new
/// workspace from a profile, written by the writer, then the Create gate (the rule checks).
fn harness(args: &[String]) -> (u8, String) {
    match args.first().map(String::as_str) {
        Some("compile") => harness_compile(&args[1..]),
        Some("accept") => harness_accept(&args[1..]),
        Some("research") => harness_research(&args[1..]),
        Some("resolve") => harness_resolve(&args[1..]),
        Some("brief") => harness_brief(&args[1..]),
        Some("coverage") => harness_coverage(&args[1..]),
        Some("lint") => harness_lint(&args[1..]),
        Some("checks") => harness_checks(&args[1..]),
        Some("gate") => harness_gate(&args[1..]),
        Some("decide") => harness_decide(&args[1..]),
        Some("runs") => harness_runs(&args[1..]),
        Some("propose") => harness_propose(&args[1..]),
        Some("start") => harness_start(&args[1..]),
        Some("finish") => harness_finish(&args[1..]),
        Some("hook") => harness_hook(&args[1..]),
        Some("mcp") => harness_mcp(&args[1..]),
        Some("ci") => harness_ci(&args[1..]),
        Some("surfaces") => harness_surfaces(&args[1..]),
        Some("trust-tool") => harness_trust_tool(&args[1..]),
        Some("intent") => harness_intent(&args[1..]),
        Some("intent-diff") => harness_intent_diff(&args[1..]),
        _ => (
            2,
            "usage: sy harness resolve|brief|coverage|lint|checks|gate|decide|runs|propose|start|finish|hook|mcp|ci|surfaces|trust-tool|intent|intent-diff|compile|accept|research …; run 'sy --help'"
                .to_owned(),
        ),
    }
}

/// A harness by built-in id or file.
fn harness_named(cmd: &str, arg: &str) -> Result<sy_harness::Harness, (u8, String)> {
    let library = sy_harness::library::harnesses()
        .map_err(|e| (1, format!("sy harness {cmd}: the harness library: {e}")))?;
    match library.into_iter().find(|h| h.id == arg) {
        Some(h) => Ok(h),
        None => std::fs::read_to_string(arg)
            .map_err(|e| e.to_string())
            .and_then(|t| sy_harness::Harness::parse(&t))
            .map_err(|e| {
                (
                    1,
                    format!("sy harness {cmd}: {arg} is neither a built-in harness nor a harness file: {e}"),
                )
            }),
    }
}

fn harness_workspace(
    cmd: &str,
    root: &std::path::Path,
    args: &[String],
) -> Result<sy_harness::Workspace, (u8, String)> {
    let dialect = flag(args, "--dialect")
        .map_or_else(|| sy_plan::dialect::detect(root).dialect, str::to_owned);
    sy_plan::dialect::layout(&dialect)
        .and_then(|layout| sy_harness::Workspace::open(root, layout))
        .map_err(|e| (1, format!("sy harness {cmd}: {e}")))
}

/// The workspace, the harness and the task for `resolve` and `brief`, planned.
fn harness_planned(
    cmd: &str,
    args: &[String],
) -> Result<(sy_harness::Workspace, sy_harness::Plan), (u8, String)> {
    let pos = positionals(args, &["--task", "--dialect", "--open"]);
    let [root, name] = pos.as_slice() else {
        return Err((
            2,
            format!(
                "sy harness {cmd}: name the workspace folder and the harness (an id or a file)"
            ),
        ));
    };
    let h = harness_named(cmd, name)?;
    let ws = harness_workspace(cmd, std::path::Path::new(root), args)?;
    let task = flag(args, "--task").unwrap_or("");
    let plan = sy_harness::plan(&h, &ws, task);
    Ok((ws, plan))
}

/// `sy harness resolve <workspace> <harness> [--task …] [--dialect <d>] [--json]`: the plan,
/// keyed by the harness's hash, the index's hash and the task (Stage H item 5).
fn harness_resolve(args: &[String]) -> (u8, String) {
    let (_, plan) = match harness_planned("resolve", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if args.iter().any(|a| a == "--json") {
        return (
            0,
            serde_json::to_string_pretty(&plan).expect("a plan serializes"),
        );
    }
    let r = &plan.resolution;
    let mut out = format!(
        "{} v{} · plan {}\n  harness {} · index {} · task {}\n  hub {}; {} resolved, {} gaps, {} task-bound, {} project-bound; supply resolution {:.0}%\n",
        plan.key.harness,
        plan.key.version,
        &plan.key.key[..16],
        &plan.key.harness_hash[..16],
        &plan.key.index_hash[..16],
        if plan.key.task.is_empty() {
            "(none)"
        } else {
            plan.key.task.as_str()
        },
        r.hub.as_deref().unwrap_or("none"),
        r.resolved,
        r.gaps,
        r.task_bound,
        r.project_bound,
        r.supply_resolution() * 100.0
    );
    for (c, line) in r.criteria.iter().zip(&plan.checks) {
        out.push_str(&format!("  {} ({}): {}\n", c.id, line.class, line.by));
        for b in &c.supply {
            let state = match b.state {
                sy_harness::State::Resolved => "ok ",
                sy_harness::State::Gap => "gap",
                sy_harness::State::TaskBound => "task",
                sy_harness::State::ProjectBound => "proj",
            };
            let what = serde_json::to_string(&b.selector).expect("a selector serializes");
            if b.paths.is_empty() {
                out.push_str(&format!("    {state} {what}: {}\n", b.note));
            } else {
                out.push_str(&format!("    {state} {what}: {}\n", b.paths.join(", ")));
            }
        }
    }
    (0, out)
}

/// `sy harness brief <workspace> <harness> [--task …] [--open <criterion>] [--json]`: Level 1
/// and Level 2 of the plan, or Level 3 for one criterion (Stage H item 6).
fn harness_brief(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let (ws, plan) = match harness_planned("brief", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if let Some(c) = flag(args, "--open") {
        let Some(deep) = plan.open(&ws, c) else {
            return (
                1,
                format!(
                    "sy harness brief: {} has no criterion {c}",
                    plan.key.harness
                ),
            );
        };
        if json {
            return (0, serde_json::to_string_pretty(&deep).expect("serializes"));
        }
        let mut out = format!(
            "Level 3 · {} {c} (~{} tokens)\n",
            plan.key.harness, deep.tokens
        );
        for r in &deep.reading {
            out.push_str(&format!("  read {} (~{})\n", r.path, r.tokens));
        }
        for n in &deep.notes {
            out.push_str(&format!("  note {n}\n"));
        }
        return (0, out);
    }
    let brief = plan.brief(&ws);
    if json {
        return (
            0,
            serde_json::to_string_pretty(&brief).expect("a brief serializes"),
        );
    }
    let mut out = format!(
        "{}\nLevel 1 ~{} tokens · Level 2 ~{} tokens · the router's load set ~{} tokens · plan {}\n\n## Read first (Level 2)\n\n",
        brief.level1.trim_end(),
        brief.level1_tokens,
        brief.level2_tokens,
        brief.load_set_tokens,
        &brief.key.key[..16]
    );
    if brief.level2.is_empty() {
        out.push_str("Nothing the router loads for this request is in the criteria's supply; open Level 3 per criterion.\n");
    }
    for r in &brief.level2 {
        out.push_str(&format!(
            "- {} (~{}; {})\n",
            r.path,
            r.tokens,
            r.for_criteria.join(", ")
        ));
    }
    if !brief.dropped.is_empty() {
        out.push_str(&format!(
            "\nLeft out (loaded by the router, not needed by a criterion): {}\n",
            brief.dropped.join(", ")
        ));
    }
    if !brief.level3.is_empty() {
        out.push_str(&format!(
            "\nLevel 3 on demand: {} (sy harness brief … --open <criterion>)\n",
            brief.level3.join(", ")
        ));
    }
    (0, out)
}

/// `sy harness coverage <workspace> [--dialect <d>] [--json]`: each built-in harness's supply
/// here, and the criteria nothing here supplies (Stage H item 7).
fn harness_coverage(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--dialect"]);
    let [root] = pos.as_slice() else {
        return (
            2,
            "sy harness coverage: name the workspace folder".to_owned(),
        );
    };
    let library = match sy_harness::library::harnesses() {
        Ok(l) => l,
        Err(e) => return (1, format!("sy harness coverage: the harness library: {e}")),
    };
    let ws = match harness_workspace("coverage", std::path::Path::new(root), args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let cov = sy_harness::lint::coverage(&library, &ws);
    if args.iter().any(|a| a == "--json") {
        return (
            0,
            serde_json::to_string_pretty(&cov).expect("coverage serializes"),
        );
    }
    let mut out = format!("Supply coverage on {root}:\n");
    for c in &cov {
        out.push_str(&format!(
            "  {} v{}: {:.0}% ({} of {} workspace-bound selectors; {} task-bound, {} project-bound){}\n",
            c.harness,
            c.version,
            c.supply_resolution * 100.0,
            c.resolved,
            c.resolved + c.gaps,
            c.task_bound,
            c.project_bound,
            if c.unsupplied.is_empty() {
                String::new()
            } else {
                format!("; nothing here supplies {}", c.unsupplied.join(", "))
            }
        ));
    }
    (0, out)
}

/// A workspace's run records: `--runs <dir>`, else beside its index in the app's state.
fn harness_runs_dir(
    cmd: &str,
    root: &std::path::Path,
    args: &[String],
) -> Result<sy_harness::gate::Runs, (u8, String)> {
    let dir = match flag(args, "--runs") {
        Some(d) => std::path::PathBuf::from(d),
        None => sy_index::Index::default_path(root)
            .ok_or_else(|| {
                (
                    2,
                    format!("sy harness {cmd}: can't find the folder {}", root.display()),
                )
            })?
            .with_extension("runs"),
    };
    Ok(sy_harness::gate::Runs::at(&dir))
}

/// The harness a gate or proposal is about: an id (the workspace's own copy, else the library's)
/// or a file, which the tamper wall then checks.
fn harness_gated(
    cmd: &str,
    root: &std::path::Path,
    name: &str,
) -> Result<sy_harness::Harness, (u8, String)> {
    if std::path::Path::new(name).is_file() {
        return harness_named(cmd, name);
    }
    sy_harness::gate::harness_for(root, name)
        .map(|(h, _)| h)
        .map_err(|e| (1, format!("sy harness {cmd}: {e}")))
}

/// `sy harness checks [--json]`: the built-in checks, what each reads, and each one's self-test
/// on its planted defects (HE6). Exit 1 when a check misses a defect or fires on good work.
fn harness_checks(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--runs", "--dialect"]);
    if let Some(root) = pos.first() {
        let rootp = std::path::Path::new(root);
        let ws = match harness_workspace("checks", rootp, args) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let runs = match harness_runs_dir("checks", rootp, args) {
            Ok(r) => r,
            Err(e) => return e,
        };
        let approvals = sy_harness::gate::Approvals::load(&runs.dir);
        let list = sy_harness::gate::workspace_checks(&ws, &approvals);
        if args.iter().any(|a| a == "--json") {
            let v: Vec<serde_json::Value> = list
                .iter()
                .map(|(n, i, h, t)| serde_json::json!({"tool": n, "implements": i, "hash": h, "trusted": t}))
                .collect();
            return (0, serde_json::to_string_pretty(&v).expect("serializes"));
        }
        let mut out = format!("{} workspace tools implement checks here:\n", list.len());
        for (n, i, h, t) in &list {
            out.push_str(&format!(
                "  {} {n} ({}): {}\n",
                if *t { "trusted  " } else { "untrusted" },
                &h[..12],
                i.join(", ")
            ));
        }
        if list.iter().any(|x| !x.3) {
            out.push_str("An untrusted tool's checks go to a person. Trust one at a terminal: sy harness trust-tool <workspace> <tool>\n");
        }
        out.push_str(&unreadable_tools(&ws));
        return (0, out);
    }
    let all = sy_harness::checks::all();
    let failing: Vec<String> = all.iter().flat_map(|c| c.self_test()).collect();
    let code = u8::from(!failing.is_empty());
    if args.iter().any(|a| a == "--json") {
        let v: Vec<serde_json::Value> = all
            .iter()
            .map(|c| {
                serde_json::json!({"id": c.id, "reads": c.reads, "rule": c.rule, "hash": c.hash(),
                    "fixtures": c.fixtures().len(), "self_test": c.self_test()})
            })
            .collect();
        return (code, serde_json::to_string_pretty(&v).expect("serializes"));
    }
    let mut out = format!("{} built-in checks:\n", all.len());
    for c in all {
        let bad = c.self_test();
        out.push_str(&format!(
            "  {} {} (reads {}; {} planted, {}): {}\n",
            if bad.is_empty() { "ok " } else { "BAD" },
            c.id,
            c.reads.join(", "),
            c.fixtures().len() - 1,
            &c.hash()[..12],
            c.rule
        ));
        for b in bad {
            out.push_str(&format!("      {b}\n"));
        }
    }
    (code, out)
}

/// `sy harness gate <workspace> <harness> --evidence <dir> [--task …] [--intent …] [--mode explore|ship]
/// [--run <id>] [--escape <reason>] [--runs <dir>] [--project <baton>] [--item <id>] [--json]`: the gate (Stage H items 8–11). Ship
/// mode exits 1 unless the verdict is pass; explore mode reports and exits 0.
fn harness_gate(args: &[String]) -> (u8, String) {
    let pos = positionals(
        args,
        &[
            "--evidence",
            "--task",
            "--intent",
            "--mode",
            "--run",
            "--escape",
            "--runs",
            "--dialect",
            "--project",
            "--item",
        ],
    );
    let [root, name] = pos.as_slice() else {
        return (
            2,
            "sy harness gate: name the workspace folder and the harness".to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    let Some(evidence) = flag(args, "--evidence") else {
        return (
            2,
            "sy harness gate: --evidence names the run's evidence folder".to_owned(),
        );
    };
    let mode = flag(args, "--mode").unwrap_or("ship");
    if !matches!(mode, "explore" | "ship") {
        return (2, "sy harness gate: --mode is explore or ship".to_owned());
    }
    let h = match harness_gated("gate", root, name) {
        Ok(h) => h,
        Err(e) => return e,
    };
    let ws = match harness_workspace("gate", root, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("gate", root, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let approvals = sy_harness::gate::Approvals::load(&runs.dir);
    let now = now();
    // The project: named, else the one this folder is part of (plan 14 §12.3).
    let project = match flag(args, "--project") {
        Some(b) => Some(sy_session::home::Belongs {
            project: b.to_owned(),
            item: flag(args, "--item").map(str::to_owned),
        }),
        None => std::env::current_dir()
            .ok()
            .and_then(|d| sy_session::home::project_of(root, &d)),
    };
    let g = sy_harness::gate::Gate {
        harness: &h,
        ws: &ws,
        task: flag(args, "--task").unwrap_or(""),
        intent: flag(args, "--intent"),
        evidence: std::path::Path::new(evidence),
        mode,
        run: flag(args, "--run"),
        escape: flag(args, "--escape"),
        project: project.as_ref(),
        approvals: &approvals,
        now: &now,
        dry: false,
    };
    let o = match sy_harness::gate::gate(&g, &runs) {
        Ok(o) => o,
        Err(e) => return (1, format!("sy harness gate: {e}")),
    };
    let code = u8::from(o.blocks);
    if args.iter().any(|a| a == "--json") {
        return (code, serde_json::to_string_pretty(&o).expect("serializes"));
    }
    let v = &o.verdict;
    let mut out = format!(
        "{} · {} v{} · attempt {} of {} · {} mode{}\n",
        v["run"].as_str().unwrap_or(""),
        h.id,
        h.version,
        v["attempt"],
        u64::from(h.policy.retry_cap) + 1,
        mode,
        if o.reused {
            " · reused: nothing changed since the last attempt"
        } else {
            ""
        }
    );
    out.push_str(&format!("Result: {}", v["result"].as_str().unwrap_or("")));
    if let Some(b) = v.get("blocked") {
        out.push_str(&format!(
            " ({}: {})",
            b["reason"].as_str().unwrap_or(""),
            b["note"].as_str().unwrap_or("")
        ));
    }
    out.push('\n');
    for c in v["criteria"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "  {} {:<8} {:<8} {}{}\n",
            c["id"].as_str().unwrap_or(""),
            c["class"].as_str().unwrap_or(""),
            c["result"].as_str().unwrap_or(""),
            if c["counted"] == true {
                ""
            } else {
                "(not counted) "
            },
            c["note"].as_str().unwrap_or("")
        ));
    }
    if !o.returns.is_empty() {
        out.push_str("\nBefore the retry:\n");
        for r in &o.returns {
            out.push_str(&format!("  {}: {}\n", r.criterion, r.statement));
            for p in &r.read {
                out.push_str(&format!("    read {p}\n"));
            }
            for m in &r.missing {
                out.push_str(&format!("    missing here: {m}\n"));
            }
        }
    }
    (code, out)
}

/// `sy harness decide <workspace> <run> <criterion> pass|fail [--note …] [--runs <dir>]`: a person's
/// decision on one criterion. Asked at a terminal only, so an agent's shell can't answer for the
/// owner; the app asks in review (H3).
fn harness_decide(args: &[String]) -> (u8, String) {
    use std::io::IsTerminal;
    let pos = positionals(args, &["--note", "--runs"]);
    let [root, run, criterion, result] = pos.as_slice() else {
        return (
            2,
            "sy harness decide: <workspace> <run> <criterion> pass|fail".to_owned(),
        );
    };
    if !std::io::stdin().is_terminal() {
        return (
            1,
            "sy harness decide: a person decides, at a terminal or in the app; this isn't one"
                .to_owned(),
        );
    }
    let runs = match harness_runs_dir("decide", std::path::Path::new(root), args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    eprint!(
        "Record {criterion} as {result} on {run}, as the owner? Type the criterion id to confirm: "
    );
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() || line.trim() != *criterion {
        return (
            1,
            "sy harness decide: not confirmed; nothing recorded".to_owned(),
        );
    }
    match sy_harness::gate::decide(
        &runs,
        run,
        criterion,
        result,
        "owner",
        &now(),
        flag(args, "--note"),
    ) {
        Ok(()) => (
            0,
            format!("Recorded {criterion} {result} on {run}. Gate the run again to count it."),
        ),
        Err(e) => (1, format!("sy harness decide: {e}")),
    }
}

/// `sy harness runs <workspace> [<run>] [--runs <dir>] [--json]`: the run records, or one run's
/// latest verdict.
fn harness_runs(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--runs"]);
    let Some(root) = pos.first() else {
        return (2, "sy harness runs: name the workspace folder".to_owned());
    };
    let runs = match harness_runs_dir("runs", std::path::Path::new(root), args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let json = args.iter().any(|a| a == "--json");
    if let Some(id) = pos.get(1) {
        let Some(r) = runs.load(id) else {
            return (1, format!("sy harness runs: no run {id}"));
        };
        return (0, serde_json::to_string_pretty(&r).expect("serializes"));
    }
    let list = runs.list();
    if json {
        return (0, serde_json::to_string_pretty(&list).expect("serializes"));
    }
    let mut out = format!("{} runs in {}:\n", list.len(), runs.dir.display());
    for r in &list {
        let last = r.attempts.last().map(|a| &a.verdict);
        out.push_str(&format!(
            "  {} {} · {} attempts · {}{}\n",
            r.run,
            r.harness,
            r.attempts.len(),
            last.and_then(|v| v["result"].as_str()).unwrap_or("none"),
            if r.proposals.is_empty() {
                String::new()
            } else {
                format!(" · proposals {}", r.proposals.join(", "))
            }
        ));
    }
    (0, out)
}

/// `sy harness propose <workspace> --file <proposal.json> [--db <file>] [--runs <dir>] [--json]`:
/// an agent's harness proposal (plan 09 §4.1). Returned when a field is missing; held past the
/// harness's per-day cap; otherwise saved for review, with the engine's reach and self-interest.
fn harness_propose(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--file", "--db", "--runs", "--dialect"]);
    let [root] = pos.as_slice() else {
        return (
            2,
            "sy harness propose: name the workspace folder".to_owned(),
        );
    };
    let rootp = std::path::Path::new(root);
    let Some(file) = flag(args, "--file") else {
        return (
            2,
            "sy harness propose: --file names the proposal".to_owned(),
        );
    };
    let filed: sy_harness::propose::Filed = match std::fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(f) => f,
        Err(e) => return (2, format!("sy harness propose: {file}: {e}")),
    };
    let h = match harness_gated("propose", rootp, &filed.harness) {
        Ok(h) => h,
        Err(e) => return e,
    };
    let ws = match harness_workspace("propose", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("propose", rootp, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let (_, store) = match open_store("harness propose", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let filing = match sy_harness::propose::file(&filed, &h, &ws, rootp, &runs, &store, &now()) {
        Ok(f) => f,
        Err(e) => return (1, format!("sy harness propose: {e}")),
    };
    match filing {
        sy_harness::propose::Filing::Returned(missing) => (
            2,
            format!(
                "Returned, not queued; fill these in and file again:\n  {}",
                missing.join("\n  ")
            ),
        ),
        sy_harness::propose::Filing::Held(why) => (0, format!("Held: {why}")),
        sy_harness::propose::Filing::Saved {
            id,
            title,
            why,
            flags,
            self_interest,
            reach,
            version,
            diff,
        } => {
            // Review context (plan 12 §3): what changes, where it relaxes the gate, and which
            // recent runs it would change.
            let context = store
                .load(&id)
                .ok()
                .and_then(|saved| saved.proposal().ok())
                .map(|p| {
                    let edits: Vec<sy_route::review::Edit> = p
                        .effective()
                        .map(|c| sy_route::review::Edit {
                            path: &c.path,
                            before: &c.before,
                            after: &c.after,
                        })
                        .collect();
                    let base = sy_route::review::context(rootp, &edits);
                    sy_harness::review::merge(
                        base,
                        sy_harness::review::context(&ws, &runs, &edits, &now()),
                    )
                });
            if args.iter().any(|a| a == "--json") {
                return (
                    0,
                    serde_json::to_string_pretty(&serde_json::json!({
                    "id": id, "title": title, "reach": reach, "self_interest": self_interest,
                    "flags": flags, "version": version, "diff": diff, "context": context}))
                    .expect("serializes"),
                );
            }
            (
                0,
                format!(
                    "Saved {id} for review: {title}\n{why}\n{}\n\nThe run {} keeps its verdict. Review: sy proposals {root}; apply: sy apply {root} {id}",
                    context.map(|c| c.lines().join("\n")).unwrap_or_default(),
                    filed.run
                ),
            )
        }
    }
}

/// `sy harness start <workspace> <harness> --task … --evidence <folder> [--session <id>]
/// [--mode explore|ship]`: opens a run for an agent session and makes it the one the session's stop
/// hook gates (Stage H item 13). Prints the brief the agent reads first.
fn harness_start(args: &[String]) -> (u8, String) {
    let pos = positionals(
        args,
        &[
            "--task",
            "--evidence",
            "--session",
            "--mode",
            "--runs",
            "--dialect",
        ],
    );
    let [root, name] = pos.as_slice() else {
        return (
            2,
            "sy harness start: name the workspace folder and the harness".to_owned(),
        );
    };
    let rootp = std::path::Path::new(root);
    let (Some(task), Some(evidence)) = (flag(args, "--task"), flag(args, "--evidence")) else {
        return (2, "sy harness start: --task says what's asked, --evidence where the work's evidence will be".to_owned());
    };
    let mode = flag(args, "--mode").unwrap_or("ship");
    let h = match harness_gated("start", rootp, name) {
        Ok(h) => h,
        Err(e) => return e,
    };
    let ws = match harness_workspace("start", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("start", rootp, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let session = flag(args, "--session").unwrap_or("default");
    let ev = std::path::absolute(evidence).unwrap_or_else(|_| evidence.into());
    let run = match sy_harness::surface::start(&h, &ws, &runs, session, task, &ev, mode, &now()) {
        Ok(r) => r,
        Err(e) => return (1, format!("sy harness start: {e}")),
    };
    let b = sy_harness::plan(&h, &ws, task).brief(&ws);
    let mut out = format!(
        "Started {run} for session {session}: put the evidence in {}.\n\n{}",
        ev.display(),
        b.level1
    );
    out.push_str("\n## Read first (Level 2)\n\n");
    for r in &b.level2 {
        out.push_str(&format!("- {} ({})\n", r.path, r.for_criteria.join(", ")));
    }
    (0, out)
}

/// `sy harness finish <workspace> [--session <id>]`: the session has no active run any more.
fn harness_finish(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--session", "--runs"]);
    let Some(root) = pos.first() else {
        return (2, "sy harness finish: name the workspace folder".to_owned());
    };
    let runs = match harness_runs_dir("finish", std::path::Path::new(root), args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    match sy_harness::surface::finish(&runs, flag(args, "--session").unwrap_or("default")) {
        Ok(()) => (0, "No active run for the session.".to_owned()),
        Err(e) => (1, format!("sy harness finish: {e}")),
    }
}

/// `sy harness hook stop <workspace>`: Claude Code's Stop hook. Reads the hook's JSON on stdin and
/// answers on stdout: a failed ship-mode verdict blocks the stop with what to fix; anything else
/// lets the agent stop, with a message when there was a run.
fn harness_hook(args: &[String]) -> (u8, String) {
    use std::io::Read;
    let pos = positionals(args, &["--runs", "--dialect", "--store"]);
    let ["stop", root] = pos.as_slice() else {
        return (2, "sy harness hook: stop <workspace>".to_owned());
    };
    let rootp = std::path::Path::new(root);
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    let input: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::json!({}));
    let ws = match harness_workspace("hook", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("hook", rootp, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    // The run this stop gates, read before the gate finishes it (L4.4).
    let sid = input["session_id"].as_str().unwrap_or("default");
    let gated = sy_harness::surface::active(&runs, sid)
        .or_else(|| sy_harness::surface::active(&runs, "default"));
    let answer = sy_harness::surface::stop_hook(&input, rootp, &ws, &runs, &now());
    if let Some(a) = &gated
        && answer.is_ok()
    {
        harness_gate_events(&input, &runs, a, flag(args, "--store"));
    }
    match answer {
        Ok(Some(v)) => (0, v.to_string()),
        Ok(None) => (0, String::new()),
        // A broken gate never traps the agent: it may stop, and the person sees why.
        Err(e) => (
            0,
            serde_json::json!({"systemMessage": format!("Harness gate couldn't run: {e}")})
                .to_string(),
        ),
    }
}

/// `sy harness mcp <workspace>`: the harness MCP server on stdio (plan 09 §5.1).
fn harness_mcp(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--runs", "--dialect", "--db"]);
    let Some(root) = pos.first() else {
        return (2, "sy harness mcp: name the workspace folder".to_owned());
    };
    let rootp = std::path::Path::new(root);
    let ws = match harness_workspace("mcp", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("mcp", rootp, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let (_, store) = match open_store("harness mcp", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let server = sy_harness::surface::Mcp {
        root: rootp,
        ws: &ws,
        runs: &runs,
        store: &store,
        now,
    };
    match server.serve(std::io::stdin().lock(), std::io::stdout().lock()) {
        Ok(()) => (0, String::new()),
        Err(e) => (1, format!("sy harness mcp: {e}")),
    }
}

/// `sy harness ci <workspace> [--list <harness-runs.json>] [--json]`: the CI floor. Gates every run
/// the workspace lists, in ship mode with a fresh run store; exit 1 unless every one passes.
fn harness_ci(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--list", "--runs", "--dialect"]);
    let Some(root) = pos.first() else {
        return (2, "sy harness ci: name the workspace folder".to_owned());
    };
    let rootp = std::path::Path::new(root);
    let list_path = flag(args, "--list")
        .map_or_else(|| rootp.join("harness-runs.json"), std::path::PathBuf::from);
    let list: Vec<sy_harness::surface::CiRun> = match std::fs::read_to_string(&list_path)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string()))
        .and_then(|v| serde_json::from_value(v["runs"].clone()).map_err(|e| e.to_string()))
    {
        Ok(l) => l,
        Err(e) => return (2, format!("sy harness ci: {}: {e}", list_path.display())),
    };
    let ws = match harness_workspace("ci", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let tmp = match tempfile::tempdir() {
        Ok(t) => t,
        Err(e) => return (1, format!("sy harness ci: {e}")),
    };
    let runs = match flag(args, "--runs") {
        Some(d) => sy_harness::gate::Runs::at(std::path::Path::new(d)),
        None => {
            // A fresh store, with the workspace's reviewed hashes when this machine has them.
            let fresh = sy_harness::gate::Runs::at(tmp.path());
            if let Ok(own) = harness_runs_dir("ci", rootp, &[]) {
                let _ = sy_harness::gate::Approvals::load(&own.dir).save(&fresh.dir);
            }
            fresh
        }
    };
    let results = sy_harness::surface::ci(rootp, &ws, &runs, &list, &now());
    let ok = results
        .iter()
        .all(|(_, o)| o.as_ref().is_ok_and(|o| o.verdict["result"] == "pass"));
    if args.iter().any(|a| a == "--json") {
        let v: Vec<serde_json::Value> = results
            .iter()
            .map(|(r, o)| match o {
                Ok(o) => serde_json::json!({"run": r, "verdict": o.verdict}),
                Err(e) => serde_json::json!({"run": r, "error": e}),
            })
            .collect();
        return (
            u8::from(!ok),
            serde_json::to_string_pretty(&v).expect("serializes"),
        );
    }
    let mut out = String::new();
    for (r, o) in &results {
        match o {
            Ok(o) => out.push_str(&format!("{}\n", sy_harness::surface::summary(o))),
            Err(e) => out.push_str(&format!("{} on {}: {e}\n", r.harness, r.evidence)),
        }
    }
    out.push_str(if ok {
        "CI: every listed run passes.\n"
    } else {
        "CI: not every listed run passes.\n"
    });
    (u8::from(!ok), out)
}

/// `sy harness surfaces [--json]`: for each agent app, how it reaches the gate and whether it can
/// stop an agent from finishing (HT8).
fn harness_surfaces(args: &[String]) -> (u8, String) {
    let catalog: serde_json::Value =
        serde_json::from_str(sy_surface::CATALOG).expect("the catalog parses");
    let r = sy_harness::surface::reach(&catalog);
    if let Some(id) = flag(args, "--setup") {
        let pos = positionals(args, &["--setup"]);
        let Some(root) = pos.first() else {
            return (
                2,
                "sy harness surfaces --setup <app> <workspace>".to_owned(),
            );
        };
        let Some(x) = r.iter().find(|x| x.surface == id) else {
            return (
                1,
                format!("sy harness surfaces: no app {id} in the catalog"),
            );
        };
        let root = std::path::absolute(root).unwrap_or_else(|_| root.into());
        let sy =
            std::env::current_exe().map_or_else(|_| "sy".to_owned(), |p| p.display().to_string());
        return (0, sy_harness::surface::setup(x, &root, &sy));
    }
    if args.iter().any(|a| a == "--json") {
        return (0, serde_json::to_string_pretty(&r).expect("serializes"));
    }
    let mut out = String::new();
    for x in &r {
        out.push_str(&format!(
            "  {:<16} {:<10} {} {}\n",
            x.surface,
            x.mechanism,
            if x.can_block { "blocks " } else { "reports" },
            x.note
        ));
    }
    (0, out)
}

/// `sy harness trust-tool <workspace> <tool> [--revoke]`: a person trusts a workspace tool, at its
/// current hash, to decide the checks it implements (D143). Asked at a terminal only (D140); an
/// edit to the tool's manifest or script needs trusting again. `--revoke` withdraws every trust
/// in it, from anywhere, since that only sends its checks back to a person (D144).
fn harness_trust_tool(args: &[String]) -> (u8, String) {
    use std::io::IsTerminal;
    let pos = positionals(args, &["--runs", "--dialect"]);
    let [root, name] = pos.as_slice() else {
        return (
            2,
            "sy harness trust-tool: <workspace> <tool name>".to_owned(),
        );
    };
    let rootp = std::path::Path::new(root);
    if args.iter().any(|a| a == "--revoke") {
        let runs = match harness_runs_dir("trust-tool", rootp, args) {
            Ok(r) => r,
            Err(e) => return e,
        };
        return match sy_harness::gate::revoke_tool(&runs, name) {
            Ok(0) => (0, format!("{name} wasn't trusted; nothing changed")),
            Ok(_) => (
                0,
                format!("Revoked {name}: its checks go to a person until it's trusted again."),
            ),
            Err(e) => (1, format!("sy harness trust-tool: {e}")),
        };
    }
    if !std::io::stdin().is_terminal() {
        return (
            1,
            "sy harness trust-tool: a person decides, at a terminal or in the app; this isn't one"
                .to_owned(),
        );
    }
    let ws = match harness_workspace("trust-tool", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("trust-tool", rootp, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let approvals = sy_harness::gate::Approvals::load(&runs.dir);
    // A tool is trusted to decide checks, or to prepare Synapse's commits (D191), or both.
    let checks = sy_harness::gate::workspace_checks(&ws, &approvals)
        .into_iter()
        .find(|x| x.0 == *name);
    let prepares = sy_harness::gate::before_commit_steps(&ws, &runs)
        .into_iter()
        .find(|x| x.tool == *name);
    let (hash, what) = match (&checks, &prepares) {
        (Some((_, implements, hash, _)), p) => (
            hash.clone(),
            format!(
                "would decide {} for every harness gated here{}",
                implements.join(", "),
                if p.is_some() {
                    ", and run before Synapse commits a fix"
                } else {
                    ""
                }
            ),
        ),
        (None, Some(p)) => (
            p.hash.clone(),
            "would run in this workspace before Synapse commits a fix (its `before-commit` run)"
                .to_owned(),
        ),
        (None, None) => {
            return (
                1,
                format!(
                    "sy harness trust-tool: no tool {name} implements a check or prepares commits here"
                ),
            );
        }
    };
    eprint!(
        "{name} (hash {}) {what}. Read its manifest and script first. Type the tool's name to trust it: ",
        &hash[..12],
    );
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() || line.trim() != *name {
        return (
            1,
            "sy harness trust-tool: not confirmed; nothing recorded".to_owned(),
        );
    }
    match sy_harness::gate::trust_tool(&ws, &runs, name) {
        Ok(h) => (
            0,
            format!(
                "Trusted {name} at {}. An edit to it needs trusting again.",
                &h[..12]
            ),
        ),
        Err(e) => (1, format!("sy harness trust-tool: {e}")),
    }
}

/// `sy harness intent <workspace> [--record] [--json]`: the intent gate for workspace tools
/// (sy_harness::intent). Recording trusts only merged versions whose lock holds, so an agent may
/// run it: it can't trust an edit no one merged, or one that changes what the tool catches.
fn harness_intent(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--runs", "--dialect"]);
    let [root] = pos.as_slice() else {
        return (2, "sy harness intent: <workspace>".to_owned());
    };
    let rootp = std::path::Path::new(root);
    let ws = match harness_workspace("intent", rootp, args) {
        Ok(w) => w,
        Err(e) => return e,
    };
    let runs = match harness_runs_dir("intent", rootp, args) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let save = args.iter().any(|a| a == "--record");
    let found = match sy_harness::intent::record(&ws, &runs, save) {
        Ok(f) => f,
        Err(e) => return (1, format!("sy harness intent: {e}")),
    };
    if args.iter().any(|a| a == "--json") {
        return (0, serde_json::to_string_pretty(&found).expect("serializes"));
    }
    let mut out = String::new();
    for t in &found {
        let standing = match (t.status.as_str(), t.trusted, save) {
            ("holds", true, _) => "holds; trusted",
            ("holds", false, true) => "holds; trusted now, by its merge",
            ("holds", false, false) => "holds; --record trusts it",
            (_, true, _) => "trusted earlier; this version can't be checked",
            _ => "a person decides its checks",
        };
        out.push_str(&format!("  {:<22} {:<14} {standing}\n", t.tool, t.status));
        for n in &t.notes {
            out.push_str(&format!("      {n}\n"));
        }
    }
    out.push_str(&unreadable_tools(&ws));
    (0, out)
}

/// The manifests `sy` couldn't read as tools, one line each with why (empty when there are none).
/// A tool that doesn't load isn't checked or trusted, so it's named here instead of left out.
fn unreadable_tools(ws: &sy_harness::Workspace) -> String {
    let mut out = String::new();
    for (path, why) in ws.tool_problems() {
        out.push_str(&format!("  {path}  unreadable     {why}\n"));
    }
    if !out.is_empty() {
        out.push_str("  An unreadable manifest's tool isn't checked or trusted. If it uses a field this sy doesn't know, rebuild sy (cargo build -p sy).\n");
    }
    out
}

/// `sy harness intent-diff <before.json> <after.json> [--json]`: what a harness change does to
/// the gate, and whether each loosening and change of meaning is explained (CI runs it on every
/// changed harness against the pull request's base).
fn harness_intent_diff(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &[]);
    let [before, after] = pos.as_slice() else {
        return (
            2,
            "sy harness intent-diff: <before.json> <after.json>".to_owned(),
        );
    };
    let read = |p: &str| {
        std::fs::read_to_string(p)
            .map_err(|e| e.to_string())
            .and_then(|t| sy_harness::Harness::parse(&t))
            .map_err(|e| (1, format!("sy harness intent-diff: {p}: {e}")))
    };
    let (b, a) = match (read(before), read(after)) {
        (Ok(b), Ok(a)) => (b, a),
        (Err(e), _) | (_, Err(e)) => return e,
    };
    let r = sy_harness::intent::gate_harness(&b, &a);
    let code = u8::from(!r.problems.is_empty());
    if args.iter().any(|a| a == "--json") {
        return (code, serde_json::to_string_pretty(&r).expect("serializes"));
    }
    let mut out = format!("{} v{} → v{}\n", r.id, r.from, r.to);
    if r.changes.is_empty() {
        out.push_str("  no change to the gate\n");
    }
    for c in &r.changes {
        let w = match c.weight {
            sy_harness::intent::Weight::Tightens => "tightens",
            sy_harness::intent::Weight::Neutral => "neutral",
            sy_harness::intent::Weight::Loosens => "loosens",
            sy_harness::intent::Weight::Meaning => "meaning",
        };
        out.push_str(&format!("  {w:<9} {:<22} {}\n", c.key, c.what));
    }
    for p in &r.problems {
        out.push_str(&format!("  FAIL: {p}\n"));
    }
    (code, out)
}

/// Adds a harness change's own review context (plan 12 §3): what changes, where it relaxes the
/// gate, and which recent runs it would change.
fn harness_review_context(
    root: &std::path::Path,
    edits: &[sy_route::review::Edit],
    base: sy_route::review::ReviewContext,
) -> sy_route::review::ReviewContext {
    let ws = match harness_workspace("review", root, &[]) {
        Ok(w) => w,
        Err(_) => return base,
    };
    let runs = match harness_runs_dir("review", root, &[]) {
        Ok(r) => r,
        Err(_) => return base,
    };
    let extra = sy_harness::review::context(&ws, &runs, edits, &now());
    sy_harness::review::merge(base, extra)
}

/// `sy harness lint [<harness.json>…] [--people a,b] [--json]`: a harness names no path,
/// brand, person or model (Stage H item 7, D118). With no file, the built-in library.
fn harness_lint(args: &[String]) -> (u8, String) {
    let people: Vec<String> = flag(args, "--people")
        .map(|p| p.split(',').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default();
    let files = positionals(args, &["--people"]);
    let harnesses: Vec<(String, sy_harness::Harness)> = if files.is_empty() {
        match sy_harness::library::harnesses() {
            Ok(l) => l.into_iter().map(|h| (h.id.clone(), h)).collect(),
            Err(e) => return (1, format!("sy harness lint: the harness library: {e}")),
        }
    } else {
        let mut v = Vec::new();
        for f in &files {
            match harness_named("lint", f) {
                Ok(h) => v.push(((*f).to_owned(), h)),
                Err(e) => return e,
            }
        }
        v
    };
    let found: Vec<(String, Vec<sy_harness::lint::Finding>)> = harnesses
        .iter()
        .map(|(name, h)| (name.clone(), sy_harness::lint::lint(h, &people)))
        .collect();
    let bad = found.iter().any(|(_, f)| !f.is_empty());
    if args.iter().any(|a| a == "--json") {
        let v: serde_json::Value = found
            .iter()
            .map(|(n, f)| (n.clone(), serde_json::to_value(f).expect("serializes")))
            .collect::<serde_json::Map<_, _>>()
            .into();
        return (
            u8::from(bad),
            serde_json::to_string_pretty(&v).expect("serializes"),
        );
    }
    let mut out = String::new();
    for (name, f) in &found {
        if f.is_empty() {
            out.push_str(&format!("  ok {name}\n"));
        }
        for x in f {
            out.push_str(&format!("  {name}{}: {} `{}`\n", x.at, x.kind, x.text));
        }
    }
    (u8::from(bad), out)
}

/// The role, the library and the workspace as `compile` and `accept` take them, compiled.
fn harness_plan(
    cmd: &str,
    args: &[String],
) -> Result<(std::path::PathBuf, sy_harness::SupplyPlan), (u8, String)> {
    let pos = positionals(
        args,
        &[
            "--role",
            "--dialect",
            "--out",
            "--only",
            "--db",
            "--budget-usd",
            "--total-usd",
            "--model",
            "--agent-program",
        ],
    );
    let [root] = pos.as_slice() else {
        return Err((2, format!("sy harness {cmd}: name the workspace folder")));
    };
    let root = std::path::Path::new(root);
    let Some(role_arg) = flag(args, "--role") else {
        return Err((
            2,
            format!("sy harness {cmd}: --role names a built-in role or a role file"),
        ));
    };
    let roles = sy_harness::library::roles()
        .map_err(|e| (1, format!("sy harness {cmd}: the built-in roles: {e}")))?;
    let role = match roles.into_iter().find(|r| r.id == role_arg) {
        Some(r) => r,
        None => std::fs::read_to_string(role_arg)
            .map_err(|e| e.to_string())
            .and_then(|t| sy_harness::Role::parse(&t))
            .map_err(|e| (1, format!("sy harness {cmd}: {role_arg}: {e}")))?,
    };
    let library = sy_harness::library::harnesses()
        .map_err(|e| (1, format!("sy harness {cmd}: the harness library: {e}")))?;
    let dialect = flag(args, "--dialect")
        .map_or_else(|| sy_plan::dialect::detect(root).dialect, str::to_owned);
    let ws = sy_plan::dialect::layout(&dialect)
        .and_then(|layout| sy_harness::resolve::Workspace::open(root, layout))
        .map_err(|e| (1, format!("sy harness {cmd}: {e}")))?;
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    Ok((
        root.to_path_buf(),
        sy_harness::compile(&role, &library, &ws, &date),
    ))
}

/// `sy harness accept <workspace> --role <id or file> [--only r1,r3] [--db <file>] [--json]`: the
/// plan's requirements as saved proposals, one each, for `sy apply` and `sy undo` (Stage H item
/// 21). Nothing is written into the workspace here.
fn harness_accept(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let (root, plan) = match harness_plan("accept", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let only: Vec<String> = flag(args, "--only")
        .map(|o| {
            o.split(',')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if let Some(unknown) = only
        .iter()
        .find(|id| !plan.requirements.iter().any(|r| &r.id == *id))
    {
        return (
            2,
            format!(
                "sy harness accept: the plan has no requirement {unknown}; 'sy harness compile' lists them"
            ),
        );
    }
    let accepted = match sy_harness::accept::proposals(&plan, &root, &only) {
        Ok(a) => a,
        Err(e) => return (1, format!("sy harness accept: {e}")),
    };
    let (_, store) = match open_store("harness accept", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let mut rows = Vec::new();
    for a in &accepted {
        let saved = match store.save(&a.proposal, &now()) {
            Ok(s) => s,
            Err(e) => return (1, format!("sy harness accept: {e}")),
        };
        // Review context (plan 12 §3, item 3): the same judgment every proposal gets.
        let edits: Vec<sy_route::review::Edit> = a
            .proposal
            .effective()
            .map(|c| sy_route::review::Edit {
                path: &c.path,
                before: &c.before,
                after: &c.after,
            })
            .collect();
        let context = sy_route::review::context(&root, &edits);
        rows.push((a, saved, context));
    }
    let ws = root.display().to_string();
    if json {
        let list: Vec<serde_json::Value> = rows
            .iter()
            .map(|(a, saved, context)| {
                serde_json::json!({
                    "requirement": a.requirement,
                    "needs": a.needs,
                    "proposal": saved_json(saved),
                    "context": context,
                })
            })
            .collect();
        return (0, serde_json::to_string_pretty(&list).unwrap_or_default());
    }
    if rows.is_empty() {
        return (
            0,
            "Nothing to accept: the role's harnesses have their supply.".to_owned(),
        );
    }
    let mut out = format!(
        "{} proposals for role {} v{}, one per requirement. Review each diff, then apply in order:\n",
        rows.len(),
        plan.role.id,
        plan.role.version
    );
    for (a, saved, context) in &rows {
        out.push_str(&format!(
            "  {} {}: {}{}\n",
            a.requirement,
            saved.id,
            saved.title,
            if a.needs.is_empty() {
                String::new()
            } else {
                format!(" (after {})", a.needs.join(", "))
            },
        ));
        for l in context.lines() {
            out.push_str(&format!("    {l}\n"));
        }
        out.push_str(&format!("    sy apply {ws} {}\n", saved.id));
    }
    out.push_str(&format!(
        "Each one undoes on its own: sy undo {ws} <proposal>."
    ));
    (0, out)
}

/// `sy harness research <workspace> --role <id or file> [--only r1,r3] [--yes] [--budget-usd <n>]
/// [--total-usd <n>] [--model <m>] [--db <file>] [--json]`: the reference track (Stage H item 22,
/// D129). The cost first; with --yes, Claude Code with web search and fetch only writes each
/// draft from sources, the gate checks every answer, and each one that passes is saved as a
/// proposal. Nothing is written into the workspace here.
fn harness_research(args: &[String]) -> (u8, String) {
    use sy_harness::research;
    let json = args.iter().any(|a| a == "--json");
    let (root, plan) = match harness_plan("research", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let only: Vec<String> = flag(args, "--only")
        .map(|o| {
            o.split(',')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let targets = research::targets(&plan, &only);
    if targets.is_empty() {
        return (
            0,
            "Nothing to research: the plan has no drafts with a research brief.".to_owned(),
        );
    }
    let num = |name: &str| flag(args, name).and_then(|v| v.parse::<f64>().ok());
    let budget = num("--budget-usd").unwrap_or(1.5);
    let total = num("--total-usd");
    if !args.iter().any(|a| a == "--yes") {
        let list: Vec<String> = targets
            .iter()
            .map(|r| {
                format!(
                    "  {} {}",
                    r.id,
                    r.fill.draft.as_ref().map(|d| d.path.as_str()).unwrap_or("")
                )
            })
            .collect();
        return (
            3,
            format!(
                "{} drafts to research from sources, about {} tokens of agent use. Each stops at ${budget}{}. The agent has web search and fetch only: no files, no shell, no MCP servers.\n{}\nNothing has run. Run again with --yes to start.",
                targets.len(),
                targets.len() as u64 * research::TOKENS_PER_DRAFT,
                total
                    .map(|t| format!("; the run stops starting drafts at ${t}"))
                    .unwrap_or_default(),
                list.join("\n")
            ),
        );
    }
    let mut r = research::Researcher::new();
    r.budget_usd = Some(budget);
    r.model = flag(args, "--model").map(str::to_owned);
    if let Some(p) = flag(args, "--agent-program") {
        r.program = p.into();
    }
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let outcomes = research::run(&plan, &only, &research::claude(&r), total, &date);
    let accepted = research::proposals(&plan, &outcomes);
    // Refused answers, kept for reading outside the workspace when --out names a folder.
    if let Some(out) = flag(args, "--out") {
        let dir = std::path::Path::new(out).join("refused");
        for o in outcomes.iter().filter(|o| o.answer.is_some()) {
            let file = dir.join(format!("{}.md", o.requirement));
            if let Err(e) = std::fs::create_dir_all(&dir)
                .and_then(|_| std::fs::write(&file, o.answer.as_deref().unwrap_or_default()))
            {
                return (1, format!("sy harness research: {}: {e}", file.display()));
            }
        }
    }
    let (_, store) = match open_store("harness research", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let mut saved_ids = Vec::new();
    for a in &accepted {
        match store.save(&a.proposal, &now()) {
            Ok(s) => saved_ids.push((a.requirement.clone(), s)),
            Err(e) => return (1, format!("sy harness research: {e}")),
        }
    }
    let cost: f64 = outcomes.iter().filter_map(|o| o.cost_usd).sum();
    if json {
        let list: Vec<serde_json::Value> = outcomes
            .iter()
            .map(|o| {
                let saved = saved_ids
                    .iter()
                    .find(|(id, _)| id == &o.requirement)
                    .map(|(_, s)| saved_json(s));
                serde_json::json!({"outcome": o, "proposal": saved})
            })
            .collect();
        return (
            0,
            serde_json::to_string_pretty(&serde_json::json!({"cost_usd": cost, "drafts": list}))
                .unwrap_or_default(),
        );
    }
    let ws = root.display().to_string();
    let mut out = String::new();
    for o in &outcomes {
        out.push_str(&format!(
            "{} {} {}{}{}\n",
            o.requirement,
            o.path,
            o.state,
            o.reason
                .as_ref()
                .map(|r| format!(": {r}"))
                .unwrap_or_default(),
            o.cost_usd
                .map(|c| format!(" (${c:.2})"))
                .unwrap_or_default()
        ));
    }
    for (id, s) in &saved_ids {
        out.push_str(&format!(
            "  {id}: proposal {}: sy apply {ws} {}\n",
            s.id, s.id
        ));
    }
    out.push_str(&format!("Spent ${cost:.2}."));
    (0, out)
}

/// `sy harness compile <workspace> --role <id or file> [--dialect <d>] [--out <new folder>] [--json]`:
/// the harness compiler (docs/plan/10-harness-compiler.md). Nothing is written into the workspace
/// (D128); --out takes a new or empty folder outside it.
fn harness_compile(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let (root, plan) = match harness_plan("compile", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let root = root.as_path();
    if let Some(out) = flag(args, "--out") {
        let dest = std::path::Path::new(out);
        // The nearest folder of --out that exists, so a new nested folder can't slip inside.
        let mut probe = if dest.is_absolute() {
            dest.to_path_buf()
        } else {
            std::path::Path::new(".").join(dest)
        };
        while !probe.exists() && probe.pop() {}
        let inside = std::fs::canonicalize(root)
            .ok()
            .zip(std::fs::canonicalize(&probe).ok())
            .is_some_and(|(r, d)| d.starts_with(r));
        if inside {
            return (
                1,
                "sy harness compile: --out can't be inside the workspace; the plan goes to review first".to_owned(),
            );
        }
        if dest.exists() && std::fs::read_dir(dest).map_or(true, |mut d| d.next().is_some()) {
            return (
                1,
                format!("sy harness compile: {out} isn't a new or empty folder"),
            );
        }
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(dest)?;
            std::fs::write(
                dest.join("supply-plan.json"),
                serde_json::to_string_pretty(&plan).expect("a plan serializes") + "\n",
            )?;
            for h in plan.uncovered.iter().filter_map(|u| u.skeleton.as_ref()) {
                let dir = dest.join("harness-drafts");
                std::fs::create_dir_all(&dir)?;
                std::fs::write(
                    dir.join(format!("{}.json", h.id)),
                    serde_json::to_string_pretty(h).expect("a harness serializes") + "\n",
                )?;
            }
            for d in plan
                .requirements
                .iter()
                .filter_map(|r| r.fill.draft.as_ref())
            {
                let p = dest.join("drafts").join(&d.path);
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(p, &d.content)?;
            }
            Ok(())
        };
        if let Err(e) = write() {
            return (1, format!("sy harness compile: {out}: {e}"));
        }
    }
    if json {
        return (
            0,
            serde_json::to_string_pretty(&plan).expect("a plan serializes"),
        );
    }
    let pct = |c: sy_harness::compile::Count| format!("{:.0}%", c.share() * 100.0);
    let mut out = format!(
        "Role {} (v{}) on {} ({}):\n",
        plan.role.id,
        plan.role.version,
        root.display(),
        plan.layout
    );
    for h in &plan.harnesses {
        out.push_str(&format!(
            "  {} ({}, {}): supply {} → {} after the plan ({} of {} gaps filled)\n",
            h.id,
            h.weight,
            h.level,
            pct(h.before),
            pct(h.after),
            h.before.gaps - h.after.gaps,
            h.before.gaps
        ));
    }
    for u in &plan.uncovered {
        out.push_str(&format!("  {} ({}): {}\n", u.output, u.weight, u.note));
    }
    out.push_str(&format!("{} requirements:\n", plan.requirements.len()));
    for r in &plan.requirements {
        let what = match (&r.fill.draft, r.fill.wires.first()) {
            (Some(d), _) => d.path.clone(),
            (None, Some(w)) => format!("{} {} += {}", w.path, w.field, w.add.join(", ")),
            _ => r.fill.note.clone().unwrap_or_default(),
        };
        out.push_str(&format!(
            "  {} {} {} [{}]: {} {}; serves {}\n",
            r.id,
            r.weight,
            r.node,
            r.words.join(", "),
            r.fill.action,
            what,
            r.needed_by
                .iter()
                .map(|n| format!("{} {}", n.harness, n.criterion))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        for a in &r.fill.alternatives {
            out.push_str(&format!(
                "      or wire {} {} += {} ({})\n",
                a.path,
                a.field,
                a.add.join(", "),
                a.why
            ));
        }
    }
    (0, out)
}

fn create(args: &[String]) -> (u8, String) {
    if args.first().map(String::as_str) == Some("write-skills") {
        return write_skills(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("fit-skills") {
        return fit_skills(&args[1..]);
    }
    let json = args.iter().any(|a| a == "--json");
    let pos = positionals(
        args,
        &["--out", "--only", "--persona", "--name", "--handle"],
    );
    let persona = flag(args, "--persona").map(sy_plan::start::Start::parse);
    let usage = "usage: sy create <spec.json> --out <new folder> [--only <id>] [--persona <id>|blank]\n       sy create --persona <id>|blank --name <your name> --out <new folder>";
    let Some(out) = flag(args, "--out") else {
        return (2, "sy create: --out <new folder> is required".to_owned());
    };
    // Skip to a starter persona or a blank workspace (L6.6): the catalog this build carries, the
    // choice applied by sy_plan::start, the one place a pick becomes Create's inputs.
    let started =
        |spec: Option<sy_plan::create::Spec>| -> Result<Option<sy_plan::start::Started>, String> {
            let Some(start) = &persona else {
                return Ok(None);
            };
            let catalog = sy_source::catalog::Catalog::builtin().map_err(|e| e.join("; "))?;
            let s = match spec {
                Some(spec) => sy_plan::start::apply(&catalog, start, spec)?,
                None => {
                    let name = flag(args, "--name")
                        .ok_or("--name <your name> is required with --persona and no spec")?;
                    let person = sy_plan::start::Person {
                        name: name.to_owned(),
                        handle: flag(args, "--handle").unwrap_or("").to_owned(),
                    };
                    sy_plan::start::spec(&catalog, start, &person)?
                }
            };
            Ok(Some(s))
        };
    let [spec_file] = pos.as_slice() else {
        if pos.is_empty() && persona.is_some() {
            return match started(None) {
                Ok(Some(s)) => create_from(args, out, json, s),
                Ok(None) => (2, usage.to_owned()),
                Err(e) => (1, format!("sy create: {e}")),
            };
        }
        return (2, usage.to_owned());
    };
    let text = match std::fs::read_to_string(spec_file) {
        Ok(t) => t,
        Err(e) => return (1, format!("sy create: {spec_file}: {e}")),
    };
    let all = match sy_plan::create::specs(&text) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy create: {spec_file}: {e}")),
    };
    let chosen: Vec<&sy_plan::create::Spec> = match flag(args, "--only") {
        Some(id) => all.iter().filter(|s| s.id == id).collect(),
        None if all.len() == 1 => all.iter().collect(),
        None => {
            let ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
            return (
                2,
                format!(
                    "sy create: {spec_file} holds {} profiles; pick one with --only ({})",
                    all.len(),
                    ids.join(", ")
                ),
            );
        }
    };
    let Some(spec) = chosen.first() else {
        return (
            1,
            format!(
                "sy create: no profile {} in {spec_file}",
                flag(args, "--only").unwrap_or("")
            ),
        );
    };
    match started(Some((*spec).clone())) {
        Ok(Some(s)) => return create_from(args, out, json, s),
        Ok(None) => {}
        Err(e) => return (1, format!("sy create: {e}")),
    }
    create_spec(args, out, json, spec)
}

/// `sy create --persona …`: Create from a persona's (or blank's) spec, then the same gate. The
/// catalog items the persona turns on are listed; Create copies them once L6.8's `adopted` lands.
fn create_from(args: &[String], out: &str, json: bool, s: sy_plan::start::Started) -> (u8, String) {
    let (code, msg) = create_spec(args, out, json, &s.spec);
    if json || s.placements.is_empty() {
        return (code, msg);
    }
    let copies = s.placements.iter().filter(|p| p.mode == "copy").count();
    let names: Vec<&str> = s.placements.iter().map(|p| p.name.as_str()).collect();
    (
        code,
        format!(
            "{msg}\nthe {} starter kit also turns on {} catalog items ({copies} to copy, {} to link), not placed yet: {}",
            s.persona.as_deref().unwrap_or(""),
            s.placements.len(),
            s.placements.len() - copies,
            names.join(", ")
        ),
    )
}

/// Create from one spec: the plan, written into a new folder, a first commit, then the gate.
fn create_spec(
    args: &[String],
    out: &str,
    json: bool,
    spec: &sy_plan::create::Spec,
) -> (u8, String) {
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let plan = match sy_plan::create::build(spec, &date) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy create: {e}")),
    };
    let dest = std::path::Path::new(out);
    if let Err(e) = sy_plan::write(&plan, None, dest) {
        return (1, format!("sy create: {e}"));
    }
    // A git repository with a first commit, as wsx makes one, unless --no-git.
    let git = if args.iter().any(|a| a == "--no-git") {
        None
    } else {
        Some(sy_plan::create::git_init(dest))
    };
    // The Create gate: every rule check on the result, no critical or high issue.
    let gate = (|| -> Result<Vec<sy_check::Issue>, String> {
        let mut ix =
            // The layout the new workspace carries, so the gate checks what `sy check` will (F1).
            sy_index::Index::open_in_memory(
                dest,
                match workspace_layout(dest) {
                    Some(l) => l?,
                    None => sy_plan::dialect::layout("snds-workspace")?,
                },
            )
            .map_err(|e| e.to_string())?;
        ix.refresh().map_err(|e| e.to_string())?;
        Ok(sy_check::run(&ix)?
            .issues
            .into_iter()
            .filter(|i| i.severity <= sy_check::Severity::High)
            .collect())
    })();
    let errors = match gate {
        Ok(e) => e,
        Err(e) => {
            return (
                1,
                format!(
                    "sy create: wrote {}, but couldn't check it: {e}",
                    dest.display()
                ),
            );
        }
    };
    if json {
        return (
            if errors.is_empty() { 0 } else { 1 },
            serde_json::json!({
                "workspace": dest, "files": plan.files.len(), "errors": errors,
                "git": git.as_ref().map(|g| match g {
                    Ok(c) => serde_json::json!({"commit": c}),
                    Err(e) => serde_json::json!({"error": e}),
                }),
            })
            .to_string(),
        );
    }
    let mut msg = format!(
        "{}: {} files for {}",
        dest.display(),
        plan.files.len(),
        spec.name
    );
    match &git {
        Some(Ok(c)) => msg.push_str(&format!(
            "\na git repository, first commit {}",
            &c[..7.min(c.len())]
        )),
        Some(Err(e)) => msg.push_str(&format!("\nno first commit: {e}")),
        None => {}
    }
    if errors.is_empty() {
        msg.push_str("\nthe Create gate: no critical or high issue");
    } else {
        msg.push_str(&format!(
            "\nthe Create gate FAILS: {} critical or high issues",
            errors.len()
        ));
        for i in errors.iter().take(10) {
            msg.push_str(&format!(
                "\n  {} {}: {}",
                i.check,
                i.nodes.first().cloned().unwrap_or_default(),
                i.summary
            ));
        }
    }
    (if errors.is_empty() { 0 } else { 1 }, msg)
}

/// `sy create write-skills <workspace> [--yes] [--only <skill>] …` (Stage 3 item 10): an agent
/// writes each outline skill at the person's level; the cost first, then one proposal. With
/// `--sources`, each is written from sources found on the web and cites them (D129).
fn write_skills(args: &[String]) -> (u8, String) {
    use sy_harness::research;
    use sy_plan::author;
    let pos = positionals(
        args,
        &[
            "--only",
            "--budget-usd",
            "--total-usd",
            "--parallel",
            "--model",
            "--agent-program",
            "--db",
        ],
    );
    let [root] = pos.as_slice() else {
        return (2, "usage: sy create write-skills <workspace> [--sources] [--yes] [--only <skill>] [--budget-usd <n>] [--total-usd <n>] [--parallel <n>]".to_owned());
    };
    let root = std::path::Path::new(root);
    let sources = args.iter().any(|a| a == "--sources");
    let mut which = author::outlines(root);
    if let Some(only) = flag(args, "--only") {
        which.retain(|p| p == &format!("03-skills/{only}/SKILL.md"));
    }
    if which.is_empty() {
        return (
            0,
            "No outline skills to write: every skill here is written.".to_owned(),
        );
    }
    let num = |name: &str, d: f64| {
        flag(args, name)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(d)
    };
    let budget = num("--budget-usd", if sources { 1.5 } else { 1.0 });
    let total = flag(args, "--total-usd").and_then(|v| v.parse::<f64>().ok());
    if !args.iter().any(|a| a == "--yes") {
        return (
            3,
            format!(
                "{} outline skills to write, about {} tokens of agent use. Each stops at ${budget}{}. {}\nNothing has run. Run again with --yes to start.",
                which.len(),
                which.len() as u64
                    * if sources {
                        research::TOKENS_PER_DRAFT
                    } else {
                        author::TOKENS_PER_SKILL
                    },
                total
                    .map(|t| format!("; the run stops starting skills at ${t}"))
                    .unwrap_or_default(),
                if sources {
                    "Each is written from sources found on the web, and cites them. The agent has web search and fetch only: it sees the outline, never the profile."
                } else {
                    "The agent has no tools: it sees only the outline and the profile. Add --sources to have each written from sources and cite them."
                }
            ),
        );
    }
    let model = flag(args, "--model").map(str::to_owned);
    let program = flag(args, "--agent-program");
    let parallel = num("--parallel", 3.0) as usize;
    let outcomes = if sources {
        let mut r = research::Researcher::new();
        r.budget_usd = Some(budget);
        r.model = model;
        if let Some(p) = program {
            r.program = p.into();
        }
        let date = chrono::Local::now().format("%Y-%m-%d").to_string();
        research::outline_skills(root, &which, &research::claude(&r), parallel, total, &date)
    } else {
        let mut w = author::Writer::new();
        w.budget_usd = Some(budget);
        w.model = model;
        if let Some(p) = program {
            w.program = p.into();
        }
        author::run(root, &which, &author::claude(&w), parallel, total)
    };
    let changes: Vec<sy_write::Change> = outcomes
        .iter()
        .filter_map(|o| {
            let after = o.text.clone()?;
            let before = std::fs::read(root.join(&o.path)).ok()?;
            Some(sy_write::Change::new(&o.path, before, after.into_bytes()))
        })
        .collect();
    let mut out = String::new();
    for o in &outcomes {
        out.push_str(&format!(
            "{} {}{}{}\n",
            o.path,
            o.state,
            o.reason
                .as_ref()
                .map(|r| format!(": {r}"))
                .unwrap_or_default(),
            o.cost_usd
                .map(|c| format!(" (${c:.2})"))
                .unwrap_or_default()
        ));
    }
    if changes.is_empty() {
        return (1, format!("{out}Nothing written."));
    }
    let proposal = sy_write::Proposal {
        title: format!("{} {} written by an agent", changes.len(), if changes.len() == 1 { "skill" } else { "skills" }),
        why: if sources {
            "Outline skills written at the person's level from cited sources (D129), each checked before use"
        } else {
            "Outline skills written at the person's level (Stage 3 item 10), each checked before use"
        }
        .to_owned(),
        changes,
    };
    let mut store_args = vec![root.display().to_string()];
    if let Some(db) = flag(args, "--db") {
        store_args.extend(["--db".to_owned(), db.to_owned()]);
    }
    let (_, store) = match open_store("create", &store_args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let mut saved = match store.save(&proposal, &now()) {
        Ok(s) => s,
        Err(e) => return (1, format!("{out}sy create: {e}")),
    };
    match sy_write::apply(root, &proposal, sy_write::proposal::QUIET) {
        Ok(done) => {
            saved.state = sy_write::store::State::Applied;
            saved.written = done.written.iter().map(|c| c.path.clone()).collect();
            saved.created_dirs = done.created_dirs.clone();
            let _ = store.update(&saved);
            let n = saved.written.len();
            out.push_str(&format!(
                "Written as proposal {}: {n} {}. `sy undo {}` puts {} back.",
                saved.id,
                if n == 1 { "skill" } else { "skills" },
                root.display(),
                if n == 1 { "it" } else { "them" }
            ));
            (0, out)
        }
        Err(e) => (
            1,
            format!(
                "{out}Nothing written: {e}. The skills are saved as proposal {}.",
                saved.id
            ),
        ),
    }
}

/// `sy create fit-skills <workspace> [--yes] [--only <skill>]` (D291): one agent run with no tools
/// says how the skills copied from a library should work for this person; the cost first, then one
/// proposal of notes to review. The skills themselves never change.
fn fit_skills(args: &[String]) -> (u8, String) {
    use sy_plan::{author, fit};
    let pos = positionals(
        args,
        &[
            "--only",
            "--budget-usd",
            "--model",
            "--agent-program",
            "--db",
        ],
    );
    let [root] = pos.as_slice() else {
        return (2, "usage: sy create fit-skills <workspace> [--yes] [--only <skill>] [--budget-usd <n>] [--model <name>]".to_owned());
    };
    let root = std::path::Path::new(root);
    let mut skills = match fit::unfitted(root) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy create: {e}")),
    };
    if let Some(only) = flag(args, "--only") {
        skills.retain(|(name, _)| name == only);
    }
    if skills.is_empty() {
        return (
            0,
            "No skills to fit: none here came from a library without a note already.".to_owned(),
        );
    }
    let profile = std::fs::read_to_string(root.join("06-context/profile.yaml")).unwrap_or_default();
    let Some(about) = fit::about(&fit::profile_fields(&profile)) else {
        return (
            1,
            "Nothing to fit them to: 06-context/profile.yaml doesn't say what you do. Add contexts.work.role or contexts.work.summary.".to_owned(),
        );
    };
    let left = skills.len().saturating_sub(fit::MAX_SKILLS);
    skills.truncate(fit::MAX_SKILLS);
    let names: Vec<String> = skills.iter().map(|(n, _)| n.clone()).collect();
    let prompt = format!(
        "{}\n\n{}\n",
        fit::context(&about, &skills, &fit::fence),
        fit::request()
    );
    let budget = flag(args, "--budget-usd")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(1.0);
    let more = if left > 0 {
        format!(" {left} more wait for the next run.")
    } else {
        String::new()
    };
    if !args.iter().any(|a| a == "--yes") {
        return (
            3,
            format!(
                "{} to fit: {}. About {} tokens of agent use, and it stops at ${budget}.{more} The agent has no tools: it sees only the start of each skill and what your profile says about your work.\nNothing has run. Run again with --yes to start.",
                format_args!(
                    "{} {}",
                    names.len(),
                    if names.len() == 1 { "skill" } else { "skills" }
                ),
                names.join(", "),
                prompt.len().div_ceil(4),
            ),
        );
    }
    let mut w = author::Writer::new();
    w.budget_usd = Some(budget);
    w.model = flag(args, "--model").map(str::to_owned);
    if let Some(p) = flag(args, "--agent-program") {
        w.program = p.into();
    }
    let dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => return (1, format!("sy create: {e}")),
    };
    let (body, cost) = match author::answer(&author::claude(&w)(&prompt, dir.path())) {
        Ok(a) => a,
        Err(e) => return (1, format!("Nothing written: {e}.")),
    };
    let cost = cost.map(|c| format!(" (${c:.2})")).unwrap_or_default();
    let Some(proposal) = fit::propose(root, &fit::parse(&body, &names)) else {
        return (
            0,
            format!("Nothing to change{cost}: the skills fit as they are.{more}"),
        );
    };
    let mut store_args = vec![root.display().to_string()];
    if let Some(db) = flag(args, "--db") {
        store_args.extend(["--db".to_owned(), db.to_owned()]);
    }
    let (_, store) = match open_store("create", &store_args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let saved = match store.save(&proposal, &now()) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy create: {e}")),
    };
    let files: String = proposal
        .changes
        .iter()
        .map(|c| format!("  {}\n", c.path))
        .collect();
    (
        0,
        format!(
            "{}{cost}, saved as proposal {}:\n{files}Nothing is written yet. `sy apply {} {}` writes it.{more}",
            proposal.title,
            saved.id,
            root.display(),
            saved.id
        ),
    )
}

/// `sy score` (Stage 3 item 7): the scorecard for an output against its source.
fn score(args: &[String]) -> (u8, String) {
    use sy_plan::score as sc;
    let json = args.iter().any(|a| a == "--json");
    let pos = positionals(
        args,
        &[
            "--source-dialect",
            "--output-dialect",
            "--plan",
            "--baseline",
            "--scan",
            "--out",
            "--corpus",
        ],
    );
    let save = |cards: &[(String, sc::Scorecard)]| -> Result<(), String> {
        let Some(out) = flag(args, "--out") else {
            return Ok(());
        };
        let out = std::path::Path::new(out);
        std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
        for (name, c) in cards {
            let base = out.join(sy_plan::scan::scan_id(name));
            std::fs::write(
                base.with_extension("json"),
                serde_json::to_string_pretty(c).unwrap_or_default(),
            )
            .and_then(|()| std::fs::write(base.with_extension("md"), c.markdown()))
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    let report = |cards: Vec<(String, sc::Scorecard)>| -> (u8, String) {
        if let Err(e) = save(&cards) {
            return (1, format!("sy score: {e}"));
        }
        let ok = cards.iter().all(|(_, c)| c.passed());
        if json {
            let v: serde_json::Map<String, serde_json::Value> = cards
                .iter()
                .map(|(n, c)| (n.clone(), serde_json::to_value(c).unwrap_or_default()))
                .collect();
            return (
                if ok { 0 } else { 1 },
                serde_json::to_string_pretty(&v).unwrap_or_default(),
            );
        }
        let mut out = String::new();
        for (name, c) in &cards {
            out.push_str(&format!(
                "{name}: {}\n",
                if c.passed() {
                    "every gate passes"
                } else {
                    "A GATE FAILS"
                }
            ));
            for g in &c.gates {
                let mark = match g.passed {
                    Some(true) => "pass",
                    Some(false) => "FAIL",
                    None => "tracked",
                };
                out.push_str(&format!(
                    "  {:>2} {:<20} {:<8} {}\n",
                    g.metric, g.name, mark, g.value
                ));
                if g.passed == Some(false) {
                    for e in g.examples.iter().take(5) {
                        out.push_str(&format!("       {e}\n"));
                    }
                }
            }
        }
        (if ok { 0 } else { 1 }, out.trim_end().to_owned())
    };
    if let Some(corpus) = flag(args, "--corpus") {
        let set = match corpus {
            "T2" => "t2",
            "T4" => "t4",
            _ => {
                return (
                    2,
                    format!(
                        "sy score --corpus: T2 or T4, not {corpus} (T3 is checked by scripts/t3-check.py and t3-on-t2.py; your T1 snapshot is scored with sy score and --baseline)"
                    ),
                );
            }
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus")
            .join(set);
        let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(&root)
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        dirs.sort();
        if dirs.is_empty() {
            return (
                1,
                format!("sy score: no {corpus} workspaces at {}", root.display()),
            );
        }
        let mut cards = Vec::new();
        for d in dirs {
            let name = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            // T4's folders are named for their dialect; T2's are detected (wsx).
            let dialect = if set == "t4" {
                name.clone()
            } else {
                sy_plan::dialect::detect(&d).dialect
            };
            let tmp = match tempfile::tempdir() {
                Ok(t) => t,
                Err(e) => return (1, format!("sy score: {e}")),
            };
            // As Import does: a snapshot first, so the source and the output are both outside
            // git (inside the repo, the index would honor the fixture's .gitignore and the copy's
            // index wouldn't).
            let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            let source = match sy_plan::snapshot::take(
                &d,
                &tmp.path().join("snap"),
                Some(&name),
                None,
                &stamp,
            ) {
                Ok((p, _)) => p,
                Err(e) => return (1, format!("sy score: {name}: {e}")),
            };
            let dest = tmp.path().join("copy");
            let card = sc::copy_import(&source, &dialect, &dest).and_then(|plan| {
                sc::score(&sc::Inputs {
                    source: &source,
                    output: &dest,
                    source_dialect: &dialect,
                    output_dialect: &dialect,
                    plan: Some(&plan),
                    baseline: None,
                    scan: None,
                })
            });
            match card {
                Ok(c) => cards.push((format!("{set}/{name}"), c)),
                Err(e) => return (1, format!("sy score: {name}: {e}")),
            }
        }
        return report(cards);
    }
    let [source, output] = pos.as_slice() else {
        return (2, "usage: sy score <source> <output> [--plan <plan.json>] [--baseline <baseline.json>] [--scan <folder>] [--out <folder>] | sy score --corpus T4".to_owned());
    };
    let (source, output) = (std::path::Path::new(source), std::path::Path::new(output));
    let sd = flag(args, "--source-dialect")
        .map_or_else(|| sy_plan::dialect::detect(source).dialect, str::to_owned);
    let od = flag(args, "--output-dialect")
        .map_or_else(|| sy_plan::dialect::detect(output).dialect, str::to_owned);
    let read = |name: &str| -> Result<Option<String>, String> {
        flag(args, name)
            .map(|p| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
            .transpose()
    };
    let plan: Option<sy_plan::Plan> = match read("--plan").and_then(|t| {
        t.map(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
            .transpose()
    }) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy score: --plan: {e}")),
    };
    let baseline: Option<sy_route::baseline::Baseline> = match read("--baseline").and_then(|t| {
        t.map(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
            .transpose()
    }) {
        Ok(b) => b,
        Err(e) => return (1, format!("sy score: --baseline: {e}")),
    };
    let card = sc::score(&sc::Inputs {
        source,
        output,
        source_dialect: &sd,
        output_dialect: &od,
        plan: plan.as_ref(),
        baseline: baseline.as_ref().map(|b| b.rows.as_slice()),
        scan: flag(args, "--scan").map(std::path::Path::new),
    });
    match card {
        Ok(c) => {
            let name = output
                .file_name()
                .map_or("score".to_owned(), |n| n.to_string_lossy().into_owned());
            report(vec![(name, c)])
        }
        Err(e) => (1, format!("sy score: {e}")),
    }
}

/// `sy import scan` (Stage 3 item 5): the pre-pass, the expected cost, and on `--yes` one
/// read-only agent pass per packet, then the assembly.
fn import_scan(args: &[String], snapshot: &str) -> (u8, String) {
    use sy_plan::scan;
    let root = match std::path::Path::new(snapshot).canonicalize() {
        Ok(r) => r,
        Err(e) => return (1, format!("sy import scan: {snapshot}: {e}")),
    };
    let Some(out) = flag(args, "--out") else {
        return (2, "sy import scan: --out <new folder> is required (outside git: raw findings stay on this machine)".to_owned());
    };
    let out = std::path::Path::new(out);
    let number = |name: &str, default: f64| -> Result<f64, String> {
        flag(args, name).map_or(Ok(default), |v| {
            v.parse()
                .map_err(|_| format!("sy import scan: {name} takes a number"))
        })
    };
    let (per_pass, minutes, parallel) = match (
        number("--budget-usd", 10.0),
        number("--timeout-min", 30.0),
        number("--parallel", 4.0),
    ) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c as usize),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return (2, e),
    };
    let total = match flag(args, "--total-usd").map(str::parse::<f64>) {
        None => None,
        Some(Ok(t)) => Some(t),
        Some(Err(_)) => return (2, "sy import scan: --total-usd takes a number".to_owned()),
    };
    let dialect = flag(args, "--dialect")
        .map_or_else(|| sy_plan::dialect::detect(&root).dialect, str::to_owned);
    let edge = match edge_cases(flag(args, "--edge")) {
        Ok(e) => e,
        Err(e) => return (1, format!("sy import scan: {e}")),
    };
    let pre = match sy_plan::prepass::prepass(&root, &dialect, &edge) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy import scan: {e}")),
    };
    let id = scan::scan_id(
        flag(args, "--scan")
            .unwrap_or_else(|| out.file_name().and_then(|n| n.to_str()).unwrap_or("scan")),
    );
    let rules = scan::rule_findings(&pre.issues);
    let jobs = scan::jobs(&id, &pre.packets, &rules);
    let est = scan::estimate(&jobs);
    if !args.iter().any(|a| a == "--yes") {
        return (
            3,
            format!(
                "scan {id}: {} passes over {} files, about {} of agent use. Each pass stops at ${per_pass} or {minutes} minutes{}.\nNothing has run. Run again with --yes to start.",
                est.passes,
                est.files,
                tokens(est.tokens),
                total
                    .map(|t| format!("; the scan stops starting passes at ${t}"))
                    .unwrap_or_default()
            ),
        );
    }
    if let Err(e) = scan::prepare(out, &root) {
        return (1, format!("sy import scan: {e}"));
    }
    let out = match out.canonicalize() {
        Ok(o) => o,
        Err(e) => return (1, format!("sy import scan: {e}")),
    };
    let saved = scan::save_jobs(&out, &jobs, &rules)
        .and_then(|()| serde_json::to_string_pretty(&pre).map_err(|e| e.to_string()))
        .and_then(|t| std::fs::write(out.join("prepass.json"), t).map_err(|e| e.to_string()));
    if let Err(e) = saved {
        return (1, format!("sy import scan: {e}"));
    }
    let mut agent = scan::ClaudeCode::new(&root);
    agent.model = flag(args, "--model").map(str::to_owned);
    agent.budget_usd = Some(per_pass);
    agent.timeout = std::time::Duration::from_secs_f64(minutes * 60.0);
    if let Some(p) = flag(args, "--agent-program") {
        agent.program = p.into();
    }
    eprintln!("scan {id}: {} passes, {parallel} at a time", jobs.len());
    let results = scan::run_passes(
        &jobs,
        &root,
        &agent,
        &out.join("work"),
        parallel,
        total,
        &|r| {
            eprintln!(
                "  {} {}{}{}",
                r.pass,
                r.state,
                r.reason
                    .as_ref()
                    .map(|w| format!(": {w}"))
                    .unwrap_or_default(),
                r.cost_usd
                    .map(|c| format!(" (${c:.2})"))
                    .unwrap_or_default()
            );
            if let Err(e) = scan::save_result(&out, r) {
                eprintln!("  {}: couldn't save: {e}", r.pass);
            }
        },
    );
    finish_scan(&out, &id, &jobs, &results, &rules, flag(args, "--deny"))
}

/// A token count in words.
fn tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} million tokens", n as f64 / 1e6)
    } else {
        format!("{n} tokens")
    }
}

/// Assembles a scan's passes and writes the results, the summary only through the gate.
fn finish_scan(
    dir: &std::path::Path,
    scan: &str,
    jobs: &[sy_plan::scan::PassJob],
    results: &[sy_plan::scan::PassResult],
    rules: &[sy_plan::scan::RuleFinding],
    deny_file: Option<&str>,
) -> (u8, String) {
    use sy_plan::scan;
    let a = match scan::assemble(scan, jobs, results, rules) {
        Ok(a) => a,
        Err(e) => return (1, format!("sy import scan: {e}")),
    };
    let deny_path = deny_file
        .map(std::path::PathBuf::from)
        .or_else(scan::deny_path);
    let deny = deny_path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| scan::Deny::parse(&t));
    let gate = match scan::write_assembly(dir, &a, deny.as_ref()) {
        Ok(g) => g,
        Err(e) => return (1, format!("sy import scan: {e}")),
    };
    let s = &a.summary;
    let mut out = format!(
        "{}: {} of {} files covered, {} of {} passes complete, {} findings ({} retracted), ${:.2}, {}\nraw findings: {}",
        s.scan,
        s.covered,
        s.assigned,
        s.passes_complete.len(),
        s.passes,
        s.findings,
        s.retracted,
        s.cost_usd,
        tokens(s.tokens),
        dir.join("findings-all.jsonl").display()
    );
    for p in s.problems.iter().take(10) {
        out.push_str(&format!("\nproblem: {p}"));
    }
    out.push_str(&match gate {
        scan::Gate::Written(p) => format!("\nsummary (passed the deny list): {}", p.display()),
        scan::Gate::Blocked(terms) => format!(
            "\nsummary NOT written: it names {} denied term(s): {}",
            terms.len(),
            terms.join(", ")
        ),
        scan::Gate::NoList => format!(
            "\nsummary NOT written: no deny list to check it against{}",
            deny_path
                .map(|p| format!(" (add terms to {}, one per line)", p.display()))
                .unwrap_or_default()
        ),
    });
    (if s.ok() { 0 } else { 1 }, out)
}

/// Edge cases from a JSON-lines file: each line's `id` and `utterance`. Lines with no utterance,
/// or a `source` other than `edge-case` (an oracle file's header and other rows), are skipped.
fn edge_cases(path: Option<&str>) -> Result<Vec<sy_route::baseline::EdgeCase>, String> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Vec::new();
    for (n, line) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("{path}:{}: {e}", n + 1))?;
        if v.get("utterance").is_none()
            || v.get("source")
                .and_then(|s| s.as_str())
                .is_some_and(|s| s != "edge-case")
        {
            continue;
        }
        out.push(serde_json::from_value(v).map_err(|e| format!("{path}:{}: {e}", n + 1))?);
    }
    Ok(out)
}

/// `sy plan from|check|diff|write` (Stage 3 item 2): the workspace plan.
fn plan(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let pos = positionals(
        args,
        &["--layout", "--name", "--dialect", "--out", "--source"],
    );
    let read_plan = |path: &str| -> Result<sy_plan::Plan, (u8, String)> {
        let text =
            std::fs::read_to_string(path).map_err(|e| (1, format!("sy plan: {path}: {e}")))?;
        serde_json::from_str(&text).map_err(|e| (1, format!("sy plan: {path} isn't a plan: {e}")))
    };
    let source = flag(args, "--source").map(std::path::Path::new);
    match pos.as_slice() {
        ["from", folder] => {
            let Some(layout_file) = flag(args, "--layout") else {
                return (2, "sy plan from: --layout <file> is required".to_owned());
            };
            let layout = match std::fs::read_to_string(layout_file)
                .map_err(|e| e.to_string())
                .and_then(|t| sy_model::layout::Layout::from_json(&t))
            {
                Ok(l) => l,
                Err(e) => return (1, format!("sy plan from: {layout_file}: {e}")),
            };
            let root = std::path::Path::new(folder);
            let name = flag(args, "--name").map_or_else(
                || root.file_name().map_or("workspace".to_owned(), |n| n.to_string_lossy().into_owned()),
                str::to_owned,
            );
            let dialect = flag(args, "--dialect").unwrap_or("snds-workspace");
            let plan = match sy_plan::from_folder(root, layout, &name, dialect) {
                Ok(p) => p,
                Err(e) => return (1, format!("sy plan from: {e}")),
            };
            let text = serde_json::to_string_pretty(&plan).unwrap_or_default();
            match flag(args, "--out") {
                Some(out) => match std::fs::write(out, text + "\n") {
                    Ok(()) => (
                        0,
                        format!(
                            "{out}: {} files, {} links, {} excluded, {} nodes, {} edges",
                            plan.files.len(), plan.links.len(), plan.excluded.len(), plan.nodes.len(), plan.edges.len()
                        ),
                    ),
                    Err(e) => (1, format!("sy plan from: {out}: {e}")),
                },
                None => (0, text),
            }
        }
        ["check", file] => {
            let plan = match read_plan(file) {
                Ok(p) => p,
                Err(e) => return e,
            };
            let problems = sy_plan::validate(&plan);
            let code = u8::from(!problems.is_empty());
            if json {
                return (code, serde_json::json!({"valid": problems.is_empty(), "problems": problems}).to_string());
            }
            if problems.is_empty() {
                (0, format!("{file}: a valid plan, {} files", plan.files.len()))
            } else {
                (1, problems.join("\n"))
            }
        }
        ["diff", file, folder] => {
            let plan = match read_plan(file) {
                Ok(p) => p,
                Err(e) => return e,
            };
            match sy_plan::diff(&plan, source, std::path::Path::new(folder)) {
                Ok(d) if json => (0, serde_json::to_string_pretty(&d).unwrap_or_default()),
                Ok(d) => {
                    let count = |s: sy_plan::State| d.iter().filter(|f| f.state == s).count();
                    let mut out = format!(
                        "{} added, {} changed, {} the same, {} extra",
                        count(sy_plan::State::Added), count(sy_plan::State::Changed),
                        count(sy_plan::State::Same), count(sy_plan::State::Extra)
                    );
                    for f in d.iter().filter(|f| f.state != sy_plan::State::Same) {
                        out.push_str(&format!("\n{:<8} {}", format!("{:?}", f.state).to_lowercase(), f.path));
                    }
                    (0, out)
                }
                Err(e) => (1, format!("sy plan diff: {e}")),
            }
        }
        ["write", file, dest] => {
            let plan = match read_plan(file) {
                Ok(p) => p,
                Err(e) => return e,
            };
            match sy_plan::write(&plan, source, std::path::Path::new(dest)) {
                Ok(w) if json => (0, serde_json::json!({"files": w.files, "bytes": w.bytes, "folder": dest}).to_string()),
                Ok(w) => (0, format!("Wrote {} files ({} bytes) into {dest}.", w.files, w.bytes)),
                Err(e) => (1, format!("sy plan write: {e}")),
            }
        }
        _ => (2, "usage: sy plan from <folder> --layout <file> | check <plan.json> | diff <plan.json> <folder> | write <plan.json> <new folder> [--source <dir>]".to_owned()),
    }
}

/// `sy setup request|status` (D147): an agent asks for an installer run, and reads where things
/// stand. Nothing here runs an installer: the app does, on your approval or standing permission.
fn setup(args: &[String]) -> (u8, String) {
    use sy_access::setup as su;
    // `sy setup detected <workspace>` (L6.1): every agent app found here, in one plan.
    if args.first().is_some_and(|a| a == "detected") {
        return setup_detected(&args[1..]);
    }
    // `sy setup git <repo>` (L5.6): the commit guard.
    if args.first().is_some_and(|a| a == "git") {
        return setup_git(&args[1..]);
    }
    // `sy setup <surface> <workspace>` (L5.2): an agent app's connector.
    if let Some(surface) = args.first().filter(|a| !a.starts_with('-'))
        && !matches!(surface.as_str(), "request" | "status")
    {
        return setup_surface(surface, &args[1..]);
    }
    let json = args.iter().any(|a| a == "--json");
    let pos = positionals(args, &["--why", "--from"]);
    let (Some(cmd), Some(root)) = (pos.first(), pos.get(1)) else {
        return (
            2,
            "sy setup: request <workspace> <installer> --why <text>, or status <workspace>. Run 'sy --help'."
                .to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    let Some(dir) = su::data_dir() else {
        return (2, "sy setup: no data folder".to_owned());
    };
    match *cmd {
        "request" => {
            let Some(spec) = pos.get(2) else {
                return (2, "sy setup request: name the installer.".to_owned());
            };
            let (name, arg) = spec
                .split_once('=')
                .map_or((*spec, None), |(n, a)| (n, Some(a)));
            let action = if args.iter().any(|a| a == "--uninstall") {
                "uninstall"
            } else {
                "install"
            };
            let from = flag(args, "--from").unwrap_or("an agent");
            match su::request(
                root,
                &dir,
                name,
                arg,
                action,
                flag(args, "--why").unwrap_or(""),
                from,
            ) {
                Ok(r) if json => (0, serde_json::to_string_pretty(&r).unwrap_or_default()),
                Ok(r) => (
                    0,
                    format!(
                        "Asked ({}): {action} {spec}. The app shows it to you to approve, or runs it on a standing permission.",
                        r.id
                    ),
                ),
                Err(e) => (2, format!("sy setup request: {e}")),
            }
        }
        "status" => {
            let s = su::status(root, &sy_access::Env::from_process(), Some(&dir));
            if json {
                return (0, serde_json::to_string_pretty(&s).unwrap_or_default());
            }
            let waiting: Vec<String> = s
                .requests
                .iter()
                .filter(|r| r.state == "waiting")
                .map(|r| format!("  {} {}: {}", r.action, r.installer, r.why))
                .collect();
            (
                0,
                format!(
                    "Installers: {}\nPinned {} · checkout {} · on main: {}\nWaiting requests: {}\n{}",
                    s.installers.join(", "),
                    s.pin
                        .pinned
                        .as_deref()
                        .map_or("nothing", |p| &p[..p.len().min(7)]),
                    s.pin
                        .checkout
                        .as_deref()
                        .map_or("?", |p| &p[..p.len().min(7)]),
                    s.pin
                        .pinned_on_main
                        .map_or("unknown", |b| if b { "yes" } else { "no" }),
                    waiting.len(),
                    waiting.join("\n")
                ),
            )
        }
        other => (2, format!("sy setup: no command {other}. Run 'sy --help'.")),
    }
}

/// `sy setup detected <workspace> [--only a,b] [--skip a,b] [--apply [--expect <id>]]
/// [--installs <dir>] [--json]` (Stage L item L6.1, plan 18 §7.2): the guided start's detect and
/// wire steps. Finds the agent apps here, read-only, and plans wiring every one kept, as
/// `sy setup <app>` does for one. Only a person applies it, once; an agent's shell is refused.
fn setup_detected(args: &[String]) -> (u8, String) {
    use sy_surface::wire;
    let usage = "sy setup detected: <workspace> [--only <app,app>] [--skip <app,app>] [--apply [--expect <id>]] [--installs <dir>] [--json]";
    let pos = positionals(args, &["--only", "--skip", "--expect", "--installs"]);
    let Some(root) = pos.first() else {
        return (2, usage.to_owned());
    };
    let root = std::path::absolute(root).unwrap_or_else(|_| PathBuf::from(root));
    let json = args.iter().any(|a| a == "--json");
    let apply = args.iter().any(|a| a == "--apply");
    let list = |name: &str| -> Vec<String> {
        flag(args, name)
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let only = flag(args, "--only").map(|_| list("--only"));
    let skip = list("--skip");
    let catalog = match sy_surface::catalog() {
        Ok(c) => c,
        Err(e) => return (1, format!("sy setup detected: {e}")),
    };
    let Some(installs) = flag(args, "--installs")
        .map(PathBuf::from)
        .or_else(|| sy_access::uninstall::Where::here().map(|w| w.installs()))
    else {
        return (2, "sy setup detected: no data folder".to_owned());
    };
    let sign = sy_access::install::agent_sign(&|k| std::env::var(k).ok());
    if apply && let Some(sign) = sign {
        return (
            1,
            format!(
                "sy setup detected: {sign} is set, so this looks like an agent's shell. Only a person wires agent apps; show them the plan and ask them to run it in their own terminal."
            ),
        );
    }
    let sy = this_program();
    let env = sy_surface::Env::here(false);
    let found = wire::detect(&catalog, &env);
    let choice = wire::Choice {
        only: only.as_deref(),
        skip: &skip,
    };
    let plan = match wire::plan(&catalog, &env, &found, choice, &root, &sy, &installs) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy setup detected: {e}")),
    };
    let ws = root.display().to_string();
    let contract = std::fs::read_to_string(root.join(sy_surface::contract::CONTRACT_FILE))
        .ok()
        .and_then(|t| sy_surface::contract::inspect(&t).ok())
        .map(|(f, _)| match f {
            sy_surface::contract::Found::InPlace { .. } => "in place",
            sy_surface::contract::Found::HandEdited { .. } => "edited by hand",
            sy_surface::contract::Found::Missing => "missing",
        })
        .unwrap_or("missing");
    let mcp_missing: Vec<&str> = plan
        .parts
        .iter()
        .filter(|p| !mcp_entry_in_place(&p.id, &ws))
        .map(|p| p.id.as_str())
        .collect();
    if json && !apply {
        let v = serde_json::json!({
            "workspace": ws, "found": found, "plan": plan, "writes": plan.writes(),
            "mcp_missing": mcp_missing, "contract": contract,
            "apply": format!("sy setup detected {} --apply --expect {}", shell_word(&ws), plan.id),
            "agent_shell": sign.is_some(),
        });
        return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let mut out = vec![format!(
        "{} agent app{} found on this computer (checked {} in {} ms).",
        found.apps.len(),
        if found.apps.len() == 1 { "" } else { "s" },
        found.checked,
        found.elapsed_ms
    )];
    for a in &found.apps {
        out.push(format!(
            "  {}: {}. Found by {}.",
            a.label,
            match a.coordination {
                wire::Coordination::Enforced => "enforced",
                wire::Coordination::Advised => "advised",
            },
            a.how.join("; ")
        ));
    }
    if found.apps.is_empty() {
        out.push("No agent app to wire. Install one, then run this again.".to_owned());
        return (0, out.join("\n"));
    }
    out.push(format!("The plan for {ws}:"));
    for p in &plan.parts {
        out.push(format!(
            "  {} ({}):",
            p.label,
            match (p.setup.connector, p.setup.enforced) {
                (true, true) => "hooks register each session and can pause a write",
                (true, false) => "hooks register each session; a collision is a warning",
                (false, _) => "no hooks; its rules tell the agent to run `sy prime`",
            }
        ));
        for w in &p.setup.plan.writes {
            out.push(format!(
                "    {}: {}",
                w.path,
                if w.mode == "merged-entry" {
                    "Synapse's hooks merged in"
                } else {
                    "a marked block at the end"
                }
            ));
        }
        for k in &p.setup.plan.skipped {
            out.push(format!("    {}: {}", k.path, k.why));
        }
    }
    for k in &plan.left_out {
        out.push(format!("  {}: {}", k.path, k.why));
    }
    if !mcp_missing.is_empty() {
        out.push(format!(
            "  MCP entry sy-health missing for {}; run in your own terminal: sy access surfaces --workspace {} --apply",
            mcp_missing.join(", "),
            shell_word(&ws)
        ));
    }
    out.push(format!(
        "  Contract section in {}: {contract}{}",
        sy_surface::contract::CONTRACT_FILE,
        if contract == "in place" {
            String::new()
        } else {
            format!("; `sy contract plan {}` proposes it", shell_word(&ws))
        }
    ));
    if plan.writes() == 0 {
        out.push("Everything found is already wired.".to_owned());
        return (0, out.join("\n"));
    }
    if !apply {
        out.push(format!("Plan {}. Nothing was written.", plan.id));
        out.push(format!(
            "To wire them all, in your own terminal: sy setup detected {} --apply --expect {}",
            shell_word(&ws),
            plan.id
        ));
        return (0, out.join("\n"));
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let by = wire::Applier {
        agent_sign: None,
        expect: flag(args, "--expect"),
    };
    match wire::apply(&plan, &installs, &now, by) {
        Ok(w) => {
            out.insert(0, "Written, each file backed up:".to_owned());
            let labels: Vec<&str> = plan
                .parts
                .iter()
                .filter(|p| w.apps.iter().any(|(id, _)| *id == p.id))
                .map(|p| p.label.as_str())
                .collect();
            out.push(format!(
                "Restart {} to load the hooks. To undo one: sy setup <app> {} --uninstall",
                labels.join(", "),
                shell_word(&ws)
            ));
            (0, out.join("\n"))
        }
        Err(e) => (1, format!("sy setup detected: {e}")),
    }
}

/// Whether the gateway installer placed the `sy-health` MCP entry for this app and workspace.
fn mcp_entry_in_place(surface: &str, ws: &str) -> bool {
    sy_access::daemon::data_dir()
        .map(|a| sy_access::surfaces::load_records(&a))
        .unwrap_or_default()
        .iter()
        .any(|r| {
            r.apps.iter().any(|a| a == surface)
                && r.entries.get("sy-health").is_some_and(|e| {
                    e["args"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x == ws))
                })
        })
}

/// `sy setup git <repo> [--apply | --uninstall] [--store <dir>] [--installs <dir>] [--json]` (Stage
/// L item L5.6, D266): the commit guard in a repository's `pre-commit` and `commit-msg` hooks, the
/// hard stop for apps whose hooks can't pause a write. The plan comes first and writes nothing;
/// only a person applies or undoes it.
fn setup_git(args: &[String]) -> (u8, String) {
    use sy_surface::{guard, install};
    let usage =
        "sy setup git: <repo> [--apply | --uninstall] [--store <dir>] [--installs <dir>] [--json]";
    let pos = positionals(args, &["--installs", "--store"]);
    let Some(repo) = pos.first() else {
        return (2, usage.to_owned());
    };
    let repo = std::path::absolute(repo).unwrap_or_else(|_| PathBuf::from(repo));
    let json = args.iter().any(|a| a == "--json");
    let apply = args.iter().any(|a| a == "--apply");
    let undo = args.iter().any(|a| a == "--uninstall");
    let Some(installs) = flag(args, "--installs")
        .map(PathBuf::from)
        .or_else(|| sy_access::uninstall::Where::here().map(|w| w.installs()))
    else {
        return (2, "sy setup git: no data folder".to_owned());
    };
    if (apply || undo)
        && let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok())
    {
        return (
            1,
            format!(
                "sy setup git: {sign} is set, so this looks like an agent's shell. Only a person places the commit guard; run it in your own terminal."
            ),
        );
    }
    let (hooks, _) = match guard::hooks_dir(&repo) {
        Ok(h) => h,
        Err(e) => return (1, format!("sy setup git: {e}")),
    };
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let in_repo = |r: &install::Record| {
        std::path::Path::new(&r.path)
            .parent()
            .is_some_and(|d| canon(d) == canon(&hooks))
    };
    let mut records = install::load_records(&installs, guard::RECORDS);
    if undo {
        let (mine, rest): (Vec<_>, Vec<_>) = records.into_iter().partition(|r| in_repo(r));
        let r = install::uninstall(&mine);
        let kept: Vec<_> = mine
            .into_iter()
            .filter(|h| {
                r.kept.iter().any(|k| {
                    k.path == h.path
                        && k.why != "already gone"
                        && k.why != "its block isn't there any more"
                })
            })
            .collect();
        let mut left = rest;
        left.extend(kept);
        if let Err(e) = install::save_records(&installs, guard::RECORDS, &left) {
            return (1, format!("sy setup git: the records: {e}"));
        }
        if json {
            return (0, serde_json::to_string_pretty(&r).unwrap_or_default());
        }
        let mut out = vec![];
        for (label, list) in [
            ("put back exactly as it was", &r.restored),
            (
                "only Synapse's block taken out; later changes kept",
                &r.unblocked,
            ),
            ("removed (Synapse made it)", &r.deleted),
        ] {
            out.extend(list.iter().map(|p| format!("  {p}: {label}")));
        }
        out.extend(
            r.kept
                .iter()
                .map(|k| format!("  {}: left as it is ({})", k.path, k.why)),
        );
        if out.is_empty() {
            out.push("Synapse hasn't placed the commit guard here.".to_owned());
        } else {
            out.insert(0, "The commit guard:".to_owned());
        }
        return (0, out.join("\n"));
    }
    let sy = this_program();
    let store =
        flag(args, "--store").map(|s| std::path::absolute(s).unwrap_or_else(|_| PathBuf::from(s)));
    let plan = match guard::plan(&repo, &sy, store.as_deref()) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy setup git: {e}")),
    };
    if json && !apply {
        let v = serde_json::json!({ "writes": plan.writes, "skipped": plan.skipped });
        return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let mut out = vec!["The commit guard: a commit that touches a file paused for its session is stopped, and so is one with an out-of-date lease trailer.".to_owned()];
    for w in &plan.writes {
        out.push(format!(
            "  {} (a marked block after its first line):\n      {}",
            w.path,
            w.shown.trim_end().replace('\n', "\n      ")
        ));
    }
    out.extend(
        plan.skipped
            .iter()
            .map(|k| format!("  {}: {}", k.path, k.why)),
    );
    if plan.writes.is_empty() {
        return (0, out.join("\n"));
    }
    if !apply {
        out.push(format!(
            "Nothing was written. To place it: sy setup git {} --apply",
            shell_word(&repo.display().to_string())
        ));
        return (0, out.join("\n"));
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    match install::apply(&plan, &installs.join("backups"), &now) {
        Ok(made) => {
            for mut m in made {
                if let Some(earlier) = records.iter().find(|r| r.path == m.path) {
                    m.backup = earlier.backup.clone();
                }
                records.retain(|r| r.path != m.path);
                records.push(m);
            }
            if let Err(e) = install::save_records(&installs, guard::RECORDS, &records) {
                return (
                    1,
                    format!("sy setup git: written, but the records weren't saved: {e}"),
                );
            }
            out.insert(0, "Written, each file backed up:".to_owned());
            out.push(format!(
                "To undo: sy setup git {} --uninstall",
                shell_word(&repo.display().to_string())
            ));
            (0, out.join("\n"))
        }
        Err(e) => (1, format!("sy setup git: stopped: {e}")),
    }
}

/// `sy setup <surface> <workspace> [--apply | --uninstall] [--installs <dir>] [--json]` (Stage L
/// item L5.2, plan 18 §6.2): wires one agent app to Synapse. The plan comes first and writes
/// nothing: the app's hooks (each session runs `sy prime` at start), the Surface installer's rules
/// block, and the state of its MCP entry and the workspace's contract section. Only a person
/// applies or undoes it; an agent's shell is refused, as for the MCP entries.
fn setup_surface(surface: &str, args: &[String]) -> (u8, String) {
    use sy_surface::{connect, install};
    let usage = format!(
        "sy setup {surface}: <workspace> [--apply | --uninstall] [--installs <dir>] [--json]"
    );
    let pos = positionals(args, &["--installs"]);
    let Some(root) = pos.first() else {
        return (2, usage);
    };
    let root = std::path::absolute(root).unwrap_or_else(|_| PathBuf::from(root));
    let json = args.iter().any(|a| a == "--json");
    let apply = args.iter().any(|a| a == "--apply");
    let undo = args.iter().any(|a| a == "--uninstall");
    let catalog = match sy_surface::catalog() {
        Ok(c) => c,
        Err(e) => return (1, format!("sy setup: {e}")),
    };
    let Some(app) = catalog.surfaces.iter().find(|s| s.id == surface) else {
        return (
            2,
            format!(
                "sy setup: no app {surface} in the catalog, and no command of that name. Run 'sy surfaces' for the apps here, or 'sy --help'."
            ),
        );
    };
    let Some(installs) = flag(args, "--installs")
        .map(PathBuf::from)
        .or_else(|| sy_access::uninstall::Where::here().map(|w| w.installs()))
    else {
        return (2, "sy setup: no data folder".to_owned());
    };
    if (apply || undo)
        && let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok())
    {
        return (
            1,
            format!(
                "sy setup: {sign} is set, so this looks like an agent's shell. Only a person wires an app's hooks; run it in your own terminal."
            ),
        );
    }
    let mut records = install::load_records(&installs, surface);
    if undo {
        let (hooks, rest): (Vec<_>, Vec<_>) = records
            .into_iter()
            .partition(|r| r.content.iter().any(|c| c == "hooks"));
        let r = install::uninstall(&hooks);
        // A record whose entries weren't taken out stays, so a later uninstall can try again.
        let kept: Vec<_> = hooks
            .into_iter()
            .filter(|h| {
                r.kept.iter().any(|k| {
                    k.path == h.path
                        && k.why != "already gone"
                        && k.why != "its entries aren't there any more"
                })
            })
            .collect();
        let mut left = rest;
        left.extend(kept);
        if let Err(e) = install::save_records(&installs, surface, &left) {
            return (1, format!("sy setup: the records: {e}"));
        }
        if json {
            return (0, serde_json::to_string_pretty(&r).unwrap_or_default());
        }
        let mut out = vec![];
        for (label, list) in [
            ("put back exactly as it was", &r.restored),
            (
                "only Synapse's hooks taken out; the app's later changes kept",
                &r.unblocked,
            ),
            ("removed (Synapse made it)", &r.deleted),
        ] {
            for p in list {
                out.push(format!("  {p}: {label}"));
            }
        }
        for k in &r.kept {
            out.push(format!("  {}: left as it is ({})", k.path, k.why));
        }
        if out.is_empty() {
            out.push(format!("{}: Synapse hasn't placed any hooks.", app.label));
        } else {
            out.insert(0, format!("{}: Synapse's hooks", app.label));
            out.push(
                "The rules block stays; Disconnect in Settings, or `sy uninstall`, takes it out."
                    .to_owned(),
            );
        }
        return (0, out.join("\n"));
    }
    let sy = this_program();
    let env = sy_surface::Env::here(false);
    let s = match connect::plan(&catalog, surface, &env, &root, &sy, &records) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy setup: {e}")),
    };
    // The MCP entry (sy-health) is the gateway installer's: say whether it's in place.
    let ws = root.display().to_string();
    let mcp = sy_access::daemon::data_dir()
        .map(|a| sy_access::surfaces::load_records(&a))
        .unwrap_or_default()
        .iter()
        .any(|r| {
            r.apps.iter().any(|a| a == surface)
                && r.entries.get("sy-health").is_some_and(|e| {
                    e["args"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x == ws.as_str()))
                })
        });
    let contract = std::fs::read_to_string(root.join(sy_surface::contract::CONTRACT_FILE))
        .ok()
        .and_then(|t| sy_surface::contract::inspect(&t).ok())
        .map(|(f, _)| match f {
            sy_surface::contract::Found::InPlace { .. } => "in place",
            sy_surface::contract::Found::HandEdited { .. } => "edited by hand",
            sy_surface::contract::Found::Missing => "missing",
        })
        .unwrap_or("missing");
    let prime = format!("sy prime {surface} {}", shell_word(&ws));
    if json && !apply {
        let v = serde_json::json!({
            "surface": surface, "label": app.label, "connector": s.connector,
            "enforced": s.enforced, "verified": s.verified, "events": s.events,
            "writes": s.plan.writes, "skipped": s.plan.skipped,
            "mcp": if mcp { "in place" } else { "missing" }, "contract": contract,
            "prime": prime,
        });
        return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let mut out = vec![format!(
        "{}: {}.",
        app.label,
        match (s.connector, s.enforced) {
            (true, true) => "enforced: its hooks register each session and can pause a write",
            (true, false) =>
                "advised: its hooks register each session; a collision is a warning, and the commit check is the hard stop",
            (false, _) => "advised: no hooks; the agent runs `sy prime` when its rules say so",
        }
    )];
    for w in &s.plan.writes {
        out.push(format!(
            "  {} ({}): {}",
            w.path,
            if w.mode == "merged-entry" {
                "Synapse's hooks merged in"
            } else {
                "a marked block at the end"
            },
            w.shown.trim_end().replace('\n', "\n      ")
        ));
    }
    for k in &s.plan.skipped {
        out.push(format!("  {}: {}", k.path, k.why));
    }
    if s.connector && !s.verified {
        out.push(
            "  This app's hook format follows its vendor's docs and hasn't been checked on a device yet.".to_owned(),
        );
    }
    out.push(format!(
        "  MCP entry sy-health: {}",
        if mcp {
            "in place".to_owned()
        } else {
            format!(
                "missing; run in your own terminal: sy access surfaces --workspace {} --apply",
                shell_word(&ws)
            )
        }
    ));
    out.push(format!(
        "  Contract section in {}: {contract}{}",
        sy_surface::contract::CONTRACT_FILE,
        if contract == "in place" {
            String::new()
        } else {
            format!("; `sy contract plan {}` proposes it", shell_word(&ws))
        }
    ));
    out.push(format!("  Session start runs: {prime}"));
    if s.plan.writes.is_empty() {
        return (0, out.join("\n"));
    }
    if !apply {
        out.push(format!(
            "Nothing was written. To make these changes: sy setup {surface} {} --apply",
            shell_word(&ws)
        ));
        return (0, out.join("\n"));
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    match install::apply(&s.plan, &installs.join("backups"), &now) {
        Ok(made) => {
            for mut m in made {
                // The first backup is the file as it was before Synapse ever wrote it.
                if let Some(earlier) = records.iter().find(|r| r.path == m.path) {
                    m.backup = earlier.backup.clone();
                }
                records.retain(|r| r.path != m.path);
                records.push(m);
            }
            if let Err(e) = install::save_records(&installs, surface, &records) {
                return (
                    1,
                    format!("sy setup: written, but the records weren't saved: {e}"),
                );
            }
            out.insert(0, "Written, each file backed up:".to_owned());
            out.push(format!(
                "Restart {} to load its hooks. To undo: sy setup {surface} {} --uninstall",
                app.label,
                shell_word(&ws)
            ));
            (0, out.join("\n"))
        }
        Err(e) => (1, format!("sy setup: stopped: {e}")),
    }
}

/// `sy prime <surface> <workspace> [--hook] [--session <id>] [--project <name>] [--records <dir>]
/// [--today <date>] [--store <dir>] [--dir <folder>]` (Stage L item L5.2, plan 18 §3.3 and §6.2):
/// what a session hears at start. It registers the session with the hub, prints the notice block
/// for its project and app, and marks those notices seen in the hub. With `--hook` it reads the
/// app's hook input on stdin and answers in the app's terms. It always exits 0 (LS11): a hub or
/// records that can't be read leave a short line, never a stopped session.
fn prime(args: &[String]) -> (u8, String) {
    use sy_surface::connect::{self, Event};
    use sy_surface::contract as c;
    const VALUED: [&str; 6] = [
        "--session",
        "--project",
        "--records",
        "--today",
        "--store",
        "--dir",
    ];
    let pos = positionals(args, &VALUED);
    let (Some(surface), Some(root)) = (pos.first().copied(), pos.get(1).copied()) else {
        return (
            2,
            "sy prime: <surface> <workspace> [--hook] [--session <id>] [--project <name>]. Run 'sy --help'.".to_owned(),
        );
    };
    let root = std::path::absolute(root).unwrap_or_else(|_| PathBuf::from(root));
    let hook = args.iter().any(|a| a == "--hook");
    let input: serde_json::Value = if hook {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut s);
        serde_json::from_str(&s).unwrap_or_default()
    } else {
        serde_json::Value::Null
    };
    let d = connect::dialect(surface);
    let wanted = flag(args, "--session")
        .map(str::to_owned)
        .or_else(|| d.and_then(|d| d.session_id(&input)));
    let store = flag(args, "--store")
        .map(PathBuf::from)
        .or_else(sy_session::registry::Store::default_dir)
        .map(sy_session::registry::Store::at);
    let mut begin = match d {
        Some(d) => hook_begin(d, &input, wanted.clone(), Some(&root)),
        None => sy_session::registry::Begin {
            id: wanted.clone(),
            surface: surface.to_owned(),
            agent: surface.to_owned(),
            ..sy_session::registry::Begin::default()
        },
    };
    if let Some(dir) = flag(args, "--dir") {
        begin.dir = PathBuf::from(dir);
    }
    let dir = begin.dir.clone();
    let mut lines = vec![];
    // 1. The hub: advisory (D239). If it can't be reached, the session goes on without it.
    let session = match store
        .as_ref()
        .map(|s| (s, sy_session::registry::begin(s, &begin)))
    {
        Some((s, Ok(sess))) => {
            lines.push(hub_note(s, &sess));
            Some(sess.id)
        }
        Some((_, Err(e))) => {
            lines.push(format!(
                "Synapse: this session isn't registered with the hub ({e}); work goes on."
            ));
            wanted
        }
        None => {
            lines.push("Synapse: no hub on this system; work goes on.".to_owned());
            wanted
        }
    };
    // 2. The notice block for this session's project and app, without the ones already seen.
    let project = flag(args, "--project").map(str::to_owned).or_else(|| {
        sy_session::home::project_of(&root, &dir)
            .and_then(|b| b.project.rsplit('/').nth(1).map(str::to_owned))
    });
    let today = flag(args, "--today")
        .map(str::to_owned)
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    let records = flag(args, "--records")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(sy_model::notice::RECORDS));
    match c::load(&records) {
        Err(e) => lines.push(format!("Synapse: the notices can't be read ({e}).")),
        Ok((rules, mut notices)) => {
            let marks = store
                .as_ref()
                .and_then(|s| sy_session::seen::marks(s).ok())
                .unwrap_or_default();
            for n in &mut notices {
                if let Some(m) = marks.get(&n.id) {
                    n.seen_by.extend(m.iter().map(|m| sy_model::notice::Seen {
                        session: m.session.clone(),
                        surface: m.surface.clone(),
                        at: m.at.clone(),
                    }));
                }
            }
            match c::session_start(&rules, &notices, project.as_deref(), Some(surface), &today) {
                Err(e) => lines.push(format!(
                    "Synapse: the session start is over its limits ({e})."
                )),
                Ok(start) => {
                    if let Some(block) = start.notices {
                        lines.push(block.trim_end().to_owned());
                        // 3. Seen: this session was shown them (a mark that can't be saved means
                        // they show again; nothing stops).
                        if let (Some(s), Some(id)) = (store.as_ref(), session.as_deref()) {
                            let at = chrono::Utc::now()
                                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
                            let _ = sy_session::seen::mark(s, &start.shown, id, Some(surface), &at);
                        }
                    }
                }
            }
        }
    }
    let text = lines.join("\n");
    match (hook, d) {
        (true, Some(d)) => (0, d.output(Event::Start, &text)),
        _ => (0, text),
    }
}

/// `sy access show|resolve` (D146): read-only. A resolution prints to stdout whatever its verdict,
/// so an agent reads the reason beside the exit code.
/// `sy work list|next|add|view <workspace> <baton> …` (plan 13, W2): a project's work list, from
/// its checklist or, with `--github`, the repository's open issues. Adding an item and updating the
/// baton's next-items view are proposals, saved for review like `sy propose`, never written here.
fn work(args: &[String]) -> (u8, String) {
    use sy_session::work as w;
    const VALUED: [&str; 9] = [
        "--github",
        "--title",
        "--id",
        "--goal",
        "--needs",
        "--priority",
        "--ask",
        "--project",
        "--db",
    ];
    let pos = positionals(args, &VALUED);
    let json = args.iter().any(|a| a == "--json");
    let (Some(cmd), Some(root), Some(baton)) = (pos.first(), pos.get(1), pos.get(2)) else {
        return (2, "sy work: list|next|add|view <workspace> <baton> [--github owner/repo]. Run 'sy --help'.".to_owned());
    };
    let root = std::path::Path::new(root);
    let read_list = || -> Result<w::WorkList, String> {
        match flag(args, "--github") {
            Some(repo) => w::github(repo),
            None => {
                let rel = w::checklist_path(baton);
                let text = match std::fs::read_to_string(root.join(&rel)) {
                    Ok(t) => t,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                    Err(e) => return Err(format!("{rel}: {e}")),
                };
                Ok(w::parse(&text, &rel))
            }
        }
    };
    // save_and_show finds the workspace and its proposal store from the first argument.
    let store_args: Vec<String> = args[1..].to_vec();
    match *cmd {
        "list" | "next" => {
            let list = match read_list() {
                Ok(l) => l,
                Err(e) => return (2, format!("sy work {cmd}: {e}")),
            };
            if json {
                return (0, serde_json::to_string_pretty(&list).unwrap_or_default());
            }
            let mut out = vec![format!("Work list: {} ({})", list.from, list.source)];
            if list.items.is_empty() {
                out.push(if list.source == "github" {
                    "No open issues.".to_owned()
                } else {
                    "No items yet. 'sy work add' proposes the first.".to_owned()
                });
            }
            for i in list.items.iter().filter(|i| *cmd == "list" || i.next) {
                let mark = match i.status.as_str() {
                    "done" => "✓",
                    "dropped" => "–",
                    "waiting" => "…",
                    _ if i.next => "→",
                    _ => "·",
                };
                let mut facts = vec![i.status.clone()];
                if !i.blocked_by.is_empty() {
                    facts.push(format!("waits on {}", i.blocked_by.join(", ")));
                }
                if i.dependents > 0 {
                    facts.push(format!("{} wait on it", i.dependents));
                }
                if let Some(p) = &i.pr {
                    facts.push(format!("PR {p}"));
                }
                if let Some(a) = &i.ask {
                    facts.push(format!("asks {a}"));
                }
                out.push(format!(
                    "  {mark} {}{} — {}",
                    i.id.as_deref().map(|x| format!("{x} ")).unwrap_or_default(),
                    i.title,
                    facts.join(" · ")
                ));
            }
            for p in &list.problems {
                let g = match p.level.as_str() {
                    "error" => "✗",
                    "warning" => "!",
                    _ => "·",
                };
                out.push(format!("{g} {}: {}", p.level, p.what));
            }
            let code = u8::from(list.problems.iter().any(|p| p.level == "error"));
            (code, out.join("\n"))
        }
        "add" => {
            if flag(args, "--github").is_some() {
                return (2, "sy work add: GitHub items are added on GitHub; proposing them there comes later".to_owned());
            }
            let Some(title) = flag(args, "--title") else {
                return (
                    2,
                    "sy work add: --title \"<one line>\" is needed".to_owned(),
                );
            };
            let priority = match flag(args, "--priority").map(str::parse::<u32>) {
                None => None,
                Some(Ok(n)) => Some(n),
                Some(Err(_)) => {
                    return (2, "sy work add: --priority takes a whole number".to_owned());
                }
            };
            let new = w::NewItem {
                title: title.to_owned(),
                id: flag(args, "--id").map(str::to_owned),
                goal: flag(args, "--goal").map(str::to_owned),
                needs: flag(args, "--needs")
                    .map(|n| {
                        n.split(',')
                            .map(|x| x.trim().to_owned())
                            .filter(|x| !x.is_empty())
                            .collect()
                    })
                    .unwrap_or_default(),
                priority,
                ask: flag(args, "--ask").map(str::to_owned),
            };
            let project = project_name(root, baton, args);
            match w::propose_add(root, baton, &project, &new) {
                Ok((p, _)) => save_and_show("work add", &store_args, &p, json),
                Err(e) => (1, format!("sy work add: {e}")),
            }
        }
        "view" => {
            let list = match read_list() {
                Ok(l) => l,
                Err(e) => return (2, format!("sy work view: {e}")),
            };
            match w::propose_view(root, baton, &list) {
                Ok(Some(p)) => save_and_show("work view", &store_args, &p, json),
                Ok(None) => (0, "The next-items view is up to date.".to_owned()),
                Err(e) => (1, format!("sy work view: {e}")),
            }
        }
        _ => (
            2,
            "sy work: list, next, add or view. Run 'sy --help'.".to_owned(),
        ),
    }
}

/// The project's name for a new file: --project, else the baton's own title, else its folder.
fn project_name(root: &std::path::Path, baton: &str, args: &[String]) -> String {
    flag(args, "--project")
        .map(str::to_owned)
        .unwrap_or_else(|| {
            std::fs::read_to_string(root.join(baton))
                .ok()
                .and_then(|t| {
                    t.lines().find_map(|l| l.strip_prefix("# ")).map(|h| {
                        h.trim_start_matches("SESSION-STATE")
                            .trim_start_matches([' ', '—', '-'])
                            .trim()
                            .to_owned()
                    })
                })
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| baton.rsplit('/').nth(1).unwrap_or("Project").to_owned())
        })
}

/// A commit's tracked files, exported as a plain folder (no `.git`), as Import's snapshot does.
fn export_commit(repo: &std::path::Path, rev: &str, dest: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let archive = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["archive", "--format=tar", rev])
        .output()
        .map_err(|e| format!("git archive: {e}"))?;
    if !archive.status.success() {
        return Err(format!(
            "git archive {rev}: {}",
            String::from_utf8_lossy(&archive.stderr).trim()
        ));
    }
    let mut tar = std::process::Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(dest)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("tar: {e}"))?;
    if let Some(mut stdin) = tar.stdin.take() {
        use std::io::Write;
        stdin
            .write_all(&archive.stdout)
            .map_err(|e| format!("tar: {e}"))?;
    }
    let status = tar.wait().map_err(|e| format!("tar: {e}"))?;
    if !status.success() {
        return Err("tar couldn't unpack the export".into());
    }
    Ok(())
}

/// `sy changes replay start|score` (plan 16 step 6a): task replay before the agent bridge.
fn changes_replay(args: &[String]) -> (u8, String) {
    use sy_harness::changes as c;
    use sy_harness::replay as r;
    let pos = positionals(
        args,
        &[
            "--change",
            "--tasks",
            "--out",
            "--memory-plugins",
            "--owner",
            "--db",
        ],
    );
    let json = args.iter().any(|a| a == "--json");
    let usage = "sy changes replay start <workspace> --change <id> --tasks <tasks.json> --out <folder>\nsy changes replay score <workspace> --out <folder> --owner <name>";
    let (Some(which), Some(root_s), Some(out_s)) =
        (pos.first().copied(), pos.get(1), flag(args, "--out"))
    else {
        return (2, usage.to_owned());
    };
    let root = std::path::Path::new(root_s);
    let out = std::path::absolute(out_s).unwrap_or_else(|_| std::path::PathBuf::from(out_s));
    let rows = c::load(root);
    match which {
        "start" => {
            let (Some(id), Some(tasks_s)) = (flag(args, "--change"), flag(args, "--tasks")) else {
                return (2, usage.to_owned());
            };
            let Some(change) = rows.iter().find(|row| {
                row.get("kind").and_then(|k| k.as_str()) == Some("change")
                    && row.get("id").and_then(|i| i.as_str()) == Some(id)
            }) else {
                return (
                    1,
                    format!("sy changes replay: no change {id} in the ledger"),
                );
            };
            let sha = change.get("ref").and_then(|v| v.as_str()).unwrap_or("");
            if sha.len() < 7 || !sha.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return (
                    1,
                    format!(
                        "sy changes replay: {id}'s ref is {sha:?}, not a commit; a replay compares a commit with its parent"
                    ),
                );
            }
            let tasks_path =
                std::path::absolute(tasks_s).unwrap_or_else(|_| std::path::PathBuf::from(tasks_s));
            let set = match std::fs::read_to_string(&tasks_path)
                .map_err(|e| e.to_string())
                .and_then(|t| r::TaskSet::parse(&t))
            {
                Ok(s) => s,
                Err(e) => return (1, format!("sy changes replay: {tasks_s}: {e}")),
            };
            if out.exists()
                && std::fs::read_dir(&out)
                    .map(|mut d| d.next().is_some())
                    .unwrap_or(true)
            {
                return (
                    1,
                    format!("sy changes replay: {} isn't empty", out.display()),
                );
            }
            let order = r::blind_order(id, &set.tasks);
            for (task, a_is_after) in &order {
                for (label, after) in [("A", *a_is_after), ("B", !*a_is_after)] {
                    let rev = if after {
                        sha.to_owned()
                    } else {
                        format!("{sha}^")
                    };
                    if let Err(e) = export_commit(root, &rev, &out.join(task).join(label)) {
                        return (1, format!("sy changes replay: {e}"));
                    }
                }
            }
            let memory: Vec<String> = flag(args, "--memory-plugins")
                .map(|m| m.split(',').map(|x| x.trim().to_owned()).collect())
                .unwrap_or_else(|| {
                    sy_harness::calibrate::DEFAULT_MEMORY_PLUGINS
                        .iter()
                        .map(|x| (*x).to_owned())
                        .collect()
                });
            let enabled = std::env::var_os("HOME")
                .map(|h| std::path::Path::new(&h).join(".claude/settings.json"))
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.get("enabledPlugins").and_then(|e| e.as_object()).cloned())
                .unwrap_or_default();
            let settings = r::isolation(&memory, &enabled, &out, &tasks_path);
            let key = serde_json::json!({"format": "replay-key/1", "change": id, "after": sha, "before": format!("{sha}^"), "order": order});
            let writes = [
                ("replay-settings.json", settings),
                ("key.json", key),
                ("grades.json", r::grades_template(id, &set)),
            ];
            for (name, v) in writes {
                if let Err(e) = std::fs::write(
                    out.join(name),
                    serde_json::to_string_pretty(&v).expect("serializes"),
                ) {
                    return (1, format!("sy changes replay: {e}"));
                }
            }
            let settings_file = out.join("replay-settings.json");
            let mut text = format!(
                "Replay of {id}: {} task(s), each in two copies, A and B, one before the change and one after, in an order only key.json knows.\nRun each command in a fresh terminal. Then have someone other than the change's author fill in {} without opening key.json, and run sy changes replay score.\n",
                set.tasks.len(),
                out.join("grades.json").display()
            );
            for t in &set.tasks {
                for label in ["A", "B"] {
                    text.push_str(&format!(
                        "\n{}/{label}:\n  cd {} && claude --settings {} \"{}\"\n",
                        t.id,
                        out.join(&t.id).join(label).display(),
                        settings_file.display(),
                        r::prompt(t).replace('"', "\\\"")
                    ));
                }
            }
            (0, text)
        }
        "score" => {
            let Some(owner) = flag(args, "--owner") else {
                return (2, usage.to_owned());
            };
            let read = |name: &str| -> Result<serde_json::Value, String> {
                std::fs::read_to_string(out.join(name))
                    .map_err(|e| format!("{name}: {e}"))
                    .and_then(|t| serde_json::from_str(&t).map_err(|e| format!("{name}: {e}")))
            };
            let (key, grades) = match (read("key.json"), read("grades.json")) {
                (Ok(k), Ok(g)) => (k, g),
                (Err(e), _) | (_, Err(e)) => return (1, format!("sy changes replay: {e}")),
            };
            let id = key
                .get("change")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_owned();
            let order: Vec<(String, bool)> =
                serde_json::from_value(key.get("order").cloned().unwrap_or_default())
                    .unwrap_or_default();
            let author = rows
                .iter()
                .find(|row| {
                    row.get("kind").and_then(|k| k.as_str()) == Some("change")
                        && row.get("id").and_then(|i| i.as_str()) == Some(id.as_str())
                })
                .and_then(|row| row.get("surface").and_then(|s| s.as_str()))
                .unwrap_or("")
                .to_owned();
            if author.is_empty() {
                return (
                    1,
                    format!("sy changes replay: no change {id} in the ledger"),
                );
            }
            let scored = match r::score(&grades, &order, &author, owner) {
                Ok(s) => s,
                Err(e) => return (1, format!("sy changes replay: {e}")),
            };
            let now = chrono::Utc::now();
            let row = serde_json::json!({"kind": "verdict", "id": id, "ts": c::stamp(now), "verdict": scored.verdict,
                "evidence": scored.evidence, "by": scored.by, "surface": "sy", "family": "sy", "device": "replay"});
            let before = std::fs::read(root.join(c::LEDGER)).unwrap_or_default();
            let after = c::appended(&String::from_utf8_lossy(&before), &[row]);
            let p = sy_write::Proposal {
                title: format!("Record {id}'s task replay verdict in {}", c::LEDGER),
                why: format!("Task replay (plan 16 step 6a): {}", scored.evidence),
                changes: vec![sy_write::Change::new(c::LEDGER, before, after.into_bytes())],
            };
            let mut store_args = vec![root_s.to_string()];
            if let Some(db) = flag(args, "--db") {
                store_args.extend(["--db".to_owned(), db.to_owned()]);
            }
            let shown = save_and_show("changes replay score", &store_args, &p, json);
            if json {
                return shown;
            }
            (
                shown.0,
                format!("{}: {}\n{}", scored.verdict, scored.evidence, shown.1),
            )
        }
        _ => (2, usage.to_owned()),
    }
}

/// `sy changes`: the change ledger (plan 16 step 3b).
fn changes(args: &[String]) -> (u8, String) {
    use sy_harness::changes as c;
    if args.first().map(String::as_str) == Some("replay") {
        return changes_replay(&args[1..]);
    }
    let pos = positionals(args, &["--id", "--db"]);
    let json = args.iter().any(|a| a == "--json");
    let Some(root_s) = pos.get(1) else {
        return (
            2,
            "sy changes list|due|check|propose|floor|stats <workspace>".to_owned(),
        );
    };
    let root = std::path::Path::new(root_s);
    if !root.is_dir() {
        return (2, format!("sy changes: can't find the folder {root_s}"));
    }
    let routes = std::env::var_os("HOME")
        .map(|h| c::read_routes(&c::route_log_dir(std::path::Path::new(&h))))
        .unwrap_or_default();
    let now = chrono::Utc::now();
    let rows = c::load(root);
    let states = c::state(&rows, &routes);
    let device = "unknown";
    match pos.first().copied() {
        Some("floor") => (0, c::floor(root).to_string()),
        Some("stats") => {
            let s = c::stats(&rows);
            if json {
                return (0, serde_json::to_string(&s).unwrap_or_default());
            }
            let pct =
                |v: Option<f64>| v.map_or("none yet".to_owned(), |x| format!("{:.0}%", x * 100.0));
            (
                0,
                format!(
                    "{} change(s), {} closed: {} hold, {} regressed, {} dead; {} on probation.\nMetric 22, change yield: {}.\nMetric 23, dead-rule share: {}.",
                    s.changes,
                    s.closed,
                    s.holds,
                    s.regressed,
                    s.dead,
                    s.probation,
                    pct(s.change_yield),
                    pct(s.dead_share)
                ),
            )
        }
        Some("list") | Some("due") => {
            let due_only = pos.first() == Some(&"due");
            let shown: Vec<&c::State> = states
                .iter()
                .filter(|s| !due_only || c::is_due(s, now))
                .collect();
            if json {
                let v: Vec<serde_json::Value> = shown
                    .iter()
                    .map(|s| {
                        serde_json::json!({"id": s.id(), "closed": s.closed, "due_at": c::stamp(s.due_at),
                            "due": c::is_due(s, now), "test": s.change.get("test").and_then(|t| t.get("type"))})
                    })
                    .collect();
                return (0, serde_json::Value::Array(v).to_string());
            }
            if shown.is_empty() {
                return (
                    0,
                    if due_only {
                        "Nothing is due."
                    } else {
                        "The ledger is empty."
                    }
                    .to_owned(),
                );
            }
            let lines: Vec<String> = shown
                .iter()
                .map(|s| {
                    let last = s
                        .verdicts
                        .last()
                        .and_then(|v| v.get("verdict"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("open");
                    format!(
                        "{:<32} {:<10} due {}",
                        s.id(),
                        last,
                        &c::stamp(s.due_at)[..10]
                    )
                })
                .collect();
            (0, lines.join("\n"))
        }
        Some("check") => {
            let picked: Vec<&c::State> = match flag(args, "--id") {
                Some(id) => states.iter().filter(|s| s.id() == id).collect(),
                None => states.iter().filter(|s| c::is_due(s, now)).collect(),
            };
            if picked.is_empty() {
                return (
                    0,
                    if json {
                        "[]".to_owned()
                    } else {
                        "Nothing to check.".to_owned()
                    },
                );
            }
            let outs: Vec<c::Outcome> = picked.iter().map(|s| c::evaluate(s, root)).collect();
            if args.iter().any(|a| a == "--write") {
                let path = root.join(c::LEDGER);
                let before = std::fs::read_to_string(&path).unwrap_or_default();
                let vrows: Vec<serde_json::Value> = outs
                    .iter()
                    .map(|o| c::verdict_row(o, now, device))
                    .collect();
                if let Err(e) = std::fs::write(&path, c::appended(&before, &vrows)) {
                    return (1, format!("sy changes check: {e}"));
                }
            }
            let regressed = outs.iter().any(|o| o.verdict == "regressed");
            if json {
                let v: Vec<serde_json::Value> = outs
                    .iter()
                    .map(|o| serde_json::json!({"id": o.id, "verdict": o.verdict, "evidence": o.evidence, "needs_owner": o.needs_owner}))
                    .collect();
                return (u8::from(regressed), serde_json::Value::Array(v).to_string());
            }
            let mut lines: Vec<String> = outs
                .iter()
                .map(|o| {
                    format!(
                        "{:<10} {}: {}{}",
                        o.verdict,
                        o.id,
                        o.evidence,
                        if o.needs_owner {
                            "  → for the owner"
                        } else {
                            ""
                        }
                    )
                })
                .collect();
            if root.join(c::OWN_TOOL).is_file() {
                lines.push(format!("This workspace has its own evaluator ({}); its verdicts are the ones its session end records.", c::OWN_TOOL));
            }
            (u8::from(regressed), lines.join("\n"))
        }
        Some("propose") => match c::propose(root, &routes, now, device) {
            Some((p, _)) => save_and_show("changes propose", &args[1..], &p, json),
            None => (
                0,
                if root.join(c::OWN_TOOL).is_file() {
                    format!(
                        "This workspace evaluates its own ledger ({}); nothing to propose.",
                        c::OWN_TOOL
                    )
                } else {
                    "Nothing is due.".to_owned()
                },
            ),
        },
        _ => (
            2,
            "sy changes list|due|check|propose|floor|stats <workspace>".to_owned(),
        ),
    }
}

/// `sy asks list|check|add|answer|drop|view|copy|sync <workspace> <baton> …` (plan 14, A0–A3): a
/// project's open questions, kept in `asks.md` beside its baton, and their GitHub copies. Every
/// change to the file is a proposal, saved for review.
/// `sy calibrate status|due|start|score …` (plan 15, D158–D160): calibration rounds against the
/// owner's sealed notes.
///
/// - `status <workspace> [--tool vqa] [--cadence monthly] [--json]`: the last rounds and whether
///   one is due.
/// - `due <workspace> <baton> --tool vqa --who <name> [--cadence monthly]`: when a round is due,
///   files an ask in that project's asks (plan 14), as a proposal to review.
/// - `start --tool vqa --request "<the review request>" --surfaces "a|b" --round <label> --out
///   <folder> [--memory-plugins claude-mem]`: writes the isolation settings (D159) and prints one
///   prompt per surface with the command that starts its session.
/// - `score <workspace> <comparison.json> [--record] [--json]`: checks and counts a comparison
///   (D160); `--record` keeps the counts, never the notes. Seal the comparison itself beside the
///   notes (`plant.py seal-file`).
fn calibrate(args: &[String]) -> (u8, String) {
    use sy_harness::calibrate as c;
    let pos = positionals(
        args,
        &[
            "--tool",
            "--cadence",
            "--who",
            "--request",
            "--surfaces",
            "--round",
            "--out",
            "--memory-plugins",
            "--runs",
            "--dialect",
            "--project",
        ],
    );
    let json = args.iter().any(|a| a == "--json");
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let tool = flag(args, "--tool").unwrap_or("vqa");
    let cadence = flag(args, "--cadence").unwrap_or(c::DEFAULT_CADENCE);
    if !c::CADENCES.contains(&cadence) {
        return (
            2,
            format!(
                "sy calibrate: --cadence is one of {}",
                c::CADENCES.join(", ")
            ),
        );
    }
    match pos.first().copied() {
        Some("status") => {
            let Some(root) = pos.get(1) else {
                return (2, "sy calibrate status <workspace>".to_owned());
            };
            let runs = match harness_runs_dir("calibrate", std::path::Path::new(root), args) {
                Ok(r) => r,
                Err(e) => return e,
            };
            let rounds: Vec<_> = c::history(&runs.dir)
                .into_iter()
                .filter(|s| s.tool == tool)
                .collect();
            let last = rounds.last().map(|s| s.date.clone());
            let due = c::due(cadence, last.as_deref(), &today);
            if json {
                return (
                    0,
                    serde_json::json!({"tool": tool, "cadence": cadence, "due": due, "rounds": rounds})
                        .to_string(),
                );
            }
            let mut out = format!(
                "{tool}: calibration {cadence}; {}\n",
                match (&last, due) {
                    (None, true) => "no round yet, one is due".to_owned(),
                    (Some(d), true) => format!("last round {d}, one is due"),
                    (Some(d), false) => format!("last round {d}"),
                    (None, false) => "off".to_owned(),
                }
            );
            for r in &rounds {
                out.push_str(&format!("  {}  {}\n", r.date, r.line));
            }
            (0, out)
        }
        Some("due") => {
            let (Some(root_s), Some(baton)) = (pos.get(1), pos.get(2)) else {
                return (
                    2,
                    "sy calibrate due <workspace> <baton> --who <name>".to_owned(),
                );
            };
            let Some(who) = flag(args, "--who") else {
                return (
                    2,
                    "sy calibrate due: --who, the person who answers, is needed".to_owned(),
                );
            };
            let root = std::path::Path::new(root_s);
            let runs = match harness_runs_dir("calibrate", root, args) {
                Ok(r) => r,
                Err(e) => return e,
            };
            let last = c::last_round(&runs.dir, tool);
            if !c::due(cadence, last.as_deref(), &today) {
                return (
                    0,
                    format!(
                        "{tool}: no calibration round due ({cadence}; last {})",
                        last.unwrap_or_else(|| "none".to_owned())
                    ),
                );
            }
            let new = sy_session::asks::NewAsk {
                question: format!(
                    "Calibration round for {tool} is due: write your notes on the surfaces first, then start the round"
                ),
                id: Some(format!("a-calibrate-{tool}-{}", &today[..7])),
                kind: "do".to_owned(),
                who: who.to_owned(),
                from: Some("sy calibrate due".to_owned()),
                blocks: Vec::new(),
                refs: Vec::new(),
                options: Vec::new(),
                rec: None,
            };
            let project = project_name(root, baton, args);
            match sy_session::asks::propose_add(root, baton, &project, &new, &today) {
                Ok((p, _)) => save_and_show("calibrate due", &args[1..], &p, json),
                Err(e) => (1, format!("sy calibrate due: {e}")),
            }
        }
        Some("start") => {
            let (Some(request), Some(surfaces), Some(round), Some(out)) = (
                flag(args, "--request"),
                flag(args, "--surfaces"),
                flag(args, "--round"),
                flag(args, "--out"),
            ) else {
                return (
                    2,
                    "sy calibrate start --request \"<request>\" --surfaces \"a|b\" --round <label> --out <folder>".to_owned(),
                );
            };
            let surfaces: Vec<String> = surfaces
                .split('|')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect();
            let memory: Vec<String> = flag(args, "--memory-plugins")
                .map(|m| m.split(',').map(|x| x.trim().to_owned()).collect())
                .unwrap_or_else(|| {
                    c::DEFAULT_MEMORY_PLUGINS
                        .iter()
                        .map(|x| (*x).to_owned())
                        .collect()
                });
            // The user's own plugin ids, so each memory plugin is switched off by its full name.
            let enabled = std::env::var_os("HOME")
                .map(|h| std::path::Path::new(&h).join(".claude/settings.json"))
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.get("enabledPlugins").and_then(|e| e.as_object()).cloned())
                .unwrap_or_default();
            let settings = c::isolation(&memory, &enabled);
            let out = std::path::Path::new(out);
            if let Err(e) = std::fs::create_dir_all(out) {
                return (1, format!("sy calibrate start: {e}"));
            }
            let file = out.join("calibration-settings.json");
            if let Err(e) = std::fs::write(
                &file,
                serde_json::to_string_pretty(&settings).expect("serializes"),
            ) {
                return (1, format!("sy calibrate start: {e}"));
            }
            let file = std::path::absolute(&file).unwrap_or(file);
            let mut text = format!(
                "Isolation settings: {}\nStart each session in a fresh terminal with its prompt; write your notes first.\n",
                file.display()
            );
            for (surface, prompt) in c::prompts(request, &surfaces, round) {
                text.push_str(&format!(
                    "\n{surface}:\n  claude --settings {} \"{}\"\n",
                    file.display(),
                    prompt.replace('"', "\\\"")
                ));
            }
            (0, text)
        }
        Some("score") => {
            let (Some(root), Some(file)) = (pos.get(1), pos.get(2)) else {
                return (
                    2,
                    "sy calibrate score <workspace> <comparison.json> [--record]".to_owned(),
                );
            };
            let comparison: c::Comparison = match std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
            {
                Ok(v) => v,
                Err(e) => return (1, format!("sy calibrate score: {file}: {e}")),
            };
            let summary = match c::score(&comparison) {
                Ok(s) => s,
                Err(p) => return (1, format!("sy calibrate score: {}", p.join("; "))),
            };
            if args.iter().any(|a| a == "--record") {
                let runs = match harness_runs_dir("calibrate", std::path::Path::new(root), args) {
                    Ok(r) => r,
                    Err(e) => return e,
                };
                if let Err(e) = c::record(&runs.dir, &summary) {
                    return (1, format!("sy calibrate score: {e}"));
                }
            }
            if json {
                return (
                    0,
                    serde_json::to_string_pretty(&summary).expect("serializes"),
                );
            }
            (
                0,
                format!("{} {}: {}", summary.tool, summary.date, summary.line),
            )
        }
        _ => (
            2,
            "usage: sy calibrate status|due|start|score …; run 'sy --help'".to_owned(),
        ),
    }
}

fn asks(args: &[String]) -> (u8, String) {
    use sy_session::asks as a;
    const VALUED: [&str; 13] = [
        "--question",
        "--refs",
        "--kind",
        "--who",
        "--id",
        "--from",
        "--blocks",
        "--options",
        "--rec",
        "--answer",
        "--by",
        "--via",
        "--reason",
    ];
    let pos = positionals(args, &[&VALUED[..], &["--project", "--db"]].concat());
    let json = args.iter().any(|x| x == "--json");
    let (Some(cmd), Some(root_s), Some(baton)) = (pos.first(), pos.get(1), pos.get(2)) else {
        return (
            2,
            "sy asks: list|check|add|answer|drop|view|copy|sync <workspace> <baton>. Run 'sy --help'."
                .to_owned(),
        );
    };
    let root = std::path::Path::new(root_s);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let store_args: Vec<String> = args[1..].to_vec();
    let need = |name: &str| -> Result<&str, (u8, String)> {
        flag(args, name).ok_or_else(|| (2, format!("sy asks {cmd}: {name} is needed")))
    };
    let split = |v: Option<&str>, sep: char| -> Vec<String> {
        v.map(|x| {
            x.split(sep)
                .map(|p| p.trim().to_owned())
                .filter(|p| !p.is_empty())
                .collect()
        })
        .unwrap_or_default()
    };
    match *cmd {
        "list" | "check" => {
            let text = match a::read(root, baton) {
                Ok(t) => t,
                Err(e) => return (2, format!("sy asks list: {e}")),
            };
            let rel = a::asks_path(baton);
            let mut list = a::parse(&text, &rel, &today);
            let more = a::check_all(&list, root, baton);
            list.problems.extend(more);
            if *cmd == "check" {
                if json {
                    return (
                        u8::from(!list.problems.is_empty()),
                        serde_json::to_string_pretty(&list.problems).unwrap_or_default(),
                    );
                }
                if list.problems.is_empty() {
                    return (0, format!("{rel}: no problems"));
                }
                let lines: Vec<String> = list
                    .problems
                    .iter()
                    .map(|p| format!("{}: {}", p.level, p.what))
                    .collect();
                return (1, lines.join("\n"));
            }
            if args.iter().any(|x| x == "--open") {
                list.asks.retain(a::Ask::open);
            }
            if json {
                return (0, serde_json::to_string_pretty(&list).unwrap_or_default());
            }
            let mut out = vec![format!("Asks: {rel}")];
            if list.asks.is_empty() {
                out.push("No asks. 'sy asks add' proposes the first.".to_owned());
            }
            for x in &list.asks {
                let mark = match x.status.as_str() {
                    "answered" | "done" => "✓",
                    "dropped" => "–",
                    _ => "?",
                };
                let mut facts = vec![x.kind.clone()];
                if let Some(w) = &x.who {
                    facts.push(format!("for {w}"));
                }
                match (x.open(), x.age_days) {
                    (true, Some(1)) => facts.push("open 1 day".to_owned()),
                    (true, Some(d)) => facts.push(format!("open {d} days")),
                    (false, _) => facts.push(x.status.clone()),
                    _ => {}
                }
                if !x.blocks.is_empty() {
                    facts.push(format!("blocks {}", x.blocks.join(", ")));
                }
                out.push(format!(
                    "  {mark} {}{} — {}",
                    x.id.as_deref().map(|i| format!("{i} ")).unwrap_or_default(),
                    x.question,
                    facts.join(" · ")
                ));
                if let Some(ans) = &x.answer {
                    out.push(format!(
                        "      \"{ans}\" — {}{}",
                        x.by.as_deref().unwrap_or("?"),
                        x.via
                            .as_deref()
                            .map(|v| format!(" via {v}"))
                            .unwrap_or_default()
                    ));
                } else if let Some(r) = &x.reason {
                    out.push(format!("      dropped: {r}"));
                } else if !x.options.is_empty() {
                    out.push(format!(
                        "      options: {}{}",
                        x.options.join(" | "),
                        x.rec
                            .as_deref()
                            .map(|r| format!(" · recommended: {r}"))
                            .unwrap_or_default()
                    ));
                }
            }
            for p in &list.problems {
                let g = match p.level.as_str() {
                    "error" => "✗",
                    "warning" => "!",
                    _ => "·",
                };
                out.push(format!("{g} {}: {}", p.level, p.what));
            }
            let code = u8::from(list.problems.iter().any(|p| p.level == "error"));
            (code, out.join("\n"))
        }
        "add" => {
            let (question, kind, who) = match (need("--question"), need("--kind"), need("--who")) {
                (Ok(q), Ok(k), Ok(w)) => (q, k, w),
                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
            };
            let new = a::NewAsk {
                question: question.to_owned(),
                id: flag(args, "--id").map(str::to_owned),
                kind: kind.to_owned(),
                who: who.to_owned(),
                from: flag(args, "--from").map(str::to_owned),
                blocks: split(flag(args, "--blocks"), ','),
                refs: split(flag(args, "--refs"), '|'),
                options: split(flag(args, "--options"), '|'),
                rec: flag(args, "--rec").map(str::to_owned),
            };
            let project = project_name(root, baton, args);
            match a::propose_add(root, baton, &project, &new, &today) {
                Ok((p, _)) => save_and_show("asks add", &store_args, &p, json),
                Err(e) => (1, format!("sy asks add: {e}")),
            }
        }
        "answer" | "drop" => {
            let Some(id) = pos.get(3) else {
                return (
                    2,
                    format!("sy asks {cmd}: name the ask's id after the baton"),
                );
            };
            let by = match need("--by") {
                Ok(b) => b,
                Err(e) => return e,
            };
            let proposal = if *cmd == "answer" {
                let words = match need("--answer") {
                    Ok(w) => w,
                    Err(e) => return e,
                };
                let ans = a::Answer {
                    words: words.to_owned(),
                    by: by.to_owned(),
                    via: flag(args, "--via").unwrap_or("cli").to_owned(),
                };
                a::propose_answer(root, baton, id, &ans, &today)
            } else {
                let reason = match need("--reason") {
                    Ok(r) => r,
                    Err(e) => return e,
                };
                a::propose_drop(root, baton, id, reason, by, &today)
            };
            match proposal {
                Ok(p) => save_and_show(&format!("asks {cmd}"), &store_args, &p, json),
                Err(e) => (1, format!("sy asks {cmd}: {e}")),
            }
        }
        "view" => match a::propose_view(root, baton, &today) {
            Ok(Some(p)) => save_and_show("asks view", &store_args, &p, json),
            Ok(None) => (0, "The open-asks view is up to date.".to_owned()),
            Err(e) => (1, format!("sy asks view: {e}")),
        },
        "copy" => {
            use sy_session::copies::{self, Record};
            let text = match a::read(root, baton) {
                Ok(t) => t,
                Err(e) => return (2, format!("sy asks copy: {e}")),
            };
            let rel = a::asks_path(baton);
            let list = a::parse(&text, &rel, &today);
            let (owner, name) = match copies::repo_of(&list) {
                Ok(r) => r,
                Err(e) => return (1, format!("sy asks copy: {e}")),
            };
            if args.iter().any(|x| x == "--dry-run") {
                let want = copies::wanting(&list);
                let mut out = vec![format!("Would copy to {owner}/{name} (nothing is called):")];
                for x in &want {
                    out.push(format!(
                        "  {} as {} — {}",
                        x.id.as_deref().unwrap_or("?"),
                        match copies::copy_kind(x) {
                            Some("issue") => "an issue",
                            _ => "a Q&A discussion",
                        },
                        x.question
                    ));
                }
                if want.is_empty() {
                    out.push(
                        "  nothing: every open decide, answer and do ask has its copy".to_owned(),
                    );
                }
                return (0, out.join("\n"));
            }
            let Some(rec_path) = Record::default_path() else {
                return (2, "sy asks copy: no data folder on this system".to_owned());
            };
            let mut record = Record::load(&rec_path);
            let mut gh = copies::gh_cli;
            let made = copies::propose_copies(root, baton, &today, &mut record, &mut gh);
            // Save what was made even if linking failed, so nothing is made twice.
            if let Err(e) = record.save(&rec_path) {
                return (
                    1,
                    format!("sy asks copy: made copies but couldn't record them: {e}"),
                );
            }
            match made {
                Ok((p, rep)) => {
                    let mut out: Vec<String> = rep
                        .made
                        .iter()
                        .map(|m| {
                            format!(
                                "{} {}: {}{}",
                                m.kind,
                                m.id,
                                m.url,
                                if m.recorded { " (made before)" } else { "" }
                            )
                        })
                        .collect();
                    out.extend(rep.notes.iter().map(|n| format!("! {n}")));
                    match p {
                        Some(p) => {
                            let (code, shown) = save_and_show("asks copy", &store_args, &p, json);
                            out.push(shown);
                            (code, out.join("\n"))
                        }
                        None => {
                            out.push("No copies to link.".to_owned());
                            (
                                u8::from(!rep.notes.is_empty() && rep.made.is_empty()),
                                out.join("\n"),
                            )
                        }
                    }
                }
                Err(e) => (1, format!("sy asks copy: {e}")),
            }
        }
        "sync" => {
            let mut gh = sy_session::copies::gh_cli;
            match sy_session::copies::propose_sync(root, baton, &today, &mut gh) {
                Ok((p, rep)) => {
                    let mut out: Vec<String> = rep
                        .found
                        .iter()
                        .map(|f| format!("{}: \"{}\" — {}, {}", f.id, f.words, f.by, f.url))
                        .collect();
                    out.extend(rep.notes.iter().map(|n| format!("! {n}")));
                    match p {
                        Some(p) => {
                            let (code, shown) = save_and_show("asks sync", &store_args, &p, json);
                            out.push(shown);
                            (code, out.join("\n"))
                        }
                        None => {
                            out.push("No new answers on the copies.".to_owned());
                            (0, out.join("\n"))
                        }
                    }
                }
                Err(e) => (1, format!("sy asks sync: {e}")),
            }
        }
        _ => (
            2,
            "sy asks: list, check, add, answer, drop, view, copy or sync. Run 'sy --help'."
                .to_owned(),
        ),
    }
}

/// `sy sessions …` (plan 13): W0's collision report, and W1's registry, claims, reserved numbers,
/// write check and the Claude Code hooks.
fn sessions(args: &[String]) -> (u8, String) {
    const VALUED: [&str; 15] = [
        "--runs",
        "--for",
        "--base",
        "--days",
        "--dir",
        "--id",
        "--surface",
        "--agent",
        "--model",
        "--item",
        "--pr",
        "--prefix",
        "--store",
        "--checklist",
        "--github",
    ];
    // Where a session's item lives: a checklist file or a GitHub repository.
    let work_from = || {
        flag(args, "--checklist")
            .map(|f| format!("checklist:{f}"))
            .or_else(|| flag(args, "--github").map(|r| format!("github:{r}")))
    };
    let pos = positionals(args, &VALUED);
    let json = args.iter().any(|a| a == "--json");
    let store = match flag(args, "--store")
        .map(std::path::PathBuf::from)
        .or_else(sy_session::registry::Store::default_dir)
    {
        Some(d) => sy_session::registry::Store::at(d),
        None => return (2, "sy sessions: no data folder on this system".to_owned()),
    };
    let show = |v: serde_json::Value, text: String| {
        if json {
            serde_json::to_string_pretty(&v).unwrap_or_default()
        } else {
            text
        }
    };
    use sy_session::registry as reg;
    match pos.first().copied() {
        Some("check") => sessions_check(args, &pos),
        Some("begin") => {
            let b = reg::Begin {
                id: flag(args, "--id").map(str::to_owned),
                dir: std::path::PathBuf::from(flag(args, "--dir").unwrap_or(".")),
                surface: flag(args, "--surface").unwrap_or("cli").to_owned(),
                agent: flag(args, "--agent").unwrap_or("unknown").to_owned(),
                model: flag(args, "--model").map(str::to_owned),
                item: flag(args, "--item").map(str::to_owned),
                work: work_from(),
                pr: flag(args, "--pr").map(str::to_owned),
            };
            match reg::begin(&store, &b) {
                Ok(s) => (0, show(serde_json::json!(s), s.id.clone())),
                Err(e) => (2, format!("sy sessions begin: {e}")),
            }
        }
        Some("heartbeat") => match pos.get(1) {
            Some(id) => match reg::heartbeat(&store, id, args.iter().any(|a| a == "--attended")) {
                Ok(s) => (0, show(serde_json::json!(s), format!("{} is {}", s.id, s.state(reg::now())))),
                Err(e) => (2, format!("sy sessions heartbeat: {e}")),
            },
            None => (2, "sy sessions heartbeat: <id> [--attended]".to_owned()),
        },
        Some("end") => match pos.get(1) {
            Some(id) => match reg::end(&store, id) {
                Ok(()) => (0, format!("{id} ended; its claims are released")),
                Err(e) => (2, format!("sy sessions end: {e}")),
            },
            None => (2, "sy sessions end: <id>".to_owned()),
        },
        Some("list") => sessions_list(&store, pos.get(1).copied(), json),
        Some("item") => {
            let (Some(id), Some(item), Some(work)) = (pos.get(1), pos.get(2), work_from()) else {
                return (2, "sy sessions item: <id> <item> --checklist <file> | --github <owner/repo>".to_owned());
            };
            match reg::set_item(&store, id, item, &work) {
                Ok(s) => {
                    let text = match &s.rank {
                        Some(r) => format!(
                            "{id} is on {item}{}: {} open item(s) wait on it{}",
                            r.title.as_ref().map(|t| format!(" ({t})")).unwrap_or_default(),
                            r.critical,
                            match (r.goal_index, &r.goal_title) {
                                (Some(0), Some(g)) => format!(", in the current goal, {g}"),
                                (Some(n), Some(g)) => format!(", in a later goal, {g} ({} of {})", n + 1, r.goals_open),
                                _ => ", in no goal with open work".to_owned(),
                            }
                        ),
                        None => format!("{id} is on {item}"),
                    };
                    (0, show(serde_json::json!(s), text))
                }
                Err(e) => (2, format!("sy sessions item: {e}")),
            }
        }
        Some("claim") => {
            let (Some(id), Some(kind)) = (pos.get(1), pos.get(2)) else {
                return (2, "sy sessions claim: <id> item|paths|branch|main|baton [<value>…]".to_owned());
            };
            let values: Vec<String> = pos[3..].iter().map(|v| (*v).to_owned()).collect();
            match reg::claim(&store, id, kind, &values) {
                Ok(c) => {
                    let mut lines = vec![if c.claimed {
                        format!("{id} holds {kind} {}", values.join(" ")).trim_end().to_owned()
                    } else {
                        format!("✗ not claimed: another session continues on {kind} {}", values.join(" ")).trim_end().to_owned()
                    }];
                    lines.extend(c.conflicts.iter().map(|x| {
                        format!("  shares {} with {}. {}", x.values.join(", "), x.holder, x.verdict)
                    }));
                    (u8::from(!c.claimed), show(serde_json::json!(c), lines.join("\n")))
                }
                Err(e) => (2, format!("sy sessions claim: {e}")),
            }
        }
        Some("release") => match pos.get(1) {
            Some(id) => match reg::release(&store, id, pos.get(2).copied()) {
                Ok(n) => (0, format!("{id} released {n} claim(s)")),
                Err(e) => (2, format!("sy sessions release: {e}")),
            },
            None => (2, "sy sessions release: <id> [<kind>]".to_owned()),
        },
        Some("reserve") => {
            let (Some(dir), Some(file)) = (pos.get(1), pos.get(2)) else {
                return (2, "sy sessions reserve: <repo> <file> [--prefix D] [--id <session>]".to_owned());
            };
            let prefix = flag(args, "--prefix").unwrap_or("D");
            match reg::reserve(&store, std::path::Path::new(dir), file, prefix, flag(args, "--id")) {
                Ok(id) => (0, show(serde_json::json!({"id": id}), id.clone())),
                Err(e) => (2, format!("sy sessions reserve: {e}")),
            }
        }
        Some("check-paths") => {
            let Some(id) = pos.get(1) else {
                return (2, "sy sessions check-paths: <id> <path>…".to_owned());
            };
            let paths: Vec<String> = pos[2..].iter().map(|p| (*p).to_owned()).collect();
            match sy_session::score::check_paths(&store, id, &paths) {
                Ok(v) => {
                    let mut lines: Vec<String> = v.paused.iter().map(|p| format!("✗ paused: {}. {}", p.path, p.why)).collect();
                    lines.extend(v.notices.iter().map(|n| format!("· {n}")));
                    if v.paused.is_empty() {
                        lines.insert(0, format!("✓ {} may write {}", id, v.allowed.join(", ")));
                    }
                    (u8::from(!v.paused.is_empty()), show(serde_json::json!(v), lines.join("\n")))
                }
                Err(e) => (2, format!("sy sessions check-paths: {e}")),
            }
        }
        Some(cmd @ ("pin" | "unpin")) => {
            use std::io::IsTerminal;
            let Some(id) = pos.get(1) else {
                return (2, format!("sy sessions {cmd}: <id>"));
            };
            if !std::io::stdin().is_terminal() {
                return (1, format!("sy sessions {cmd}: a person decides which session goes first, at a terminal or in the app; this isn't one"));
            }
            match reg::pin(&store, id, cmd == "pin") {
                Ok(()) => (0, if cmd == "pin" { format!("{id} goes first now") } else { format!("{id} no longer goes first") }),
                Err(e) => (2, format!("sy sessions {cmd}: {e}")),
            }
        }
        Some("ledger") => sessions_ledger(&store, args.iter().any(|a| a == "--all"), json),
        Some("events") => sessions_events(&store, args, json),
        Some("hook") => sessions_hook(
            &store,
            pos.get(1).copied(),
            flag(args, "--surface"),
            flag(args, "--runs"),
        ),
        Some("hooks") => (0, sessions_hooks()),
        Some("watch") => sessions_watch(&store, &pos, json),
        Some("handoff") => sessions_handoff(&store, args, json),
        Some("tree") => sessions_tree(&store, args, json),
        Some("link") => sessions_link(&store, args, json),
        Some("lease") => sessions_lease(&store, &pos, args, json),
        Some("guard") => sessions_guard(&store, &pos, args),
        _ => (2, "sy sessions: check, begin, heartbeat, end, list, item, claim, release, reserve, check-paths, pin, unpin, ledger, events, hook, hooks, watch, handoff, tree, link, lease or guard. Run 'sy --help'.".to_owned()),
    }
}

fn sessions_check(args: &[String], pos: &[&str]) -> (u8, String) {
    let repo = std::path::Path::new(pos.get(1).copied().unwrap_or("."));
    let recent_days = match flag(args, "--days").map(str::parse::<u64>) {
        None => None,
        Some(Ok(n)) => Some(n),
        Some(Err(_)) => return (2, "sy sessions check: --days takes a number".to_owned()),
    };
    let opts = sy_session::Options {
        base: flag(args, "--base").map(str::to_owned),
        recent_days,
    };
    match sy_session::check(repo, &opts) {
        Ok(r) => {
            let code = u8::from(r.collides());
            if args.iter().any(|a| a == "--json") {
                (code, serde_json::to_string_pretty(&r).unwrap_or_default())
            } else {
                (code, sy_session::render(&r))
            }
        }
        Err(e) => (2, format!("sy sessions check: {e}")),
    }
}

/// The registered sessions, for one repository (any folder in it) or all, with state and claims.
fn sessions_list(
    store: &sy_session::registry::Store,
    repo: Option<&str>,
    json: bool,
) -> (u8, String) {
    use sy_session::registry as reg;
    let r = match store.read() {
        Ok(r) => r,
        Err(e) => return (2, format!("sy sessions list: {e}")),
    };
    let key = match repo.map(|d| reg::locate(std::path::Path::new(d))) {
        Some(Ok((k, _, _))) => Some(k),
        Some(Err(e)) => return (2, format!("sy sessions list: {e}")),
        None => None,
    };
    let at = reg::now();
    let mine: Vec<&reg::Session> = r
        .sessions
        .iter()
        .filter(|s| key.as_ref().is_none_or(|k| &s.repo == k))
        .collect();
    if json {
        let rows: Vec<serde_json::Value> = mine
            .iter()
            .map(|s| {
                serde_json::json!({
                    "session": s,
                    "state": s.state(at),
                    "claims": r.claims_of(&s.id).collect::<Vec<_>>(),
                    "score": sy_session::score::of_session(s, &r, at, &[]),
                    "paused": r.paused.iter().filter(|p| p.session == s.id).collect::<Vec<_>>(),
                })
            })
            .collect();
        return (0, serde_json::to_string_pretty(&rows).unwrap_or_default());
    }
    if mine.is_empty() {
        return (0, "No sessions registered.".to_owned());
    }
    let mut out = Vec::new();
    for s in mine {
        out.push(format!(
            "· {} — {} · {} on {} · {}{}",
            s.id,
            s.state(at),
            s.surface,
            s.branch.as_deref().unwrap_or("a detached HEAD"),
            s.worktree,
            if s.pinned {
                " · first (a person's word)"
            } else {
                ""
            }
        ));
        for c in r.claims_of(&s.id) {
            out.push(format!("    holds {} {}", c.kind, c.values.join(", ")));
        }
        for p in r.paused.iter().filter(|p| p.session == s.id) {
            out.push(format!("    ✗ paused on {}: {}", p.path, p.why));
        }
    }
    (0, out.join("\n"))
}

/// A Claude Code hook (plan 13 §7.2, Full level), with the hook's JSON on stdin. It fails open:
/// whatever goes wrong, the agent may go on, and only a pause blocks (exit 2, the reason on stderr).
fn sessions_hook(
    store: &sy_session::registry::Store,
    event: Option<&str>,
    surface: Option<&str>,
    runs: Option<&str>,
) -> (u8, String) {
    use sy_session::registry as reg;
    use sy_surface::connect::{self, Event};
    let mut input = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input);
    let v: serde_json::Value = serde_json::from_str(&input).unwrap_or_default();
    // Each app names its session in its own hook input (L5.2); Claude Code when none is given.
    let Some(d) = connect::dialect(surface.unwrap_or("claude-code")) else {
        return (0, String::new());
    };
    let Some(id) = d.session_id(&v) else {
        return (0, String::new());
    };
    let begin = || reg::begin(store, &hook_begin(d, &v, Some(id.clone()), None));
    match event {
        Some("session-start") => match begin() {
            // What it says goes into the session's context.
            Ok(s) => (0, d.output(Event::Start, &hub_note(store, &s))),
            Err(_) => (0, String::new()),
        },
        Some("prompt") if d.surface != "claude-code" => {
            if reg::heartbeat(store, &id, true).is_err() {
                let _ = begin().and_then(|_| reg::heartbeat(store, &id, true));
            }
            // Advised (D266, L5.6): its hooks can't stop a write, so what it wants is checked
            // now and a pause is said as a warning. The commit guard is the hard stop.
            let warning = match sy_session::contend::review(store, &id) {
                Ok(v) if !v.paused.is_empty() => advised_warning(&v.paused),
                _ => String::new(),
            };
            (0, d.output(Event::Prompt, &warning))
        }
        Some("prompt") => {
            if reg::heartbeat(store, &id, true).is_err() {
                let _ = begin().and_then(|_| reg::heartbeat(store, &id, true));
            }
            let r = store.read().unwrap_or_default();
            let paused: Vec<String> = r
                .paused
                .iter()
                .filter(|p| p.session == id)
                .map(|p| format!("- {}: {}", p.path, p.why))
                .collect();
            if paused.is_empty() {
                (0, String::new())
            } else {
                (
                    0,
                    format!(
                        "Synapse: your writes to these files are paused for now:\n{}",
                        paused.join("\n")
                    ),
                )
            }
        }
        Some("pre-tool") => {
            let path = v["tool_input"]["file_path"]
                .as_str()
                .or_else(|| v["tool_input"]["notebook_path"].as_str());
            let Some(path) = path else {
                return (0, String::new());
            };
            if store
                .read()
                .ok()
                .and_then(|r| r.session(&id).cloned())
                .is_none_or(|s| !s.live(reg::now()))
            {
                let _ = begin();
            } else {
                let _ = reg::heartbeat(store, &id, false);
            }
            let started = std::time::Instant::now();
            let answer = match sy_session::score::check_paths(store, &id, &[path.to_owned()]) {
                Ok(verdict) if !verdict.paused.is_empty() => {
                    (2, sy_session::contend::enforced_stop(&verdict.paused[0]))
                }
                // Fails open: a check that can't run lets the write through.
                _ => (0, String::new()),
            };
            // The decision goes into the hub's stream, typed (L4.4, X12): the last-run view and
            // "make this a skill" read it. Names only, never the tool's input (LS8, LS12).
            let blocked = answer.0 == 2;
            hook_gate(
                store,
                d,
                &v,
                HookGate {
                    session: &id,
                    hook: "PreToolUse",
                    tool: v["tool_name"].as_str().unwrap_or("tool"),
                    outcome: if blocked {
                        sy_session::stream::GateOutcome::Block
                    } else {
                        sy_session::stream::GateOutcome::Allow
                    },
                    gate: blocked.then_some(PAUSE_GATE),
                    path: Some(path),
                    ms: Some(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)),
                },
                runs,
            );
            answer
        }
        Some("stop") => {
            let _ = reg::heartbeat(store, &id, false);
            // Only inside a harness run: the agent's stop is the run's last step (L4.4).
            if hook_run(d, &v, runs).is_some() {
                hook_gate(
                    store,
                    d,
                    &v,
                    HookGate {
                        session: &id,
                        hook: "Stop",
                        tool: "agent",
                        outcome: sy_session::stream::GateOutcome::Allow,
                        gate: None,
                        path: None,
                        ms: None,
                    },
                    runs,
                );
            }
            (0, String::new())
        }
        Some("session-end") => {
            let _ = reg::end(store, &id);
            (0, String::new())
        }
        _ => (0, String::new()),
    }
}

/// The gate id Synapse's own write pause records (L4.4): a session paused on a contested file.
const PAUSE_GATE: &str = "sy.pause";

/// One hook decision, for [`hook_gate`].
struct HookGate<'a> {
    session: &'a str,
    hook: &'a str,
    tool: &'a str,
    outcome: sy_session::stream::GateOutcome,
    gate: Option<&'a str>,
    path: Option<&'a str>,
    ms: Option<u64>,
}

/// Logs a hook's decision in the hub's stream, with the harness run the session is in (L4.4).
/// Best effort: a hook never fails because the log couldn't be written.
fn hook_gate(
    store: &sy_session::registry::Store,
    d: &sy_surface::connect::Dialect,
    input: &serde_json::Value,
    g: HookGate<'_>,
    runs: Option<&str>,
) {
    let gate = sy_session::stream::Gate {
        session: g.session.to_owned(),
        hook: g.hook.to_owned(),
        tool: g.tool.to_owned(),
        outcome: g.outcome,
        gate: g.gate.map(str::to_owned),
        path: g.path.map(str::to_owned),
        ms: g.ms,
    };
    let run = hook_run(d, input, runs);
    let _ = sy_session::stream::record_gate_in(store, &gate, run.as_ref());
}

/// The harness run a hook's session is in: the harness gate's active run for the app's session id
/// (or `default`), in `runs` or else in the run store of the hook's working folder or the nearest
/// folder above it that has one (`sy harness start` makes it).
fn hook_run(
    d: &sy_surface::connect::Dialect,
    input: &serde_json::Value,
    runs: Option<&str>,
) -> Option<sy_session::stream::RunRef> {
    use sy_harness::surface::active;
    let sid = d
        .session_keys
        .iter()
        .find_map(|k| input[*k].as_str().filter(|s| !s.is_empty()))?;
    let look = |r: &sy_harness::gate::Runs| active(r, sid).or_else(|| active(r, "default"));
    let a = match runs {
        Some(dir) => look(&sy_harness::gate::Runs::at(std::path::Path::new(dir))),
        None => {
            let cwd = input["cwd"]
                .as_str()
                .or_else(|| input["workspace_roots"][0].as_str())?;
            std::path::Path::new(cwd).ancestors().find_map(|dir| {
                let p = sy_index::Index::default_path(dir)?.with_extension("runs");
                if p.is_dir() {
                    look(&sy_harness::gate::Runs::at(&p))
                } else {
                    None
                }
            })
        }
    }?;
    Some(sy_session::stream::RunRef {
        harness: a.harness,
        run: a.run,
    })
}

/// After the harness gate's Stop hook: each criterion it decided goes into the hub's stream as a
/// gate event of the run (L4.4). A criterion it didn't run is left out, so the last-run view shows
/// it skipped. Best effort, like every hook.
fn harness_gate_events(
    input: &serde_json::Value,
    runs: &sy_harness::gate::Runs,
    a: &sy_harness::surface::Active,
    store: Option<&str>,
) {
    use sy_session::stream::{self, Gate, GateOutcome, RunRef};
    let Some(d) = sy_surface::connect::dialect("claude-code") else {
        return;
    };
    let Some(session) = d.session_id(input) else {
        return;
    };
    let Some(store) = store
        .map(std::path::PathBuf::from)
        .or_else(sy_session::registry::Store::default_dir)
        .map(sy_session::registry::Store::at)
    else {
        return;
    };
    let Some(verdict) = runs
        .load(&a.run)
        .and_then(|r| r.attempts.last().map(|x| x.verdict.clone()))
    else {
        return;
    };
    let run = RunRef {
        harness: a.harness.clone(),
        run: a.run.clone(),
    };
    for c in verdict["criteria"].as_array().into_iter().flatten() {
        let Some(id) = c["id"].as_str() else {
            continue;
        };
        let class = c["class"].as_str().unwrap_or("");
        let outcome = match (c["result"].as_str().unwrap_or(""), class) {
            ("pass", _) => GateOutcome::Allow,
            ("fail", _) if c["level"] == "should" => GateOutcome::Warn,
            ("fail", _) => GateOutcome::Block,
            // Waits on a person: the run stops here until one decides.
            (_, "person") if c["level"] != "should" => GateOutcome::Ask,
            _ => continue,
        };
        let tool = c["check"]["id"].as_str().unwrap_or(class);
        let _ = stream::record_gate_in(
            &store,
            &Gate {
                session: session.clone(),
                hook: "Stop".to_owned(),
                tool: if tool.is_empty() { "gate" } else { tool }.to_owned(),
                outcome,
                gate: Some(id.to_owned()),
                path: None,
                ms: None,
            },
            Some(&run),
        );
    }
}

/// The warning an advised app's session hears at its next prompt (D266, L5.6).
fn advised_warning(paused: &[sy_session::registry::Paused]) -> String {
    sy_session::contend::advised_warning(paused)
}

/// `sy sessions lease …` (Stage L items L5.4 and L5.6): take, renew and release leases, and list
/// them with any contested pairs scored. A clash is refused, with who would continue and why.
fn sessions_lease(
    store: &sy_session::registry::Store,
    pos: &[&str],
    args: &[String],
    json: bool,
) -> (u8, String) {
    use sy_session::contend;
    use sy_session::lease::{self, LeaseMode, LeaseTarget, LeaseView};
    const USAGE: &str = "sy sessions lease take <session> <kind> <path|name> [--shared] [--for <seconds>] [--workspace <dir>] | renew <lease> | release <lease> | release-all <session> | list [--json]";
    let held = |v: &LeaseView| {
        format!(
            "{} holds {} ({}, {} s, grant {}) as {}",
            v.lease.holder.session,
            v.lease.target.words(),
            if v.lease.mode == LeaseMode::Shared {
                "shared"
            } else {
                "exclusive"
            },
            v.lease.duration_s,
            v.lease.grant,
            v.lease.id
        )
    };
    match pos.get(1).copied() {
        Some("take") => {
            let (Some(session), Some(kind), Some(what)) = (pos.get(2), pos.get(3), pos.get(4))
            else {
                return (
                    2,
                    format!(
                        "{USAGE}\n  <kind> is an item kind (skill, rule, baton, plan-item…), item (any kind, found by key, file or name), pattern or branch"
                    ),
                );
            };
            let (target, found) = match *kind {
                "pattern" => (LeaseTarget::pattern(what), None),
                "branch" => (LeaseTarget::branch(what), None),
                k => match claim_target(store, session, k, what, args) {
                    Ok(t) => t,
                    Err(e) => return (2, format!("sy sessions lease take: {e}")),
                },
            };
            let mode = if args.iter().any(|a| a == "--shared") {
                LeaseMode::Shared
            } else {
                LeaseMode::Exclusive
            };
            let duration = match flag(args, "--for").map(str::parse::<u64>) {
                None => 900,
                Some(Ok(n)) => n,
                Some(Err(_)) => {
                    return (2, "sy sessions lease take: --for takes seconds".to_owned());
                }
            };
            match contend::take(store, session, &target, mode, duration) {
                Ok(t) if json => (
                    u8::from(t.lease.is_none()),
                    serde_json::to_string_pretty(&t).unwrap_or_default(),
                ),
                Ok(t) => match &t.lease {
                    Some(v) => (
                        0,
                        format!(
                            "{}{}.\nAdd this trailer to its commits: {}",
                            found.as_deref().unwrap_or_default(),
                            held(v),
                            lease::trailer(&v.lease)
                        ),
                    ),
                    None => {
                        let mut out = vec![format!(
                            "✗ not granted: another session holds {}",
                            target.words()
                        )];
                        for c in &t.contests {
                            out.push(format!(
                                "  {} ({} s left). {}",
                                held(&c.lease),
                                c.lease.others_left_s,
                                c.verdict
                            ));
                            out.push(if c.asker_continues {
                                format!("  You continue on the score: {}'s writes there are paused at its next check.", c.holder)
                            } else {
                                format!("  {} continues: wait, take other work, or ask a person to put this session first.", c.holder)
                            });
                        }
                        (1, out.join("\n"))
                    }
                },
                Err(e) => (2, format!("sy sessions lease take: {e}")),
            }
        }
        Some("renew") => match pos.get(2) {
            Some(id) => match lease::renew(store, id) {
                Ok(g) => match g.lease {
                    Some(v) => (
                        0,
                        format!(
                            "{}.\nAdd this trailer to its commits: {}",
                            held(&v),
                            lease::trailer(&v.lease)
                        ),
                    ),
                    None => (
                        1,
                        format!("✗ not renewed: {} clashing lease(s) now", g.conflicts.len()),
                    ),
                },
                Err(e) => (2, format!("sy sessions lease renew: {e}")),
            },
            None => (2, USAGE.to_owned()),
        },
        Some("release") => match pos.get(2) {
            Some(id) => match lease::release(store, id) {
                Ok(true) => (0, format!("{id} released")),
                Ok(false) => (0, format!("{id} wasn't live")),
                Err(e) => (2, format!("sy sessions lease release: {e}")),
            },
            None => (2, USAGE.to_owned()),
        },
        Some("release-all") => match pos.get(2) {
            Some(s) => match lease::release_session(store, s) {
                Ok(n) => (0, format!("{s} released {n} lease(s)")),
                Err(e) => (2, format!("sy sessions lease release-all: {e}")),
            },
            None => (2, USAGE.to_owned()),
        },
        Some("list") => {
            let (views, pairs) = match (lease::list(store), contend::contested(store)) {
                (Ok(v), Ok(p)) => (v, p),
                (Err(e), _) | (_, Err(e)) => return (2, format!("sy sessions lease list: {e}")),
            };
            if json {
                let v = serde_json::json!({ "leases": views, "contested": pairs });
                return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
            }
            let mut out: Vec<String> = views
                .iter()
                .map(|v| {
                    let state = serde_json::to_value(v.state)
                        .ok()
                        .and_then(|x| x.as_str().map(str::to_owned))
                        .unwrap_or_default();
                    format!(
                        "· {} · {state} · {} s left{}",
                        held(v),
                        v.others_left_s,
                        if v.local { "" } else { " · another device" }
                    )
                })
                .collect();
            if out.is_empty() {
                out.push("No leases.".to_owned());
            }
            for p in &pairs {
                out.push(format!(
                    "! contested: {} and {} both hold {}. {}",
                    p.a.lease.id,
                    p.b.lease.id,
                    p.a.lease.target.words(),
                    p.verdict
                ));
            }
            (0, out.join("\n"))
        }
        _ => (2, USAGE.to_owned()),
    }
}

/// What a lease on `kind` `what` holds (Stage L item L5.5, D238): the context item the words name,
/// found through the one index by its key, a file inside it, or its name, so the lease covers the
/// item's folder and every file in it. `item` takes any kind and must find one. Another kind finds
/// its item when the index holds one, and otherwise holds the path as given (a baton, a plan item, a
/// note). The workspace is the session's worktree, or `--workspace <dir>` inside it. Returns the
/// target and, when the words were resolved, a line saying how.
fn claim_target(
    store: &sy_session::registry::Store,
    session: &str,
    kind: &str,
    what: &str,
    args: &[String],
) -> Result<(sy_session::lease::LeaseTarget, Option<String>), String> {
    use sy_index::{FoundBy, ItemMatch};
    use sy_model::sources::ItemKind;
    use sy_session::lease::LeaseTarget;
    let any = kind == "item";
    let want = ItemKind::parse(kind);
    if !any && want.is_none() {
        return Ok((LeaseTarget::item(kind, what), None));
    }
    let top = store
        .read()?
        .session(session)
        .map(|s| PathBuf::from(&s.worktree))
        .ok_or_else(|| format!("{session}: no such session"))?;
    let top = std::fs::canonicalize(&top).unwrap_or(top);
    let root = match flag(args, "--workspace") {
        Some(w) => std::fs::canonicalize(w).map_err(|e| format!("--workspace {w}: {e}"))?,
        None => top.clone(),
    };
    // Lease paths are relative to the repository's top; the workspace may sit inside it.
    let prefix = match root.strip_prefix(&top) {
        Ok(p) if p.as_os_str().is_empty() => String::new(),
        Ok(p) => format!("{}/", p.to_string_lossy().replace('\\', "/")),
        Err(_) => {
            return Err(format!(
                "{}: the workspace isn't inside {session}'s worktree",
                root.display()
            ));
        }
    };
    let (dialect, _) = sy_index::Dialects::builtin().detect(&root);
    let found = sy_index::Index::open_in_memory(&root, dialect)
        .and_then(|mut ix| {
            let (_, d) = ix.refresh_delta()?;
            ix.sync_items(Some(&d))?;
            ix.claim_item(what.strip_prefix(&prefix).unwrap_or(what), want)
        })
        .map_err(|e| e.to_string());
    match found {
        Ok(ItemMatch::Found { item, by }) => {
            if !any && want != Some(item.kind) {
                return Err(format!(
                    "{what} is the {} {}, not a {kind}; take it as `item` or `{}`",
                    item.kind.as_str(),
                    item.path,
                    item.kind.as_str()
                ));
            }
            let key = format!("{prefix}{}", item.path);
            let how = match by {
                FoundBy::Key => "its key",
                FoundBy::File => "a file inside it",
                FoundBy::Name => "its name",
            };
            let line = (key != what).then(|| {
                format!(
                    "{what} is the {} {} (found by {how}); the lease covers its folder and files.\n",
                    item.kind.as_str(),
                    key
                )
            });
            Ok((LeaseTarget::item(item.kind.as_str(), &key), line))
        }
        Ok(ItemMatch::Many(items)) => Err(format!(
            "{} items are named {what}; take one by its key: {}",
            items.len(),
            items
                .iter()
                .map(|i| format!("{prefix}{}", i.path))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        Ok(ItemMatch::Missing) if any => {
            Err(format!("no workspace item is {what}, by key, file or name"))
        }
        Ok(ItemMatch::Missing) => Ok((LeaseTarget::item(kind, what), None)),
        // The index can't be read: an item kind still holds the path as given.
        Err(e) if any => Err(format!("the index couldn't be read: {e}")),
        Err(_) => Ok((LeaseTarget::item(kind, what), None)),
    }
}

/// This program's full path, as a hook or a settings file can run it: with no `\\?\` in front on
/// Windows, which a shell misreads, so the hook would quietly do nothing.
fn this_program() -> PathBuf {
    std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_or_else(|_| PathBuf::from("sy"), |p| sy_session::for_git(&p).into())
}

/// `sy sessions guard pre-commit [--staged-z] [--dir <folder>]` and `sy sessions guard commit-msg
/// <file>` (Stage L item L5.6, D266): the git hooks `sy setup git` places. pre-commit stops a
/// commit that stages a file whose writes are paused for the committing session; commit-msg stops
/// one whose `Sy-Lease` trailer is stale. Both fail open (LS11): a check that can't run lets the
/// commit through.
fn sessions_guard(
    store: &sy_session::registry::Store,
    pos: &[&str],
    args: &[String],
) -> (u8, String) {
    use sy_session::contend;
    let skip = |e: String| {
        (
            0,
            format!("Synapse's commit check didn't run ({e}); the commit goes on."),
        )
    };
    match pos.get(1).copied() {
        Some("pre-commit") => {
            let dir = PathBuf::from(flag(args, "--dir").unwrap_or("."));
            let raw = if args.iter().any(|a| a == "--staged-z") {
                let mut b = Vec::new();
                let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut b);
                b
            } else {
                match std::process::Command::new("git")
                    .arg("-C")
                    .arg(&dir)
                    .args(["diff", "--cached", "--name-only", "-z"])
                    .output()
                {
                    Ok(o) if o.status.success() => o.stdout,
                    Ok(o) => return skip(String::from_utf8_lossy(&o.stderr).trim().to_owned()),
                    Err(e) => return skip(e.to_string()),
                }
            };
            let staged: Vec<String> = String::from_utf8_lossy(&raw)
                .split('\0')
                .filter(|p| !p.is_empty())
                .map(str::to_owned)
                .collect();
            match contend::guard(store, &dir, &staged) {
                Ok(g) if g.blocks() => {
                    let lines: Vec<String> = g
                        .paused
                        .iter()
                        .map(|p| format!("  {}: {}", p.path, p.why))
                        .collect();
                    (
                        1,
                        format!(
                            "Synapse stopped this commit: writes to these files are paused for {}.\n{}\nTake them out of the commit (git restore --staged <file>), wait for the other session to merge, or ask a person to put this session first in the app.",
                            g.session.as_deref().unwrap_or("this session"),
                            lines.join("\n")
                        ),
                    )
                }
                Ok(g) => (
                    0,
                    g.notices
                        .iter()
                        .map(|n| format!("Synapse: {n}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                Err(e) => skip(e),
            }
        }
        Some("commit-msg") => {
            let Some(file) = pos.get(2) else {
                return (2, "sy sessions guard commit-msg <message file>".to_owned());
            };
            let message = match std::fs::read_to_string(file) {
                Ok(m) => m,
                Err(e) => return skip(format!("{file}: {e}")),
            };
            match contend::fence(store, &message) {
                Ok(f) => {
                    let stale: Vec<String> = f
                        .iter()
                        .filter(|x| x.verdict == "stale")
                        .map(|x| format!("  {}", x.what))
                        .collect();
                    if !stale.is_empty() {
                        return (
                            1,
                            format!(
                                "Synapse stopped this commit: its lease trailer is out of date.\n{}\nTake the lease again (sy sessions lease take …) and use the new trailer.",
                                stale.join("\n")
                            ),
                        );
                    }
                    let said: Vec<String> = f
                        .iter()
                        .filter(|x| x.verdict == "contested")
                        .map(|x| format!("Synapse: {}", x.what))
                        .collect();
                    (0, said.join("\n"))
                }
                Err(e) => skip(e),
            }
        }
        _ => (
            2,
            "sy sessions guard pre-commit [--staged-z] [--dir <folder>] | commit-msg <file>"
                .to_owned(),
        ),
    }
}

/// `sy sessions watch`: one look at the session logs (L5.3), or `on|off <app>` to switch one.
/// `sy sessions handoff offer|accept|cancel|list|notices` (Stage L L5.7).
fn sessions_handoff(
    store: &sy_session::registry::Store,
    args: &[String],
    json: bool,
) -> (u8, String) {
    use sy_session::handoff as h;
    const VALUED: [&str; 14] = [
        "--to",
        "--to-session",
        "--next",
        "--last",
        "--blocked",
        "--pass",
        "--let-go",
        "--project",
        "--baton",
        "--root",
        "--db",
        "--id",
        "--why",
        "--store",
    ];
    let pos = positionals(args, &VALUED);
    let list = |name: &str| -> Vec<String> {
        flag(args, name)
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    match pos.get(1).copied() {
        Some("offer") => {
            let Some(from) = pos.get(2) else {
                return (
                    2,
                    "sy sessions handoff offer: name the session handing off".to_owned(),
                );
            };
            let (Some(to), Some(next)) = (flag(args, "--to"), flag(args, "--next")) else {
                return (
                    2,
                    "sy sessions handoff offer: --to <app> and --next <text> are needed".to_owned(),
                );
            };
            let mut fields = vec![("Next action".to_owned(), next.to_owned())];
            if let Some(v) = flag(args, "--last") {
                fields.push(("Last action".to_owned(), v.to_owned()));
            }
            if let Some(v) = flag(args, "--blocked") {
                fields.push(("Blocked on".to_owned(), v.to_owned()));
            }
            let ask = h::Ask {
                from: (*from).to_owned(),
                to_surface: to.to_owned(),
                to_session: flag(args, "--to-session").map(str::to_owned),
                project: flag(args, "--project").map(str::to_owned),
                baton: flag(args, "--baton").map(str::to_owned),
                root: flag(args, "--root").map(std::path::PathBuf::from),
                fields,
                pass: list("--pass"),
                let_go: list("--let-go"),
            };
            let o = match h::offer(store, &ask) {
                Ok(o) => o,
                Err(e) => return (1, format!("sy sessions handoff offer: {e}")),
            };
            let saved = match (&o.proposal, flag(args, "--root")) {
                (Some(p), Some(root)) => {
                    let mut store_args = vec![root.to_owned()];
                    if let Some(db) = flag(args, "--db") {
                        store_args.extend(["--db".to_owned(), db.to_owned()]);
                    }
                    Some(save_and_show(
                        "sessions handoff offer",
                        &store_args,
                        p,
                        json,
                    ))
                }
                _ => None,
            };
            if let Some((code, _)) = &saved
                && *code != 0
            {
                return saved.unwrap_or_default();
            }
            if json {
                let mut v = serde_json::to_value(&o.handoff).unwrap_or_default();
                if let Some((_, text)) = &saved {
                    v["proposal"] = serde_json::from_str(text).unwrap_or_default();
                }
                return (0, serde_json::to_string_pretty(&v).unwrap_or_default());
            }
            let mut out = format!(
                "Handoff {} offered to {}.\n\nThe ready prompt:\n\n{}\n\nThe notice ({} session(s) told):\n{}\n",
                o.handoff.id,
                o.handoff.to.surface,
                o.handoff.prompt,
                o.handoff.told.len(),
                o.handoff.notice
            );
            match saved {
                Some((_, text)) => out.push_str(&format!("\nThe baton:\n{text}\n")),
                None if ask.baton.is_some() => {
                    out.push_str("\nThe baton already reads so; nothing to change.\n");
                }
                None => {}
            }
            (0, out)
        }
        Some("accept") => {
            let (Some(id), Some(session)) = (pos.get(2), flag(args, "--id")) else {
                return (
                    2,
                    "sy sessions handoff accept: <handoff> --id <your session>".to_owned(),
                );
            };
            match h::accept(store, id, session) {
                Ok(a) if json => (0, serde_json::to_string_pretty(&a).unwrap_or_default()),
                Ok(a) => {
                    let mut out = format!(
                        "{session} took over from {} ({}).\n",
                        a.handoff.from.session, a.handoff.from.surface
                    );
                    for v in &a.passed {
                        out.push_str(&format!(
                            "  passed: {}; put this on your commits: {}\n",
                            v.lease.target.words(),
                            sy_session::lease::trailer(&v.lease)
                        ));
                    }
                    for m in a.handoff.leases.iter().filter(|m| m.state == "ran-out") {
                        out.push_str(&format!("  ran out before the handoff: {}\n", m.target));
                    }
                    if let Some(b) = &a.handoff.baton {
                        out.push_str(&format!("Read the baton first: {b}\n"));
                    }
                    (0, out)
                }
                Err(e) => (1, format!("sy sessions handoff accept: {e}")),
            }
        }
        Some("cancel") => {
            let Some(id) = pos.get(2) else {
                return (
                    2,
                    "sy sessions handoff cancel: <handoff> [--why <text>]".to_owned(),
                );
            };
            match h::cancel(
                store,
                id,
                flag(args, "--why").unwrap_or("cancelled at a terminal"),
            ) {
                Ok(x) => (
                    0,
                    format!(
                        "{} was cancelled; its leases stay with {}",
                        x.id, x.from.session
                    ),
                ),
                Err(e) => (1, format!("sy sessions handoff cancel: {e}")),
            }
        }
        Some("list") => match h::list(store) {
            Ok(l) if json => (0, serde_json::to_string_pretty(&l).unwrap_or_default()),
            Ok(l) if l.is_empty() => (0, "No handoffs.".to_owned()),
            Ok(l) => (
                0,
                l.iter()
                    .map(|x| {
                        format!(
                            "{}  {:<9} {} ({}) → {}{}  {}",
                            x.created,
                            x.state,
                            x.from.session,
                            x.from.surface,
                            x.to.surface,
                            x.to.session
                                .as_ref()
                                .map(|s| format!(" ({s})"))
                                .unwrap_or_default(),
                            x.id
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Err(e) => (2, format!("sy sessions handoff list: {e}")),
        },
        Some("notices") => {
            let Some(session) = flag(args, "--id") else {
                return (2, "sy sessions handoff notices: --id <session>".to_owned());
            };
            match h::take_notices(store, session) {
                Ok(n) if json => (0, serde_json::to_string_pretty(&n).unwrap_or_default()),
                Ok(n) => (
                    0,
                    n.iter()
                        .map(|x| x.notice.clone())
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                Err(e) => (2, format!("sy sessions handoff notices: {e}")),
            }
        }
        _ => (
            2,
            "sy sessions handoff: offer, accept, cancel, list or notices. Run 'sy --help'."
                .to_owned(),
        ),
    }
}

/// `sy sessions tree [<repo>]` (Stage L L5.7): the family tree.
fn sessions_tree(store: &sy_session::registry::Store, args: &[String], json: bool) -> (u8, String) {
    let pos = positionals(args, &["--store"]);
    let repo = match pos.get(1) {
        Some(dir) => match sy_session::registry::locate(std::path::Path::new(dir)) {
            Ok((r, _, _)) => Some(r),
            Err(e) => return (2, format!("sy sessions tree: {e}")),
        },
        None => None,
    };
    let t = match sy_session::family::tree(store, repo.as_deref()) {
        Ok(t) => t,
        Err(e) => return (2, format!("sy sessions tree: {e}")),
    };
    if json {
        return (0, serde_json::to_string_pretty(&t).unwrap_or_default());
    }
    if t.nodes.is_empty() {
        return (0, "No sessions.".to_owned());
    }
    fn draw(
        t: &sy_session::family::FamilyTree,
        id: &str,
        depth: usize,
        out: &mut Vec<String>,
        seen: &mut Vec<String>,
    ) {
        if seen.iter().any(|s| s == id) {
            return;
        }
        seen.push(id.to_owned());
        let Some(n) = t.nodes.iter().find(|n| n.member.session == id) else {
            return;
        };
        let how = t
            .edges
            .iter()
            .find(|e| e.to.as_deref() == Some(id))
            .map(|e| {
                format!(
                    "{}{}",
                    e.how.words(),
                    e.via
                        .as_ref()
                        .map(|v| format!(" · {v}"))
                        .unwrap_or_default()
                )
            })
            .unwrap_or_else(|| "started".to_owned());
        out.push(format!(
            "{}{} ({}) {} · {} · {}",
            "  ".repeat(depth),
            n.member.session,
            if n.member.surface.is_empty() {
                "?"
            } else {
                &n.member.surface
            },
            how,
            n.began,
            n.state
        ));
        for e in t.edges.iter().filter(|e| e.from == id) {
            match &e.to {
                Some(c) => draw(t, c, depth + 1, out, seen),
                None => out.push(format!(
                    "{}→ {} (handoff not taken yet{})",
                    "  ".repeat(depth + 1),
                    e.to_surface.as_deref().unwrap_or("?"),
                    e.via
                        .as_ref()
                        .map(|v| format!(" · {v}"))
                        .unwrap_or_default()
                )),
            }
        }
    }
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for n in &t.nodes {
        if n.member.parent.is_none() {
            draw(&t, &n.member.session, 0, &mut out, &mut seen);
        }
    }
    (0, out.join("\n"))
}

/// `sy sessions link <session> <parent> fork|side-chat|took-over [--via <text>]` (L5.7).
fn sessions_link(store: &sy_session::registry::Store, args: &[String], json: bool) -> (u8, String) {
    let pos = positionals(args, &["--via", "--store"]);
    let (Some(child), Some(parent), Some(how)) = (pos.get(1), pos.get(2), pos.get(3)) else {
        return (
            2,
            "sy sessions link: <session> <parent> fork|side-chat|took-over [--via <text>]"
                .to_owned(),
        );
    };
    let Some(how) = sy_session::family::FamilyHow::parse(how) else {
        return (
            2,
            format!("sy sessions link: {how} isn't fork, side-chat or took-over"),
        );
    };
    match sy_session::family::link(store, child, parent, how, flag(args, "--via")) {
        Ok(m) if json => (0, serde_json::to_string_pretty(&m).unwrap_or_default()),
        Ok(m) => (0, format!("{} {} from {parent}", m.session, how.words())),
        Err(e) => (1, format!("sy sessions link: {e}")),
    }
}

fn sessions_watch(store: &sy_session::registry::Store, pos: &[&str], json: bool) -> (u8, String) {
    use sy_session::logwatch as lw;
    match (pos.get(1).copied(), pos.get(2).copied()) {
        (Some(cmd @ ("on" | "off")), Some(app)) => match lw::switch(store, app, cmd == "on") {
            Ok(s) => (
                0,
                format!(
                    "log watching is {cmd} for {app}; off: {}",
                    if s.off.is_empty() {
                        "none".to_owned()
                    } else {
                        s.off.iter().cloned().collect::<Vec<_>>().join(", ")
                    }
                ),
            ),
            Err(e) => (2, format!("sy sessions watch: {e}")),
        },
        (Some(_), _) => (2, "sy sessions watch [on|off <app>] [--json]".to_owned()),
        (None, _) => match lw::look(store, &lw::Roots::for_this_machine()) {
            Ok(l) if json => (0, serde_json::to_string_pretty(&l).unwrap_or_default()),
            Ok(l) => {
                let mut lines: Vec<String> = l
                    .outcomes
                    .iter()
                    .map(|o| {
                        format!(
                            "{} {} ({}){}",
                            o.action,
                            o.id,
                            o.surface,
                            o.why.as_ref().map(|w| format!(": {w}")).unwrap_or_default()
                        )
                    })
                    .collect();
                if lines.is_empty() {
                    lines.push("no live sessions in the logs".to_owned());
                }
                if !l.off.is_empty() {
                    lines.push(format!("switched off: {}", l.off.join(", ")));
                }
                (0, lines.join("\n"))
            }
            Err(e) => (2, format!("sy sessions watch: {e}")),
        },
    }
}

/// Whether a folder is inside a git repository (a `.git` folder or file in it or above it).
fn in_repo(dir: &Path) -> bool {
    dir.ancestors().any(|a| a.join(".git").exists())
}

/// A session as an app's hook input describes it: its folder, the app and its model (L5.2).
fn hook_begin(
    d: &sy_surface::connect::Dialect,
    v: &serde_json::Value,
    id: Option<String>,
    workspace: Option<&Path>,
) -> sy_session::registry::Begin {
    // The app's folder for the session. With none (a Cursor window with no folder open), or one
    // outside any repository (a Codex desktop chat's scratch folder), the workspace `sy prime`
    // was given, so the session still registers.
    let given = v["cwd"]
        .as_str()
        .or_else(|| v["workspace_roots"][0].as_str())
        .map(std::path::PathBuf::from);
    let dir = match (given, workspace) {
        (Some(d), Some(ws)) if !in_repo(&d) => ws.to_path_buf(),
        (Some(d), _) => d,
        (None, Some(ws)) => ws.to_path_buf(),
        (None, None) => std::path::PathBuf::from("."),
    };
    sy_session::registry::Begin {
        id,
        dir,
        surface: d.surface.to_owned(),
        agent: match d.surface {
            "claude-code" => "claude",
            other => other,
        }
        .to_owned(),
        model: v["model"].as_str().map(str::to_owned),
        ..sy_session::registry::Begin::default()
    }
}

/// What a session hears from the hub at start: its id, and the other live sessions in its
/// repository with what they hold.
fn hub_note(store: &sy_session::registry::Store, s: &sy_session::registry::Session) -> String {
    use sy_session::registry as reg;
    let id = &s.id;
    let r = store.read().unwrap_or_default();
    let at = reg::now();
    let others: Vec<String> = r
        .sessions
        .iter()
        .filter(|o| o.id != s.id && o.repo == s.repo && o.live(at))
        .map(|o| {
            let held: Vec<String> = r
                .claims_of(&o.id)
                .map(|c| format!("{} {}", c.kind, c.values.join(", ")))
                .collect();
            format!(
                "- {} ({}, {}){}",
                o.id,
                o.surface,
                o.branch.as_deref().unwrap_or("detached"),
                if held.is_empty() {
                    String::new()
                } else {
                    format!(": holds {}", held.join("; "))
                }
            )
        })
        .collect();
    if others.is_empty() {
        format!("Synapse: registered as {id}. No other session is working in this repository.")
    } else {
        format!(
            "Synapse: registered as {id}. Other sessions in this repository:\n{}\nWrites to files another session has changed may be paused; Synapse will say why.",
            others.join("\n")
        )
    }
}

/// `sy sessions ledger`: the hub's history from its git ledger (L5.1), after writing what waits.
fn sessions_ledger(store: &sy_session::registry::Store, all: bool, json: bool) -> (u8, String) {
    use sy_session::ledger;
    let flushed = ledger::flush(store);
    let entries = match ledger::read(store) {
        Ok(e) => e,
        Err(e) => return (2, format!("sy sessions ledger: {e}")),
    };
    let shown = if all {
        &entries[..]
    } else {
        &entries[entries.len().saturating_sub(50)..]
    };
    if json {
        return (0, serde_json::to_string_pretty(shown).unwrap_or_default());
    }
    let mut s = format!(
        "The hub's ledger: {} entr{} in {}\n",
        entries.len(),
        if entries.len() == 1 { "y" } else { "ies" },
        ledger::dir(store).display()
    );
    if shown.len() < entries.len() {
        s.push_str(&format!("The last {} (--all for every one)\n", shown.len()));
    }
    for e in shown {
        s.push_str(&format!("  {}  {:<8} {}\n", e.time, e.kind, e.what));
    }
    if let Err(e) = flushed {
        s.push_str(&format!(
            "! Some entries aren't in the ledger yet ({e}); they wait in the hub and go on the next change.\n"
        ));
    }
    (0, s)
}

/// `sy sessions events`: the hub's event stream from a number (L5.8), once or following.
fn sessions_events(
    store: &sy_session::registry::Store,
    args: &[String],
    json: bool,
) -> (u8, String) {
    use std::io::Write;
    use sy_session::stream;
    let since = match flag(args, "--since").map(str::parse::<u64>) {
        None => 0,
        Some(Ok(n)) => n,
        Some(Err(_)) => return (2, "sy sessions events: --since takes a number".to_owned()),
    };
    let line = |e: &stream::StreamEvent| {
        if json {
            serde_json::to_string(e).unwrap_or_default()
        } else {
            format!(
                "{:>6}  {}  {:<8} {:<15} {}",
                e.seq, e.time, e.family, e.kind, e.what
            )
        }
    };
    let mut sub = stream::Subscription::after(store, since, stream::Filter::default());
    if !args.iter().any(|a| a == "--follow") {
        let mut out = vec![];
        loop {
            match sub.poll() {
                Ok(b) if b.events.is_empty() && !b.missed => break,
                Ok(b) => out.extend(b.events.iter().map(line)),
                Err(e) => return (2, format!("sy sessions events: {e}")),
            }
        }
        return (0, out.join("\n"));
    }
    let mut stdout = std::io::stdout();
    loop {
        match sub.wait(std::time::Duration::from_secs(60)) {
            Ok(b) => {
                for e in &b.events {
                    let _ = writeln!(stdout, "{}", line(e));
                }
                let _ = stdout.flush();
            }
            Err(e) => return (2, format!("sy sessions events: {e}")),
        }
    }
}

/// The Claude Code hook entries, to paste into its settings. Synapse shows them and never writes an
/// app's settings until the agent bridge (D142).
fn sessions_hooks() -> String {
    let sy = std::env::current_exe().map_or_else(|_| "sy".to_owned(), |p| p.display().to_string());
    let entry = |event: &str| serde_json::json!([{ "hooks": [{ "type": "command", "command": format!("{sy} sessions hook {event}"), "timeout": 30 }] }]);
    let tools = serde_json::json!([{ "matcher": "Edit|Write|MultiEdit|NotebookEdit", "hooks": [{ "type": "command", "command": format!("{sy} sessions hook pre-tool"), "timeout": 30 }] }]);
    let settings = serde_json::json!({
        "hooks": {
            "SessionStart": entry("session-start"),
            "UserPromptSubmit": entry("prompt"),
            "PreToolUse": tools,
            "Stop": entry("stop"),
            "SessionEnd": entry("session-end"),
        }
    });
    format!(
        "Add these to Claude Code's settings (user or project) to register its sessions with Synapse.\nSynapse shows them and doesn't write them for you (D142). Every hook fails open: if Synapse\ncan't answer, the agent goes on.\n\n{}",
        serde_json::to_string_pretty(&settings).unwrap_or_default()
    )
}

fn access(args: &[String]) -> (u8, String) {
    let json = args.iter().any(|a| a == "--json");
    let pos = positionals(
        args,
        &[
            "--repo",
            "--family",
            "--url",
            "--service",
            "--remote",
            "--device",
            "--surface",
            "--as",
            "--access",
        ],
    );
    // doors and surfaces take no path: they work on this computer's apps and the access folder.
    match pos.first().copied() {
        Some("doors") => return access_doors(args),
        Some("surfaces") => return access_surfaces(args),
        Some("hosted") => return access_hosted(args),
        _ => {}
    }
    let (Some(cmd), Some(root)) = (pos.first(), pos.get(1)) else {
        return (
            2,
            "sy access: show <workspace>, resolve <workspace> --repo <path>, check <policy.toml>, explain <policy.toml> …, doors, surfaces, or hosted. Run 'sy --help'."
                .to_owned(),
        );
    };
    if matches!(*cmd, "check" | "explain") {
        return access_policy(cmd, std::path::Path::new(root), args, json);
    }
    let root = std::path::Path::new(root);
    let env = sy_access::Env::from_process();
    match *cmd {
        "show" => {
            let o = sy_access::overview(root, &env);
            if json {
                return (0, serde_json::to_string_pretty(&o).unwrap_or_default());
            }
            if !o.declared {
                return (
                    0,
                    "This workspace declares no identities (devices.json and context-remotes.json)."
                        .to_owned(),
                );
            }
            let mut out = Vec::new();
            if let Some(d) = &o.device {
                out.push(format!(
                    "Device: {} ({}), default identity {}",
                    d.label.as_deref().unwrap_or("unknown"),
                    d.id.as_deref().unwrap_or("not in the table"),
                    d.default_identity.as_deref().unwrap_or("none")
                ));
            }
            for i in &o.identities {
                for a in &i.accounts {
                    out.push(format!(
                        "  {} ({}): {} on {}, {}",
                        i.id,
                        i.class,
                        a.login,
                        a.host,
                        if a.signed_in {
                            "signed in to gh here"
                        } else {
                            "not signed in here"
                        }
                    ));
                }
            }
            for w in &o.owners {
                out.push(format!(
                    "  {}/{} → {} ({})",
                    w.host,
                    w.owner,
                    w.identities.join(", "),
                    w.class
                ));
            }
            for f in &o.findings {
                out.push(format!("[{}] {}: {}", f.severity, f.title, f.detail));
                if let Some(fix) = &f.fix {
                    out.push(format!("    fix, in your own terminal: {fix}"));
                }
            }
            (0, out.join("\n"))
        }
        "resolve" => {
            let Some(repo) = flag(args, "--repo") else {
                return (
                    2,
                    "sy access resolve: name the repo with --repo <path|owner/name>.".to_owned(),
                );
            };
            let r = sy_access::resolve(root, repo, flag(args, "--family").unwrap_or("*"), &env);
            let code = u8::try_from(r.exit_code()).unwrap_or(2);
            if json {
                println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            } else if r.verdict == "ready" {
                println!(
                    "{}: {} as {} on {} ({}, {}); commits as {}. No token is handed out: the workspace's route supplies it.",
                    r.repo,
                    r.identity.as_deref().unwrap_or("?"),
                    r.account.as_deref().unwrap_or("?"),
                    r.host.as_deref().unwrap_or("?"),
                    r.repo_class.as_deref().unwrap_or("?"),
                    r.profile.as_deref().unwrap_or("no profile"),
                    r.author
                        .as_ref()
                        .and_then(|a| a.email.as_deref())
                        .unwrap_or("?"),
                );
            } else {
                println!("{}: {}. {}", r.repo, r.verdict, r.reasons.join("; "));
            }
            (code, String::new())
        }
        other => (
            2,
            format!("sy access: no command {other}. Run 'sy --help'."),
        ),
    }
}

/// The access process's folder: --access <dir>, else the app's own.
fn access_dir(args: &[String]) -> Result<std::path::PathBuf, String> {
    flag(args, "--access")
        .map(std::path::PathBuf::from)
        .or_else(sy_access::daemon::data_dir)
        .ok_or_else(|| "no data folder for the access process".to_owned())
}

/// `sy access doors [--apply | --uninstall]` (Stage 4 items 8 and 11): with no flag, every change
/// installing git's helper and the gh stand-in would make, writing nothing; `--apply` makes them,
/// each with a backup and a record; `--uninstall` puts every byte back. Only a person applies or
/// undoes it: an agent's environment gets the preview only.
fn access_doors(args: &[String]) -> (u8, String) {
    use sy_access::install;
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let (Some(home), Ok(access)) = (home, access_dir(args)) else {
        return (
            2,
            "sy access doors: no home folder or data folder".to_owned(),
        );
    };
    let sy = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    // Commit identity and `sy ssh` come from the policy, for this device and its workspaces.
    let workspaces = match sy_access::workspaces::load(&access) {
        Ok(w) => w,
        Err(e) => return (1, format!("sy access doors: {e}")),
    };
    let (includes, policy_note) = match sy_access::daemon::load_policy(&access) {
        Ok(policy) => {
            let host = sy_access::run::hostname();
            match sy_access::watch::device_id(&policy, &host) {
                Some(dev) => (
                    sy_access::gitconfig::includes(&policy, &dev, &access, &sy, &workspaces),
                    None,
                ),
                None => (
                    vec![],
                    Some(format!(
                        "No device in the access policy has this machine's hostname ({host}), so commit identity and sy ssh are left out."
                    )),
                ),
            }
        }
        Err(e) => (
            vec![],
            Some(format!("Commit identity and sy ssh are left out: {e}.")),
        ),
    };
    let places = install::Places {
        home,
        access,
        sy: sy.clone(),
        git: "git".to_owned(),
        includes,
    };
    let apply = args.iter().any(|a| a == "--apply");
    let undo = args.iter().any(|a| a == "--uninstall");
    if (apply || undo)
        && let Some(sign) = install::agent_sign(&|k| std::env::var(k).ok())
    {
        return (
            1,
            format!(
                "sy access doors: {sign} is set, so this looks like an agent's shell. Only a person installs or removes the doors; run it in your own terminal."
            ),
        );
    }
    if undo {
        let r = install::uninstall(&places);
        let mut out = vec![];
        for (label, list) in [
            ("put back exactly as it was", &r.restored),
            (
                "only the doors' lines taken out, your later edits kept",
                &r.unblocked,
            ),
            ("removed (the install made it)", &r.deleted),
        ] {
            for p in list {
                out.push(format!("  {p}: {label}"));
            }
        }
        for (p, why) in &r.kept {
            out.push(format!("  {p}: left as it is ({why})"));
        }
        if out.is_empty() {
            out.push("Nothing to undo: the doors aren't installed.".to_owned());
        } else {
            out.push(install::REOPEN.to_owned());
            out.push("git asks gh again only if you run `gh auth setup-git`.".to_owned());
        }
        return (
            u8::from(!r.kept.iter().all(|(_, w)| w == "already gone")),
            out.join("\n"),
        );
    }
    let plan = install::plan(&places);
    let notes: Vec<String> = policy_note
        .into_iter()
        .chain(plan.notes.iter().map(|n| format!("Left out: {n}.")))
        .collect();
    let register = format!(
        "The access process must know this `sy` as a helper (again after each rebuild):\n  sy-access register helper \"{}\"",
        sy.display()
    );
    if plan.installed {
        let mut out = vec!["The doors are installed as planned.".to_owned()];
        out.extend(notes);
        out.push(register);
        return (0, out.join("\n"));
    }
    let mut out: Vec<String> = plan
        .changes
        .iter()
        .map(|c| format!("  {} ({}): {}", c.path, c.mode, c.what))
        .collect();
    out.extend(notes);
    if !apply {
        out.insert(0, "Installing the doors would change:".to_owned());
        out.push("Nothing was written. To make these changes: sy access doors --apply".to_owned());
        out.push(register);
        return (0, out.join("\n"));
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    match install::apply(&places, &plan, &now) {
        Ok(done) => {
            out.insert(
                0,
                format!("Installed ({} change(s), each backed up):", done.len()),
            );
            out.push(install::REOPEN.to_owned());
            out.push(register);
            out.push("To undo it all: sy access doors --uninstall".to_owned());
            (0, out.join("\n"))
        }
        Err(e) => (
            1,
            format!(
                "sy access doors: stopped: {e}. What was written is recorded; `sy access doors --uninstall` undoes it."
            ),
        ),
    }
}

/// `sy uninstall [--apply]` (Stage 4 item 11, D208): every write the doors, the gateway's entries
/// and the Surface installer recorded, newest first. With no flag, the list, writing nothing;
/// `--apply` turns the app's D197 switch off and undoes each one. Only a person applies it.
fn uninstall_all(args: &[String]) -> (u8, String) {
    use sy_access::uninstall::{self, Outcome, Store};
    let Some(mut w) = uninstall::Where::here() else {
        return (2, "sy uninstall: no home folder or data folder".to_owned());
    };
    if let Some(a) = flag(args, "--app-data") {
        w.app_data = PathBuf::from(a);
        w.access = w.app_data.join("access");
    }
    if let Some(a) = flag(args, "--access") {
        w.access = PathBuf::from(a);
    }
    let apply = args.iter().any(|a| a == "--apply");
    let json = args.iter().any(|a| a == "--json");
    if apply && let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok()) {
        return (
            1,
            format!(
                "sy uninstall: {sign} is set, so this looks like an agent's shell. Only a person removes what Synapse installed; run it in your own terminal."
            ),
        );
    }
    if !apply {
        let items = uninstall::list(&w);
        let keep = uninstall::keeper_on(&w);
        let login = uninstall::login_item_on(&w);
        if json {
            let v = serde_json::json!({"writes": items, "keep_switch_on": keep, "login_item_on": login});
            return (0, v.to_string());
        }
        if items.is_empty() && login {
            return (
                0,
                "Uninstalling would turn off the access process's start at login. Nothing else is recorded outside Synapse's folders.\nNothing was written. To do it: sy uninstall --apply".to_owned(),
            );
        }
        if items.is_empty() {
            return (
                0,
                "Nothing to undo: Synapse has no writes recorded outside its folders.".to_owned(),
            );
        }
        let mut out = vec!["Uninstalling would undo, newest first:".to_owned()];
        out.extend(items.iter().map(|i| {
            format!(
                "  {} ({}, {})",
                uninstall::shown(i),
                i.store.label(),
                i.written_at
            )
        }));
        if keep {
            out.push(
                "It turns off \"Keep these tools in every agent app\" first, so the app doesn't put the entries back."
                    .to_owned(),
            );
        }
        if login {
            out.push(
                "It turns off the access process's start at login last, so it doesn't start again."
                    .to_owned(),
            );
        }
        out.push(
            "Each file goes back byte for byte when nothing else changed it; otherwise only Synapse's part comes out and your later edits stay."
                .to_owned(),
        );
        out.push("Nothing was written. To undo them all: sy uninstall --apply".to_owned());
        return (0, out.join("\n"));
    }
    let r = match uninstall::run(&w) {
        Ok(r) => r,
        Err(e) => return (1, format!("sy uninstall: {e}")),
    };
    let code = u8::from(!r.clean());
    if json {
        return (
            code,
            serde_json::to_value(&r).map_or_else(|e| e.to_string(), |v| v.to_string()),
        );
    }
    let mut out = vec![];
    if r.keeper_turned_off {
        out.push("Turned off \"Keep these tools in every agent app\".".to_owned());
    }
    for (i, o) in &r.done {
        let what = match o {
            Outcome::Restored => "put back exactly as it was".to_owned(),
            Outcome::TakenOut => "only Synapse's part taken out, later edits kept".to_owned(),
            Outcome::Deleted => "removed (the install made it)".to_owned(),
            Outcome::AlreadyGone => "already gone".to_owned(),
            Outcome::Kept(why) => format!("left as it is ({why})"),
        };
        out.push(format!(
            "  {} ({}): {what}",
            uninstall::shown(i),
            i.store.label()
        ));
    }
    if r.done.is_empty() && r.login_item_removed.is_none() && r.login_item_failed.is_none() {
        out.push("Nothing to undo: Synapse has no writes recorded outside its folders.".to_owned());
    }
    if let Some(p) = &r.login_item_removed {
        out.push(format!(
            "Turned off the access process's start at login ({p}); it won't start again."
        ));
    }
    if let Some(e) = &r.login_item_failed {
        out.push(format!(
            "Couldn't turn off the access process's start at login: {e}. Run: sy-access autostart off"
        ));
    }
    if r.touched(&Store::Doors) {
        out.push(sy_access::install::REOPEN.to_owned());
        out.push("git asks gh again only if you run `gh auth setup-git`.".to_owned());
    }
    if r.touched(&Store::Entries)
        || r.done
            .iter()
            .any(|(i, _)| matches!(i.store, Store::Workspace(_)))
    {
        out.push(
            "Restart each agent app (or reconnect in its MCP list) so it drops what was taken out."
                .to_owned(),
        );
    }
    if !r.clean() {
        out.push(
            "What was left stays recorded: put it back as Synapse wrote it, or remove it yourself."
                .to_owned(),
        );
    }
    (code, out.join("\n"))
}

/// `sy access surfaces [--apply | --uninstall]` (Stage 4 item 13): the gateway's entries
/// (`linear-sy`…, one per service the policy routes) in the MCP config of every agent app found
/// here. With no flag, the plan; `--apply` writes it with backups and records; `--uninstall` puts
/// every file back. Only a person applies or undoes it.
fn access_surfaces(args: &[String]) -> (u8, String) {
    use sy_access::surfaces;
    let Ok(access) = access_dir(args) else {
        return (2, "sy access surfaces: no data folder".to_owned());
    };
    let apply = args.iter().any(|a| a == "--apply");
    let undo = args.iter().any(|a| a == "--uninstall");
    if (apply || undo)
        && let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok())
    {
        return (
            1,
            format!(
                "sy access surfaces: {sign} is set, so this looks like an agent's shell. Only a person changes an app's MCP config; run it in your own terminal."
            ),
        );
    }
    if undo {
        let r = surfaces::uninstall(&access);
        let mut out = vec![];
        for (label, list) in [
            ("put back exactly as it was", &r.restored),
            (
                "only Synapse's entries taken out; the app's later changes kept",
                &r.entries_removed,
            ),
            ("removed (the install made it)", &r.deleted),
        ] {
            for p in list {
                out.push(format!("  {p}: {label}"));
            }
        }
        for (p, why) in &r.kept {
            out.push(format!("  {p}: left as it is ({why})"));
        }
        if out.is_empty() {
            out.push("Nothing to undo: Synapse hasn't placed any entries.".to_owned());
        } else {
            out.push(
                "Restart each app (or reconnect in its MCP list) to drop the entries.".to_owned(),
            );
        }
        return (
            u8::from(!r.kept.iter().all(|(_, w)| w == "already gone")),
            out.join("\n"),
        );
    }
    let policy = match sy_access::daemon::load_policy(&access) {
        Ok(p) => p,
        Err(e) => return (1, format!("sy access surfaces: {e}")),
    };
    // A project's own configs (`.mcp.json`…) get only the services whose route covers its repo.
    let project = flag(args, "--project")
        .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p)));
    let mut services: Vec<String> = match &project {
        None => sy_access::hosted::routed_services(&access, &policy),
        Some(root) => {
            let repos: Vec<sy_access::policy::RepoRef> = sy_access::policy::remotes_in(root)
                .unwrap_or_default()
                .iter()
                .filter_map(|u| match sy_access::policy::parse_remote(u) {
                    Ok(sy_access::policy::Remote::Repo(r)) => Some(r),
                    _ => None,
                })
                .collect();
            let workspace = match sy_access::workspaces::class_of(&access, root) {
                Ok(c) => c,
                Err(e) => return (1, format!("sy access surfaces: {e}")),
            };
            surfaces::services_for_repos(&access, &policy, &repos, workspace.as_deref())
        }
    };
    // Synapse's own Health server for a workspace (D194): `sy-health`, so any agent app can hand
    // a fix back for Synapse to check.
    if let Some(ws) = flag(args, "--workspace") {
        let ws = std::fs::canonicalize(ws).unwrap_or_else(|_| PathBuf::from(ws));
        services.push(format!("{}{}", surfaces::HEALTH, ws.display()));
    }
    let sy = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .unwrap_or_default();
    let catalog = match sy_surface::catalog() {
        Ok(c) => c,
        Err(e) => return (1, e),
    };
    let env = sy_surface::Env::here(false);
    let mut targets: Vec<surfaces::Target> = vec![];
    let mut unsupported = vec![];
    // Each install of an app, tied to its persona (item 14, D204), from instances.toml.
    let ws_flag = flag(args, "--workspace").map(PathBuf::from);
    let instances = match sy_surface::instances::load(&access, &catalog, ws_flag.as_deref()) {
        Ok(i) => i,
        Err(e) => return (1, format!("sy access surfaces: {e}")),
    };
    let configs: Vec<(
        sy_surface::McpConfig,
        Option<sy_surface::instances::Instance>,
    )> = match &project {
        Some(root) => sy_surface::project_mcp_configs(&catalog, &env, root)
            .into_iter()
            .map(|c| (c, None))
            .collect(),
        None => sy_surface::instance_mcp_configs(&catalog, &env, &instances),
    };
    for (c, i) in configs {
        let placement = i.as_ref().and_then(|i| {
            Some(surfaces::Placement {
                instance: i.id.clone(),
                persona: i.persona.clone(),
                class: i.class.clone()?,
            })
        });
        let (app, path) = (c.app.clone(), c.path.clone());
        if !surfaces::add_target(&mut targets, c.app, c.path, c.key, &c.format, placement) {
            unsupported.push(format!(
                "  {app} ({}): its MCP format isn't supported yet",
                path.display()
            ));
        }
    }
    // An instance none of whose app's MCP configs sits in its own folder gets no entries: say so.
    if project.is_none() {
        let found: Vec<String> = sy_surface::mcp_configs(&catalog, &env)
            .into_iter()
            .map(|c| c.app)
            .collect();
        for i in &instances {
            let placed = targets
                .iter()
                .any(|t| t.placement.as_ref().is_some_and(|p| p.instance == i.id));
            if !placed && found.iter().any(|a| a == i.surface()) {
                unsupported.push(format!(
                    "  {}: none of {}'s MCP configs is inside {}, so this install gets no entries",
                    i.id,
                    i.surface(),
                    i.folder.as_deref().unwrap_or("its folder")
                ));
            }
        }
    }
    let classes = surfaces::service_classes(&policy);
    let plan = match &project {
        Some(root) => surfaces::plan_project(&access, root, &targets, &sy, &services),
        None => surfaces::plan_placed(&access, &targets, &sy, &services, &classes),
    };
    let endpoints: Vec<(String, String)> = policy
        .routes
        .iter()
        .filter_map(|r| r.service.clone())
        .filter_map(|s| sy_access::gateway::endpoint(&access, &s).map(|e| (s, e)))
        .collect();
    let direct = surfaces::direct(&targets, &endpoints);
    let mut out = vec![];
    if let Some(root) = &project {
        out.push(format!(
            "In the project at {} (its own MCP configs, for the services whose route covers its repo):",
            root.display()
        ));
    }
    if services.is_empty() {
        out.push(
            "The policy routes no services with a known MCP server, and no --workspace was given, so there's nothing to place."
                .to_owned(),
        );
    } else {
        out.push(format!(
            "Entries for {} ({}), each running `{} mcp <service>` (sy-health runs `health mcp <workspace>`).",
            services
                .iter()
                .map(|s| surfaces::name(s))
                .collect::<Vec<_>>()
                .join(", "),
            services.join(", "),
            sy.display()
        ));
        if in_build_output(&sy) {
            out.push(BUILD_OUTPUT_NOTE.to_owned());
        }
    }
    for c in &plan.changes {
        let who = targets
            .iter()
            .find(|t| t.path.display().to_string() == c.path)
            .and_then(|t| t.placement.as_ref())
            .map(|p| format!(", {} for {} ({})", p.instance, p.persona, p.class))
            .unwrap_or_default();
        out.push(format!(
            "  {} ({}{who}): add {}",
            c.path,
            c.apps.join(", "),
            c.entries.join(", ")
        ));
    }
    if !plan.in_place.is_empty() {
        out.push(format!("  Already in place: {}", plan.in_place.join(", ")));
    }
    for s in &plan.skipped {
        out.push(format!(
            "  {} ({}): left alone, {}",
            s.path,
            s.apps.join(", "),
            s.why
        ));
    }
    for d in &direct {
        out.push(format!(
            "  {} ({}): goes around the gateway: {}",
            d.path,
            d.apps.join(", "),
            d.why
        ));
    }
    out.extend(unsupported);
    // Hosted connectors sign in on the vendor's servers, out of Synapse's reach: an agent can use
    // them instead of the gateway, and the policy never sees it.
    if !services.is_empty() {
        out.push(format!(
            "Hosted connectors bypass the gateway: if Claude (claude.ai → Settings → Connectors, or /mcp in Claude Code) or ChatGPT has its own {} connector, turn it off so agents use the -sy entries. `sy access hosted` keeps that checklist, with reminder dates.",
            services.join(" or ")
        ));
    }
    let again = match &project {
        Some(root) => format!(
            "sy access surfaces --project {} --apply",
            shell_word(&root.display().to_string())
        ),
        None => "sy access surfaces --apply".to_owned(),
    };
    if plan.changes.is_empty() {
        return (0, out.join("\n"));
    }
    if !apply {
        out.push(format!(
            "Nothing was written. To make these changes: {again}"
        ));
        return (0, out.join("\n"));
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let done = match &project {
        Some(root) => surfaces::apply_project(&access, root, &plan, &sy, &now),
        None => surfaces::apply(&access, &plan, &sy, &now),
    };
    match done {
        Ok(done) => {
            out.insert(
                0,
                format!("Placed ({} file(s), each backed up):", done.len()),
            );
            out.push("Restart each app (or reconnect in its MCP list) to load them.".to_owned());
            out.push("To undo it all: sy access surfaces --uninstall".to_owned());
            (0, out.join("\n"))
        }
        Err(e) => (
            1,
            format!(
                "sy access surfaces: stopped: {e}. What was written is recorded; `sy access surfaces --uninstall` undoes it."
            ),
        ),
    }
}

/// The persona stores' folder: `--sealed <dir>`, or the app's data folder's `sealed/`.
fn sealed_dir(args: &[String]) -> Result<PathBuf, String> {
    flag(args, "--sealed")
        .map(PathBuf::from)
        .or_else(|| {
            sy_access::daemon::data_dir().and_then(|a| a.parent().map(|d| d.join("sealed")))
        })
        .ok_or_else(|| "no data folder for sealed facts".to_owned())
}

/// An `age` identity file: `AGE-SECRET-KEY-1…`, comments allowed.
fn read_identity(path: &str) -> Result<age::x25519::Identity, String> {
    let mut text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let key = text
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("AGE-SECRET-KEY-"))
        .map(str::parse::<age::x25519::Identity>);
    zeroize::Zeroize::zeroize(&mut text);
    match key {
        Some(Ok(k)) => Ok(k),
        _ => Err(format!("{path}: no age identity (AGE-SECRET-KEY-1…) in it")),
    }
}

/// `sy sealed …` (Stage 4 item 15, D207): the persona stores, the slots in a file, and A10's sweep.
fn sealed(args: &[String]) -> (u8, String) {
    use sy_write::sealed::{Store, Value, slots, sweep};
    let pos = positionals(args, &["--key", "--identity", "--sealed"]);
    let dir = match sealed_dir(args) {
        Ok(d) => d,
        Err(e) => return (2, format!("sy sealed: {e}")),
    };
    let store = Store::at(&dir);
    let cmd = pos.first().copied().unwrap_or_default();
    // Making a store, setting a value or opening one is a person's: never an agent's shell.
    if matches!(cmd, "init" | "set" | "remove" | "sweep")
        && let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok())
    {
        return (
            1,
            format!(
                "sy sealed: {sign} is set, so this looks like an agent's shell. Only a person opens or changes sealed facts; run it in your own terminal."
            ),
        );
    }
    let identity = || {
        flag(args, "--identity")
            .ok_or_else(|| "give the key that opens the store: --identity <file>".to_owned())
            .and_then(read_identity)
    };
    let r: Result<String, String> = match (cmd, &pos[1..]) {
        ("init", [persona]) => {
            let keys: Result<Vec<sy_write::keys::Recipient>, String> = args
                .iter()
                .enumerate()
                .filter(|(_, a)| *a == "--key")
                .filter_map(|(i, _)| args.get(i + 1))
                .map(|k| k.parse().map_err(|_| format!("{k}: not an age public key (age1…)")))
                .collect();
            keys.and_then(|k| store.init(persona, &k)).map(|i| {
                format!(
                    "Made {persona}'s sealed store in {}, opened by {} key(s). Set a value with: sy sealed set {persona} <node.field> --identity <key file>",
                    dir.display(),
                    args.iter().filter(|a| *a == "--key").count()
                ) + &format!("\nIts persona key: {}", i.recipient)
            })
        }
        ("set", [persona, slot]) => identity().and_then(|key| {
            let mut value = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut value)
                .map_err(|e| e.to_string())?;
            let mut o = store.open(persona, &key)?;
            let v = Value::new(value.trim().to_owned());
            zeroize::Zeroize::zeroize(&mut value);
            o.set(slot, v)?;
            o.save(&store)?;
            Ok(format!("Set {slot} in {persona}'s store. The value isn't shown."))
        }),
        ("remove", [persona, slot]) => identity().and_then(|key| {
            let mut o = store.open(persona, &key)?;
            if !o.remove(slot) {
                return Err(format!("{slot} isn't in {persona}'s store"));
            }
            o.save(&store)?;
            Ok(format!("Removed {slot} from {persona}'s store."))
        }),
        ("list", rest) if rest.len() <= 1 => {
            let personas = match rest.first() {
                Some(p) => vec![(*p).to_owned()],
                None => store.personas(),
            };
            if personas.is_empty() {
                Ok(format!("No sealed stores in {}.", dir.display()))
            } else {
                personas
                    .iter()
                    .map(|p| {
                        store.index(p).map(|i| {
                            format!(
                                "{p}: {} slot(s){}",
                                i.slots.len(),
                                i.slots.iter().map(|s| format!("\n  {s}")).collect::<String>()
                            )
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(|v| v.join("\n"))
            }
        }
        ("slots", [file]) => std::fs::read_to_string(file)
            .map_err(|e| format!("{file}: {e}"))
            .map(|t| {
                let found = slots(&t);
                if found.is_empty() {
                    format!("No sealed slots in {file}.")
                } else {
                    found
                        .iter()
                        .map(|s| format!("{file}:{}: {} shows {}", s.line, s.slot, s.stand_in))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            }),
        ("sweep", [ws]) => identity().and_then(|key| {
            let mut values = vec![];
            for p in store.personas() {
                values.extend(store.open(&p, &key)?.values());
            }
            let out = std::process::Command::new("git")
                .args(["-C", ws, "ls-files", "-z"])
                .output()
                .map_err(|e| format!("git: {e}"))?;
            let files: Vec<(String, String)> = String::from_utf8_lossy(&out.stdout)
                .split('\0')
                .filter(|f| !f.is_empty())
                .filter_map(|f| {
                    let t = std::fs::read_to_string(std::path::Path::new(ws).join(f)).ok()?;
                    Some((f.to_owned(), t))
                })
                .collect();
            let hits = sweep(&files, &values);
            if hits.is_empty() {
                Ok(format!(
                    "No sealed value in any of the {} files git tracks in {ws}.",
                    files.len()
                ))
            } else {
                Err(hits
                    .iter()
                    .map(|(f, l, s)| format!("{f}:{l}: {s}'s sealed value is in plain text"))
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
        }),
        _ => return (
            2,
            "sy sealed: init <persona> --key <age1…>, set|remove <persona> <node.field> --identity <file>, list [<persona>], slots <file>, or sweep <workspace> --identity <file>. Run 'sy --help'.".to_owned(),
        ),
    };
    match r {
        Ok(t) => (0, t),
        Err(e) => (1, format!("sy sealed: {e}")),
    }
}

/// A word quoted for a POSIX shell when it needs it.
fn shell_word(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-~:".contains(c))
    {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// `sy access hosted [--done <item> | --on <item>] [--json]` (Stage 4 item 13, D200): the
/// checklist for what signs in on a vendor's servers, out of the gateway's reach.
fn access_hosted(args: &[String]) -> (u8, String) {
    use sy_access::hosted;
    let Ok(access) = access_dir(args) else {
        return (2, "sy access hosted: no data folder".to_owned());
    };
    let today = chrono::Utc::now().date_naive().to_string();
    let mark = flag(args, "--done")
        .map(|k| {
            (
                k,
                if k.starts_with("connector:") {
                    Some("off")
                } else {
                    None
                },
            )
        })
        .or_else(|| flag(args, "--on").map(|k| (k, Some("on"))));
    if let Some((key, state)) = mark {
        // A record says a person looked at a vendor's settings; an agent can't have.
        if let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok()) {
            return (
                1,
                format!(
                    "sy access hosted: {sign} is set, so this looks like an agent's shell. Only a person records a check; run it in your own terminal."
                ),
            );
        }
        if state == Some("on") && !key.starts_with("connector:") {
            return (
                2,
                format!("sy access hosted: --on is for a connector, and {key} isn't one"),
            );
        }
        if let Err(e) = hosted::record(&access, key, &today, state) {
            return (1, format!("sy access hosted: {e}"));
        }
    }
    let h = match hosted::load(&access) {
        Ok(h) => h,
        Err(e) => return (1, format!("sy access hosted: {e}")),
    };
    let policy = sy_access::daemon::load_policy(&access).ok();
    let services = policy
        .as_ref()
        .map(|p| hosted::routed_services(&access, p))
        .unwrap_or_default();
    let day = hosted::day(&today).unwrap_or_default();
    let items = hosted::checklist(
        policy.as_ref(),
        &h,
        &hosted::load_checks(&access),
        &services,
        day,
    );
    if let Some((key, _)) = mark
        && !items.iter().any(|i| i.key == key)
    {
        return (
            1,
            format!("sy access hosted: recorded {key}, but it isn't on the checklist (a typo?)"),
        );
    }
    if args.iter().any(|a| a == "--json") {
        return (0, serde_json::to_string_pretty(&items).unwrap_or_default());
    }
    let mut out = vec![];
    if let Some((key, _)) = mark {
        out.push(format!("Recorded {key} as checked today ({today})."));
    }
    if items.is_empty() {
        out.push(format!(
            "Nothing to check: the policy routes no services through the gateway, and {} lists no cloud environments.",
            hosted::file(&access).display()
        ));
        return (0, out.join("\n"));
    }
    out.push(
        "Hosted surfaces sign in on the vendor's servers, out of Synapse's reach, so they're checked by hand:"
            .to_owned(),
    );
    for i in &items {
        let state = match i.state {
            hosted::State::Ok => format!(
                "checked {}, next by {}",
                i.checked.as_deref().unwrap_or("?"),
                i.due
            ),
            hosted::State::Due => match &i.checked {
                Some(c) => format!("due: last checked {c}"),
                None => "due: never checked".to_owned(),
            },
            hosted::State::Problem => "needs a fix".to_owned(),
        };
        out.push(format!("  [{state}] {}", i.title));
        out.push(format!("      where: {}", i.look));
        for r in &i.repos {
            out.push(format!(
                "      {}: {}{}; needs {}{}",
                r.repo,
                r.persona,
                match &r.identity {
                    Some(id) => format!(
                        ", as {id}{}",
                        r.account
                            .as_ref()
                            .map(|a| format!(" ({a})"))
                            .unwrap_or_default()
                    ),
                    None if policy.is_some() => " (no rule covers it)".to_owned(),
                    None => String::new(),
                },
                r.needs,
                match r.reached {
                    Some(true) => ", reached",
                    Some(false) => ", NOT reached",
                    None => "",
                }
            ));
        }
        if i.repos
            .iter()
            .map(|r| &r.persona)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 1
        {
            out.push(
                "      A mixed environment is allowed (D145): each repo keeps its own account and rules."
                    .to_owned(),
            );
        }
        for p in &i.problems {
            out.push(format!("      problem: {p}"));
        }
        out.push(format!(
            "      record it: sy access hosted --done {}",
            shell_word(&i.key)
        ));
    }
    if h.environments.is_empty() {
        out.push(format!(
            "List each cloud environment (its repos and the accounts its GitHub connection reaches) in {} to check it too.",
            hosted::file(&access).display()
        ));
    }
    (0, out.join("\n"))
}

/// `sy git-credential get|store|erase` (Stage 4 item 8): git's door. git writes the request on
/// stdin; the answer goes to stdout and is wiped. A refusal is `quit=1` and a sentence on stderr.
fn git_credential(args: &[String]) -> (u8, String) {
    use std::io::{Read, Write};
    // git appends the operation after the helper's own arguments (`… --access <dir> get`).
    let op = positionals(args, &["--access"])
        .first()
        .copied()
        .unwrap_or_default();
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let (Ok(cwd), Ok(data)) = (std::env::current_dir(), access_dir(args)) else {
        return (0, "quit=1".to_owned());
    };
    let (mut out, err) = sy_access::doors::git_credential(op, &input, &cwd, &data);
    let _ = std::io::stdout().write_all(out.as_bytes());
    let _ = std::io::stdout().flush();
    zeroize::Zeroize::zeroize(&mut out);
    eprint!("{err}");
    (0, String::new())
}

/// Whether `sy` sits in cargo's build output (`…/target/debug/sy`, `…/target/release/sy`): a copy
/// every `cargo build` rewrites, which the access process then refuses until it is registered again.
fn in_build_output(sy: &std::path::Path) -> bool {
    let parts: Vec<&std::ffi::OsStr> = sy.components().map(|c| c.as_os_str()).collect();
    parts
        .windows(2)
        .any(|w| w[0] == "target" && (w[1] == "debug" || w[1] == "release"))
}

/// What `sy access surfaces` says when the entries would run a `sy` from the build output.
const BUILD_OUTPUT_NOTE: &str = "Note: this `sy` is build output. Every `cargo build` changes it, and the access process then refuses it until you register it again. The installed app carries its own `sy` beside its service, which changes only when you install a build: to use that one, run its `access surfaces --apply` instead (the app's Settings → Agent apps shows the whole command).";

/// `sy mcp <service>` (Stage 4 item 12): the gateway's relay. An agent app starts it like any
/// local MCP server; it asks the access process to open the service for this folder's repo, then
/// passes lines between the app (stdin, stdout) and the access process, which holds the token
/// and talks to the real server. A refusal goes to stderr and, since an agent app hides that, to
/// the app: the relay stays up, offers the tools it last saw, answers each call with the fix, and
/// connects on its own once access is back ([`sy_access::relay::serve`]).
/// `sy linear-mirror <call>` (L8.12): one of Warpcore's five Linear mirror calls, its params as
/// JSON on stdin and its answer as JSON on stdout. The access process holds the Linear app token
/// and makes the request; `sy` only carries the call, so the token never reaches the caller.
/// Synapse's service runs it for Warpcore (`linear.<call>`, and `POST /v1/linear/<call>`).
fn linear_mirror(args: &[String]) -> (u8, String) {
    #[cfg(unix)]
    {
        use std::io::Read;
        let Some(call) = args.first().filter(|a| !a.starts_with("--")) else {
            return (
                2,
                "sy linear-mirror <call> (params as JSON on stdin)".to_owned(),
            );
        };
        let Ok(data) = access_dir(args) else {
            return (1, "sy linear-mirror: no data folder".to_owned());
        };
        let mut text = String::new();
        if std::io::stdin()
            .take(64 * 1024)
            .read_to_string(&mut text)
            .is_err()
        {
            return (1, "sy linear-mirror: couldn't read stdin".to_owned());
        }
        let params: serde_json::Value =
            match serde_json::from_str(if text.trim().is_empty() { "{}" } else { &text }) {
                Ok(v) => v,
                Err(_) => return (2, "sy linear-mirror: stdin isn't JSON".to_owned()),
            };
        let answer =
            sy_access::client::Client::connect(&data, "linear-mirror").and_then(|mut c| {
                c.call(
                    "linear.mirror",
                    serde_json::json!({"call": call, "params": params}),
                )
            });
        match answer {
            Ok(v) => (0, v.to_string()),
            Err(e) => {
                eprintln!("sy linear-mirror: {e}");
                (1, String::new())
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = args;
        (
            1,
            "sy linear-mirror runs on the Mac, beside the access process".to_owned(),
        )
    }
}

fn mcp_relay(args: &[String]) -> (u8, String) {
    #[cfg(unix)]
    {
        use std::io::{BufRead, IsTerminal};
        let Some(service) = args.first().filter(|a| !a.starts_with("--")) else {
            return (2, "sy mcp <service>".to_owned());
        };
        let (Ok(cwd), Ok(data)) = (std::env::current_dir(), access_dir(args)) else {
            return (1, "sy mcp: no working folder or data folder".to_owned());
        };
        let remotes = sy_access::policy::remotes_in(&cwd).unwrap_or_default();
        let surface = flag(args, "--surface").unwrap_or("mcp").to_owned();
        // A person at a terminal gets the refusal and the prompt back, as before. An agent app's
        // relay stays up when refused, and connects once access is back.
        let mut first = None;
        if std::io::stdin().is_terminal() {
            match sy_access::relay::open(&data, service, &remotes, &cwd, &surface) {
                Ok(c) => first = Some(c),
                Err(r) => {
                    eprintln!("{}", r.line(service));
                    return (1, String::new());
                }
            }
        }
        // One session of the relay, on the app's lines. Returns whether it was ever open.
        let (svc, d) = (service.clone(), data.clone());
        let session = move |mut first: Option<sy_access::client::Client>,
                            app: std::sync::mpsc::Receiver<String>,
                            out: &mut dyn std::io::Write| {
            sy_access::relay::serve(sy_access::relay::Serve {
                service: &svc,
                open: Box::new(|| match first.take() {
                    Some(c) => Ok(c.into()),
                    None => {
                        sy_access::relay::open(&d, &svc, &remotes, &cwd, &surface).map(Into::into)
                    }
                }),
                app,
                out,
                cache: sy_access::relay::ToolCache::beside(&d, &svc),
                backoff: sy_access::relay::backoff,
                note: Box::new(|l: &str| eprintln!("{l}")),
            })
        };
        if !std::io::stdin().is_terminal() {
            // A chat whose project doesn't list this server gets it when it asks (D295).
            let known: Vec<std::path::PathBuf> = sy_access::workspaces::load(&data)
                .unwrap_or_default()
                .into_iter()
                .map(|w| w.path)
                .collect();
            let name = sy_access::surfaces::name(service);
            if let tool_lists::Start::Wait(about) =
                tool_lists::decide(&name, &known, &tool_lists::chat_folders())
            {
                standby::serve(
                    &name,
                    &about.unwrap_or_else(|| format!("The {service} account Synapse connects.")),
                    standby::stdin_lines(),
                    std::io::stdout().lock(),
                    std::sync::Arc::new(move |app, mut out| {
                        session(None, app, &mut out);
                        Ok(())
                    }),
                );
                return (0, String::new());
            }
        }
        let (tx, app) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let opened = session(first, app, &mut std::io::stdout().lock());
        // Never opened in the whole session is still a refusal.
        (u8::from(!opened), String::new())
    }
    #[cfg(not(unix))]
    {
        let _ = args;
        (
            1,
            "sy mcp: the access process isn't built for Windows yet (item 17)".to_owned(),
        )
    }
}

/// `sy gh [--shim-dir <dir>] -- <gh args>` (Stage 4 item 8): the `gh` stand-in. It asks the access
/// process, then runs the real gh with `GH_TOKEN` set for that process only. A refusal runs nothing.
fn gh_door(args: &[String]) -> (u8, String) {
    let split = args.iter().position(|a| a == "--").map_or(0, |i| i + 1);
    let (own, gh_args) = args.split_at(split);
    let shim = flag(own, "--shim-dir").map(std::path::PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let Some(real) = sy_access::doors::real_gh(&path, shim.as_deref()) else {
        return (1, "sy gh: the real gh isn't on PATH".to_owned());
    };
    let (Ok(cwd), Ok(data)) = (std::env::current_dir(), access_dir(own)) else {
        return (1, "sy gh: no working folder or data folder".to_owned());
    };
    let token = match sy_access::doors::gh_shim(gh_args, &cwd, &data) {
        Ok(t) => t,
        Err(refusal) => return (1, refusal),
    };
    let mut cmd = std::process::Command::new(real);
    cmd.args(gh_args);
    if let Some(t) = &token {
        cmd.env("GH_TOKEN", t.expose());
    }
    match cmd.status() {
        Ok(s) => (
            u8::try_from(s.code().unwrap_or(1)).unwrap_or(1),
            String::new(),
        ),
        Err(e) => (1, format!("sy gh: {e}")),
    }
}

/// `sy status` and `sy doctor` (Stage 4 item 5): Watch's checks of this device. Status is one
/// line per problem; doctor adds each fix and what was and wasn't looked at. Both only look.
fn watch(cmd: &str, args: &[String]) -> (u8, String) {
    use sy_access::watch::{self, Level, Probe};
    let json = args.iter().any(|a| a == "--json");
    let mut repos: Vec<std::path::PathBuf> = args
        .iter()
        .zip(args.iter().skip(1))
        .filter(|(a, _)| *a == "--repo")
        .map(|(_, v)| std::path::PathBuf::from(v))
        .collect();
    if repos.is_empty()
        && let Ok(here) = std::env::current_dir()
        && sy_access::policy::remotes_in(&here).is_ok_and(|r| !r.is_empty())
    {
        repos.push(here);
    }
    let run = watch::run_real;
    let read = watch::read_real;
    let mut probe = Probe::device(&run, &read, repos);
    if let Some(dir) = flag(args, "--access") {
        probe.access = Some(std::path::PathBuf::from(dir));
    }
    let report = watch::run(&probe);
    let serious = report.findings.iter().any(|f| f.level <= Level::High);
    let code = u8::from(serious);
    if json {
        return (
            code,
            serde_json::to_string_pretty(&report).unwrap_or_default(),
        );
    }
    let mut out = vec![];
    if report.findings.is_empty() {
        out.push(format!(
            "Nothing wrong: {} check(s) looked.",
            report.ran.len()
        ));
    }
    for f in &report.findings {
        let level = format!("{:?}", f.level).to_lowercase();
        out.push(format!("[{level}] {}", f.summary));
        if cmd == "doctor" {
            out.push(format!("         fix: {}", f.fix));
        }
    }
    if cmd == "doctor" {
        out.push(format!("Looked at: {}", report.ran.join(", ")));
        for s in &report.skipped {
            out.push(format!("Not checked: {s}"));
        }
    } else if !report.findings.is_empty() {
        out.push("Run `sy doctor` for the fixes.".to_owned());
    }
    (code, out.join("\n"))
}

/// `sy access check|explain <policy.toml>` (Stage 4 item 3): the policy checker and the rule
/// tester, from the command line. Neither reads or hands out a credential.
fn access_policy(cmd: &str, path: &std::path::Path, args: &[String], json: bool) -> (u8, String) {
    use sy_access::engine::{Request, Target, decide};
    use sy_access::policy::{Policy, Severity, remotes_in};
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return (2, format!("sy access {cmd}: {}: {e}", path.display())),
    };
    let policy = match Policy::parse(&text) {
        Ok(p) => p,
        Err(e) => {
            return (
                1,
                format!(
                    "sy access {cmd}: {} doesn't read as a v1 policy: {e}",
                    path.display()
                ),
            );
        }
    };
    if cmd == "check" {
        let problems = policy.check();
        let errors = problems
            .iter()
            .filter(|p| p.severity == Severity::Error)
            .count();
        let code = u8::from(errors > 0);
        if json {
            return (
                code,
                serde_json::to_string_pretty(&problems).unwrap_or_default(),
            );
        }
        if problems.is_empty() {
            return (0, format!("{}: clean", path.display()));
        }
        let mut out: Vec<String> = problems
            .iter()
            .map(|p| {
                format!(
                    "[{}] {}",
                    if p.severity == Severity::Error {
                        "error"
                    } else {
                        "warning"
                    },
                    p.message
                )
            })
            .collect();
        out.push(format!(
            "{errors} error(s), {} warning(s){}",
            problems.len() - errors,
            if errors > 0 {
                "; fix the errors before saving"
            } else {
                ""
            }
        ));
        return (code, out.join("\n"));
    }
    // explain: what is asked for, from where, on which device.
    let target = match (
        flag(args, "--url"),
        flag(args, "--service"),
        args.iter().any(|a| a == "--default"),
    ) {
        (Some(u), None, false) => Target::Repo(u.to_owned()),
        (None, Some(s), false) => Target::Service(s.to_owned()),
        (None, None, true) => Target::Default,
        _ => {
            return (
                2,
                "sy access explain: name one of --url <repo URL>, --service <name> or --default."
                    .to_owned(),
            );
        }
    };
    let mut remotes: Vec<String> = args
        .iter()
        .zip(args.iter().skip(1))
        .filter(|(a, _)| *a == "--remote")
        .map(|(_, v)| v.clone())
        .collect();
    if let Some(dir) = flag(args, "--repo") {
        match remotes_in(std::path::Path::new(dir)) {
            Ok(r) => remotes.extend(r),
            Err(e) => return (2, format!("sy access explain: {e}")),
        }
    }
    let device = match flag(args, "--device") {
        Some(d) => d.to_owned(),
        None => {
            let host = std::process::Command::new("hostname")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                .unwrap_or_default();
            match policy.device_by_hostname(&host) {
                Some(d) => d.id.clone(),
                None => {
                    return (
                        2,
                        format!(
                            "sy access explain: no device in the policy has the hostname {host:?}; name one with --device."
                        ),
                    );
                }
            }
        }
    };
    let req = Request {
        target,
        remotes,
        device,
        surface: flag(args, "--surface").map(str::to_owned),
        as_identity: flag(args, "--as").map(str::to_owned),
    };
    render_decision(&decide(&policy, &req), json)
}

/// A decision, step by step, for `sy access explain` and `sy explain`: exit 0 when released.
fn render_decision(d: &sy_access::engine::Decision, json: bool) -> (u8, String) {
    use sy_access::engine::Outcome;
    let code = u8::from(d.released().is_none());
    if json {
        return (code, serde_json::to_string_pretty(d).unwrap_or_default());
    }
    let mut out: Vec<String> = d
        .steps
        .iter()
        .map(|s| format!("  {:<9} {}", s.step, s.detail))
        .collect();
    out.push(match &d.outcome {
        Outcome::Release {
            identity,
            presence,
            overridden,
            ..
        } => format!(
            "Released: {identity}{}{}. No credential is handed out by explain.",
            if *presence { ", after presence" } else { "" },
            if *overridden {
                " (override, logged)"
            } else {
                ""
            }
        ),
        Outcome::Refuse { reason, fix, wall } => format!(
            "Refused{}: {reason}. {}{}.",
            wall.map(|w| format!(" by a wall ({})", w.sentence()))
                .unwrap_or_default(),
            fix.get(..1).unwrap_or_default().to_uppercase(),
            fix.get(1..).unwrap_or_default()
        ),
    });
    (code, out.join("\n"))
}

/// `sy explain` (Stage 4, item 8): which identity the access process would give here, and why,
/// from its own policy and this device, with its own rules on top (D110). It reads the policy
/// file only: nothing is handed out, nothing is logged, and the process needn't be running.
fn explain(args: &[String]) -> (u8, String) {
    use sy_access::engine::{Request, Step, Target, decide_in};
    let Ok(data) = access_dir(args) else {
        return (2, "sy explain: no data folder".to_owned());
    };
    let policy = match sy_access::daemon::load_policy(&data) {
        Ok(p) => p,
        Err(e) => return (2, format!("sy explain: {e}")),
    };
    let device = match flag(args, "--device") {
        Some(d) => d.to_owned(),
        None => {
            let host = sy_access::run::hostname();
            match sy_access::watch::device_id(&policy, &host) {
                Some(d) => d,
                None => {
                    return (
                        2,
                        format!(
                            "sy explain: no device in the access policy has this machine's hostname ({host}); name one with --device."
                        ),
                    );
                }
            }
        }
    };
    let pos = positionals(args, &["--access", "--service", "--device"]);
    let named = pos.first().copied();
    let is_url = |s: &str| s.contains("://") || (s.contains('@') && s.contains(':'));
    let here = std::env::current_dir().unwrap_or_default();
    let (target, remotes, at) = match (
        named,
        flag(args, "--service"),
        args.iter().any(|a| a == "--default"),
    ) {
        (None, Some(s), false) => (Target::Service(s.to_owned()), vec![], Some(here)),
        (None, None, true) => (Target::Default, vec![], Some(here)),
        (Some(u), None, false) if is_url(u) => {
            (Target::Repo(u.to_owned()), vec![u.to_owned()], None)
        }
        (folder, None, false) => {
            let dir = folder.map_or(here, std::path::PathBuf::from);
            let remotes = match sy_access::policy::remotes_in(&dir) {
                Ok(r) => r,
                Err(e) => return (2, format!("sy explain: {e}")),
            };
            match remotes.first() {
                Some(r) => (Target::Repo(r.clone()), remotes, Some(dir)),
                None => (Target::Default, remotes, Some(dir)),
            }
        }
        _ => {
            return (
                2,
                "sy explain: name a repo URL or folder, --service <name>, or --default; one of them."
                    .to_owned(),
            );
        }
    };
    let workspace = match at
        .map(|f| sy_access::workspaces::class_of(&data, &f))
        .transpose()
    {
        Ok(c) => c.flatten(),
        Err(e) => return (2, format!("sy explain: {e}")),
    };
    let mut d = decide_in(
        &policy,
        &Request {
            target,
            remotes,
            device,
            surface: Some("terminal".into()),
            as_identity: None,
        },
        workspace.as_deref(),
    );
    if let Some(reason) = d
        .released()
        .and_then(|id| sy_access::daemon::d110(&policy, id))
    {
        d.steps.push(Step {
            step: "refuse",
            detail: reason.clone(),
        });
        d.outcome = sy_access::engine::Outcome::Refuse {
            reason,
            fix: "use a personal identity here for now; employer identities wait for signed builds"
                .into(),
            wall: None,
        };
    }
    render_decision(&d, json_flag(args))
}

fn json_flag(args: &[String]) -> bool {
    args.iter().any(|a| a == "--json")
}

/// `sy ssh` (Stage 4, item 8): git's SSH command for the hosts the rules route. It offers only
/// the key of the identity the access process gives this repo; a refusal runs nothing.
fn ssh_door(args: &[String]) -> (u8, String) {
    use sy_access::ssh;
    let g = match ssh::parse(args) {
        Ok(g) => g,
        Err(e) => return (2, format!("sy ssh: {e}")),
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let Some(real) = ssh::real_ssh(&path) else {
        return (1, "sy ssh: the real ssh isn't on PATH".to_owned());
    };
    let status = |cmd: &mut std::process::Command| match cmd.status() {
        Ok(s) => (
            u8::try_from(s.code().unwrap_or(1)).unwrap_or(1),
            String::new(),
        ),
        Err(e) => (1, format!("sy ssh: {e}")),
    };
    let mut probe = std::process::Command::new(&real);
    probe.arg("-G");
    if let Some(p) = &g.port {
        probe.args(["-p", p]);
    }
    probe.arg(&g.destination);
    if g.command.is_none() {
        // git's check that this is OpenSSH: ssh prints its settings and connects to nothing.
        return status(&mut probe);
    }
    let (Ok(cwd), Ok(data)) = (std::env::current_dir(), access_dir(&[])) else {
        return (1, "sy ssh: no working folder or data folder".to_owned());
    };
    let settings = probe
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    // A key kept in the vault (D209) signs through the access process's own agent session.
    let used = match ssh::key_for(&g, &cwd, &data) {
        Ok(u) => u,
        Err(refusal) => return (1, format!("sy ssh: refused: {refusal}")),
    };
    let carried = ssh::carried(&settings, g.port.is_some());
    status(std::process::Command::new(&real).args(ssh::command(
        &g,
        &used.key,
        &carried,
        used.agent.as_deref(),
    )))
}

/// `sy run -- <command>` (Stage 4, item 8): the command runs with each `sy://<identity>/token`
/// in its environment replaced by that identity's token, when the rules give that identity here.
/// One refusal and the command doesn't run.
fn run_door(args: &[String]) -> (u8, String) {
    let Some(split) = args.iter().position(|a| a == "--") else {
        return (2, "sy run -- <command> [args]".to_owned());
    };
    let (own, cmd) = (&args[..split], &args[split + 1..]);
    let Some((program, rest)) = cmd.split_first() else {
        return (2, "sy run -- <command> [args]".to_owned());
    };
    let vars: Vec<(String, String)> = std::env::vars().collect();
    let refs = match sy_access::run::references(&vars) {
        Ok(r) => r,
        Err(e) => return (2, format!("sy run: {e}")),
    };
    let (Ok(cwd), Ok(data)) = (std::env::current_dir(), access_dir(own)) else {
        return (1, "sy run: no working folder or data folder".to_owned());
    };
    let values = match sy_access::run::resolve(&data, &sy_access::run::hostname(), &cwd, &refs) {
        Ok(v) => v,
        Err(e) => return (1, format!("sy run: refused: {e}. Nothing ran.")),
    };
    let mut c = std::process::Command::new(program);
    c.args(rest);
    for (var, token) in &values {
        c.env(var, token.expose());
    }
    match c.status() {
        Ok(s) => (
            u8::try_from(s.code().unwrap_or(1)).unwrap_or(1),
            String::new(),
        ),
        Err(e) => (1, format!("sy run: {program}: {e}")),
    }
}

/// `sy as <identity> -- <command>` (D211): hands over to `sy-access as`, the admin CLI, which
/// asks the access process for the override (presence each time, logged, never across a wall).
/// `sy` itself stays a helper, so it never holds the override.
fn as_door(args: &[String]) -> (u8, String) {
    if args.is_empty() || !args.iter().any(|a| a == "--") {
        return (2, "sy as <identity> -- <command> [args]".to_owned());
    }
    // Beside this program first (an install puts them together), then on PATH.
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("sy-access")))
        .filter(|p| p.is_file());
    let program = beside.unwrap_or_else(|| std::path::PathBuf::from("sy-access"));
    match std::process::Command::new(&program)
        .arg("as")
        .args(args)
        .status()
    {
        Ok(s) => (
            u8::try_from(s.code().unwrap_or(1)).unwrap_or(1),
            String::new(),
        ),
        Err(e) => (
            1,
            format!(
                "sy as: {} couldn't be started ({e}). Install the access process (sy-access) beside sy.",
                program.display()
            ),
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (code, text) = run(&args);
    if text.is_empty() {
        // The command already printed its report.
    } else if code == 0 {
        println!("{text}");
    } else {
        eprintln!("{text}");
    }
    ExitCode::from(code)
}

/// `sy directions show|check|propose <workspace>` (Stage L item L3.4): an item's read path, the
/// route files' hash check (X8), and a proposal for the route files, from the one index read in
/// memory with the workspace's own dialect.
fn directions_cmd(args: &[String]) -> (u8, String) {
    use sy_direct::directions::{self, routes};
    let Some((sub, rest)) = args.split_first() else {
        return (
            2,
            "sy directions: show, check or propose. Run 'sy --help'.".to_owned(),
        );
    };
    let json = rest.iter().any(|a| a == "--json");
    let Some(root) = rest.first().filter(|a| !a.starts_with("--")) else {
        return (
            2,
            "sy directions: name the workspace folder. Run 'sy --help'.".to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    let (dialect, _) = sy_index::Dialects::builtin().detect(root);
    let read = sy_index::Index::open_in_memory(root, dialect).and_then(|mut ix| {
        ix.refresh()?;
        ix.sync_items(None)?;
        Ok((
            ix.items(&sy_index::ItemQuery::default())?,
            ix.files()?,
            ix.paths()?,
        ))
    });
    let (items, files, paths) = match read {
        Ok(x) => x,
        Err(e) => return (1, format!("sy directions: {e}")),
    };
    let router = sy_route::Router::load(root);
    let inputs = || directions::Inputs {
        root,
        items: &items,
        files: &files,
        router: &router,
    };
    match sub.as_str() {
        "show" => {
            let request = flag(rest, "--request");
            let item = rest
                .get(1)
                .filter(|a| !a.starts_with("--"))
                .map(String::as_str);
            let d = match (item, request) {
                (Some(i), None) => directions::for_item(inputs(), i, &now()),
                (None, Some(q)) => directions::for_request(inputs(), q, &now()),
                _ => {
                    return (
                        2,
                        "sy directions show: name an item or give --request, not both".to_owned(),
                    );
                }
            };
            let d = match d {
                Ok(d) => d,
                Err(e) => return (1, format!("sy directions: {e}")),
            };
            if json {
                return (0, serde_json::to_string_pretty(&d).unwrap_or_default());
            }
            let mut out = format!("Directions for {}:\n", d.direction.item.path);
            for (n, s) in d.direction.steps.iter().enumerate() {
                let depth = serde_json::to_value(s.depth).unwrap_or_default();
                out.push_str(&format!(
                    "{}. {} [{}] about {} tokens — {}\n",
                    n + 1,
                    s.path,
                    depth.as_str().unwrap_or_default(),
                    s.tokens.unwrap_or(0),
                    s.why.as_deref().unwrap_or("")
                ));
                if let Some(t) = d.summaries.get(&s.path) {
                    for line in t.lines() {
                        out.push_str(&format!("     {line}\n"));
                    }
                }
            }
            if !d.missing.is_empty() {
                out.push_str(&format!(
                    "Named but not in the workspace: {}\n",
                    d.missing.join(", ")
                ));
            }
            out.push_str(&format!("About {} tokens in all.", d.direction.tokens()));
            (0, out)
        }
        "check" => {
            let v = routes::verify(root, &paths);
            let code = u8::from(v.fails());
            if json {
                let mut j = serde_json::to_value(&v).unwrap_or_default();
                j["fails"] = serde_json::json!(v.fails());
                return (code, serde_json::to_string_pretty(&j).unwrap_or_default());
            }
            let mut out = String::new();
            for p in &v.problems {
                out.push_str(&format!("! {}: {}\n", p.file, p.why));
            }
            for d in &v.stale {
                out.push_str(&format!("stale  {}  ({})\n", d.item, d.file));
                for s in &d.steps {
                    let fault = serde_json::to_value(s.fault).unwrap_or_default();
                    out.push_str(&format!(
                        "  {:<8} {}\n",
                        fault.as_str().unwrap_or_default(),
                        s.path
                    ));
                }
            }
            out.push_str(&format!(
                "{} route files, {} directions, {} steps; {} stale",
                v.files.len(),
                v.directions,
                v.steps,
                v.stale.len()
            ));
            if code == 1 {
                out.push_str("\nThe check fails: a direction would send an agent to the wrong place. Run 'sy directions propose'.");
            }
            (code, out)
        }
        "propose" => {
            let only: Vec<String> = rest
                .iter()
                .enumerate()
                .filter(|(_, a)| *a == "--folder")
                .filter_map(|(i, _)| rest.get(i + 1).cloned())
                .collect();
            let only = (!only.is_empty()).then_some(only);
            match routes::propose(inputs(), &paths, only.as_deref(), &now()) {
                Ok(Some(p)) => save_and_show("directions", rest, &p, json),
                Ok(None) => (
                    0,
                    if json {
                        "null".to_owned()
                    } else {
                        "Nothing to change.".to_owned()
                    },
                ),
                Err(e) => (1, format!("sy directions: {e}")),
            }
        }
        other => (
            2,
            format!("sy directions: '{other}' isn't show, check or propose"),
        ),
    }
}

/// `sy summaries list|check|propose <workspace>` (Stage L item L3.3): each folder's summaries
/// file against the one index, read in memory with the workspace's own dialect.
fn summaries_cmd(args: &[String]) -> (u8, String) {
    use sy_direct::summaries::{self, SummaryState};
    let (sub, rest) = match args.split_first() {
        Some((s, r)) => (s.as_str(), r),
        None => {
            return (
                2,
                "sy summaries: list, check or propose. Run 'sy --help'.".to_owned(),
            );
        }
    };
    let json = rest.iter().any(|a| a == "--json");
    let Some(root) = rest.first().filter(|a| !a.starts_with("--")) else {
        return (
            2,
            "sy summaries: name the workspace folder. Run 'sy --help'.".to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    let (dialect, _) = sy_index::Dialects::builtin().detect(root);
    let read = sy_index::Index::open_in_memory(root, dialect).and_then(|mut ix| {
        ix.refresh()?;
        ix.sync_items(None)?;
        Ok((ix.items(&sy_index::ItemQuery::default())?, ix.paths()?))
    });
    let (items, files) = match read {
        Ok(x) => x,
        Err(e) => return (1, format!("sy summaries: {e}")),
    };
    match sub {
        "list" | "check" => {
            let s = summaries::survey(root, &items, &files);
            let code = u8::from(sub == "check" && s.fails());
            if json {
                let v =
                    serde_json::json!({"folders": s.folders, "notes": s.notes, "fails": s.fails()});
                return (code, serde_json::to_string_pretty(&v).unwrap_or_default());
            }
            let mut out = String::new();
            for f in &s.folders {
                out.push_str(&format!(
                    "{}  {} fresh, {} stale, {} missing, {} orphan\n",
                    f.file, f.fresh, f.stale, f.missing, f.orphan
                ));
                for p in &f.problems {
                    out.push_str(&format!("  ! {p}\n"));
                }
                if sub == "list" || !f.is_fresh() {
                    for r in &f.rows {
                        if sub == "check" && r.state == SummaryState::Fresh {
                            continue;
                        }
                        let state = serde_json::to_value(r.state).unwrap_or_default();
                        out.push_str(&format!(
                            "  {:<8} {}  {}\n",
                            state.as_str().unwrap_or_default(),
                            r.item,
                            r.l0.as_deref().unwrap_or("")
                        ));
                    }
                }
            }
            for n in &s.notes {
                out.push_str(&format!("note: {n}\n"));
            }
            out.push_str(&format!(
                "{} fresh, {} stale, {} missing, {} orphan",
                s.count(SummaryState::Fresh),
                s.count(SummaryState::Stale),
                s.count(SummaryState::Missing),
                s.count(SummaryState::Orphan)
            ));
            if code == 1 {
                out.push_str("\nThe check fails: a summary no longer matches its source. Run 'sy summaries propose'.");
            }
            (code, out)
        }
        "propose" => {
            let only: Vec<String> = rest
                .iter()
                .enumerate()
                .filter(|(_, a)| *a == "--folder")
                .filter_map(|(i, _)| rest.get(i + 1).cloned())
                .collect();
            let only = (!only.is_empty()).then_some(only);
            match summaries::propose(root, &items, &files, only.as_deref(), &now()) {
                Ok(Some(p)) => save_and_show("summaries", rest, &p, json),
                Ok(None) => (
                    0,
                    if json {
                        "null".to_owned()
                    } else {
                        "Nothing to change.".to_owned()
                    },
                ),
                Err(e) => (1, format!("sy summaries: {e}")),
            }
        }
        other => (
            2,
            format!("sy summaries: '{other}' isn't list, check or propose"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn a_sy_in_cargos_build_output_is_told_apart_from_an_installed_one() {
        use std::path::Path;
        for built in [
            "/Users/me/Projects/synapse/target/debug/sy",
            "/Users/me/Projects/synapse/target/release/sy",
            "/Users/me/Projects/synapse/.claude/worktrees/w/target/debug/sy",
        ] {
            assert!(super::in_build_output(Path::new(built)), "{built}");
        }
        for installed in [
            "/Users/me/Applications/Synapse.app/Contents/Library/LoginItems/Synapse Service.app/Contents/MacOS/sy",
            "/usr/local/bin/sy",
            "/Users/me/target/sy",
            "/Users/me/debug/target/sy",
        ] {
            assert!(!super::in_build_output(Path::new(installed)), "{installed}");
        }
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn explain_uses_the_access_policy_with_its_own_rules() {
        let d = tempfile::tempdir().unwrap();
        let access = d.path().to_str().unwrap();
        std::fs::write(
            sy_access::daemon::policy_path(d.path()),
            include_str!("../../../docs/stage-4/policy.example.toml"),
        )
        .unwrap();
        let ex = |more: &[&str]| {
            let mut a = vec!["explain", "--access", access];
            a.extend_from_slice(more);
            run(&args(&a))
        };
        let (code, out) = ex(&["--device", "personal-mbp", "git@github.com:snds/app.git"]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Released: gh-personal"), "{out}");
        // The engine would give the employer identity on the work Mac; D110 holds it back.
        let (code, out) = ex(&[
            "--device",
            "work-mbp",
            "https://github.com/acme-employer/app",
        ]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("(D110)"), "{out}");
        let (code, out) = ex(&["--device", "work-mbp", "--service", "linear", "--default"]);
        assert_eq!(code, 2, "{out}");
        // The doors' argument checks.
        assert_eq!(run(&args(&["run", "echo"])).0, 2);
        let (code, out) = run(&args(&[
            "ssh",
            "-i",
            "k",
            "github.com",
            "git-upload-pack 'a/b'",
        ]));
        assert_eq!(code, 2, "{out}");
    }

    /// L5.2: a session's start registers it, shows the notices it hasn't seen, marks them seen,
    /// and carries on without the hub (LS11).
    #[test]
    fn prime_shows_a_notice_once_and_goes_on_without_the_hub() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        let notices = ws.join(".sy/notices");
        std::fs::create_dir_all(&notices).unwrap();
        let mut n: serde_json::Value = serde_json::from_str(include_str!(
            "../../../schemas/v1/examples/notice.valid.json"
        ))
        .unwrap();
        n.as_object_mut().unwrap().remove("seen_by");
        std::fs::write(notices.join("n.json"), n.to_string()).unwrap();
        let git = std::process::Command::new("git")
            .args(["init", "-q"])
            .arg(&ws)
            .status();
        assert!(git.is_ok_and(|s| s.success()));
        let hub = d.path().join("hub");
        let (w, h) = (ws.to_str().unwrap(), hub.to_str().unwrap());
        let prime = |session: &str, store: &str, project: &str| {
            run(&args(&[
                "prime",
                "claude-code",
                w,
                "--session",
                session,
                "--project",
                project,
                "--store",
                store,
                "--dir",
                w,
                "--today",
                "2026-11-16",
            ]))
        };
        let (code, out) = prime("cc-one", h, "warpcore");
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("registered as cc-one"), "{out}");
        assert!(out.contains("newest five entries"), "the notice: {out}");
        let marks = sy_session::seen::marks(&sy_session::registry::Store::at(&hub)).unwrap();
        assert_eq!(marks["split-oversized-baton-warpcore"][0].session, "cc-one");
        let (_, out) = prime("cc-two", h, "warpcore");
        assert!(
            !out.contains("newest five entries"),
            "seen once is cleared: {out}"
        );
        // Out of its scope, never shown.
        let (_, out) = prime("cc-three", h, "other");
        assert!(!out.contains("newest five entries"), "{out}");
        // A hub that can't be read: the notice still shows, and nothing stops.
        let broken = d.path().join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(sy_session::store::DB), "not a database").unwrap();
        let (code, out) = prime("cc-four", broken.to_str().unwrap(), "warpcore");
        assert_eq!(code, 0);
        assert!(
            out.contains("isn't registered with the hub") && out.contains("newest five entries"),
            "{out}"
        );
        // Records that can't be read: a line, still exit 0.
        std::fs::write(notices.join("bad.json"), "{").unwrap();
        let (code, out) = prime("cc-five", h, "warpcore");
        assert_eq!(code, 0);
        assert!(out.contains("can't be read"), "{out}");
        assert_eq!(run(&args(&["prime", "claude-code"])).0, 2);
    }

    #[test]
    fn a_hook_with_no_folder_or_repo_registers_in_the_workspace() {
        // Cursor with no folder open sends no cwd and an empty workspace_roots; the session
        // then belongs to the workspace `sy prime` was given, not the hook's own folder.
        let d = sy_surface::connect::dialect("cursor").unwrap();
        let v = serde_json::json!({"session_id": "c-1", "workspace_roots": []});
        let ws = std::path::Path::new("/w/space");
        assert_eq!(super::hook_begin(d, &v, None, Some(ws)).dir, ws);
        assert_eq!(
            super::hook_begin(d, &v, None, None).dir,
            std::path::Path::new(".")
        );
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        let root = repo.path().to_str().unwrap();
        let v = serde_json::json!({"workspace_roots": [root]});
        assert_eq!(super::hook_begin(d, &v, None, Some(ws)).dir, repo.path());
        // A folder outside any repository (a Codex desktop chat's scratch folder): the workspace.
        let v = serde_json::json!({"cwd": "/no/such/scratch", "workspace_roots": [root]});
        assert_eq!(super::hook_begin(d, &v, None, Some(ws)).dir, ws);
        // A folder in a repository is kept.
        let inside = repo.path().join("sub");
        let v = serde_json::json!({"cwd": inside.to_str().unwrap()});
        assert_eq!(super::hook_begin(d, &v, None, Some(ws)).dir, inside);
        // Without a workspace (`sy sessions hook`), the app's folder is used as given.
        let v = serde_json::json!({"cwd": "/here"});
        assert_eq!(
            super::hook_begin(d, &v, None, None).dir,
            std::path::Path::new("/here")
        );
    }

    #[test]
    fn setup_shows_a_plan_and_only_a_person_applies_it() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().to_str().unwrap();
        let installs = d.path().join("installs");
        let i = installs.to_str().unwrap();
        let (code, out) = run(&args(&[
            "setup",
            "claude-code",
            ws,
            "--installs",
            i,
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["enforced"], true);
        assert!(
            v["prime"]
                .as_str()
                .unwrap()
                .starts_with("sy prime claude-code ")
        );
        assert!(!installs.exists(), "a plan writes nothing");
        let (_, out) = run(&args(&["setup", "cursor", ws, "--installs", i]));
        assert!(out.contains("advised"), "{out}");
        assert_eq!(run(&args(&["setup", "no-such-app", ws])).0, 2);
        if sy_access::install::agent_sign(&|k| std::env::var(k).ok()).is_some() {
            let (code, out) = run(&args(&[
                "setup",
                "claude-code",
                ws,
                "--installs",
                i,
                "--apply",
            ]));
            assert_eq!(code, 1, "{out}");
            assert!(out.contains("agent's shell"), "{out}");
        }
    }

    #[test]
    fn contract_show_and_plan() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        let rec = d.path().join("rec");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(rec.join("session-rules")).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "# Mine\n").unwrap();
        std::fs::write(
            rec.join("session-rules/r.json"),
            include_str!("../../../schemas/v1/examples/session-rule.valid.json"),
        )
        .unwrap();
        let (w, r) = (ws.to_str().unwrap(), rec.to_str().unwrap());
        let db = d.path().join("ix.db");
        let db = db.to_str().unwrap();
        let (code, out) = run(&args(&[
            "contract",
            "show",
            w,
            "--records",
            r,
            "--today",
            "2026-11-16",
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("of 300 tokens") && out.contains("no contract section yet"),
            "{out}"
        );
        let (code, out) = run(&args(&[
            "contract",
            "plan",
            w,
            "--records",
            r,
            "--today",
            "2026-11-16",
            "--db",
            db,
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("Update the contract section in AGENTS.md"),
            "{out}"
        );
        // Without --records it reads the workspace's own records (.sy), here none.
        let (code, out) = run(&args(&["contract", "show", w]));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("No session rule is in force"), "{out}");
        assert_eq!(
            run(&args(&["contract", "show"])).0,
            2,
            "a workspace is required"
        );
        let (code, out) = run(&args(&[
            "contract",
            "show",
            w,
            "--records",
            r,
            "--today",
            "16/11/2026",
        ]));
        assert_eq!(code, 2, "{out}");
    }

    /// L3.8: a rule is added with its ledger row, then reviewed on its end date: retired when
    /// nothing says it holds, renewed under a new row when the evaluator says it does.
    #[test]
    fn rules_add_then_review_retires_or_renews() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(ws.join("06-context")).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "# Mine\n").unwrap();
        settle(&ws.join("AGENTS.md"));
        let w = ws.to_str().unwrap();
        let db = d.path().join("ix.db");
        let db = db.to_str().unwrap();
        let add = |id: &str, pattern: Option<&str>| {
            let mut a = vec![
                "rules",
                "add",
                w,
                id,
                "--text",
                "Keep the Live handoff to five entries.",
                "--budget",
                "20",
                "--scope",
                "project:warpcore",
                "--ends",
                "2026-12-16",
                "--guess",
                "If agents read this, batons stay under 12 KB.",
                "--today",
                "2026-11-16",
                "--device",
                "mbp",
                "--db",
                db,
                "--json",
            ];
            if let Some(p) = pattern {
                a.extend(["--pattern", p]);
            }
            run(&args(&a))
        };
        let apply = |out: &str| {
            let v: serde_json::Value = serde_json::from_str(out).unwrap();
            let id = v["id"].as_str().unwrap().to_owned();
            let (code, out) = run(&args(&["apply", w, &id, "--db", db]));
            assert_eq!(code, 0, "{out}");
            for f in ["AGENTS.md", "06-context/change-ledger.jsonl"] {
                settle(&ws.join(f));
            }
            for e in std::fs::read_dir(ws.join(".sy/session-rules")).unwrap() {
                settle(&e.unwrap().path());
            }
        };
        let (code, out) = add("handoff-five", Some("baton-size"));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains(".sy/session-rules/handoff-five.json")
                && out.contains("06-context/change-ledger.jsonl")
                && out.contains("AGENTS.md"),
            "one proposal holds the record, its ledger row and the section: {out}"
        );
        apply(&out);
        let (code, out) = add("unproven", None);
        assert_eq!(code, 0, "{out}");
        apply(&out);
        assert_eq!(add("unproven", None).0, 1, "an id is used once");
        let agents = std::fs::read_to_string(ws.join("AGENTS.md")).unwrap();
        assert!(
            agents.contains("- In project warpcore: Keep the Live handoff"),
            "{agents}"
        );

        // Mid-term: nothing to review.
        let (code, out) = run(&args(&[
            "rules",
            "review",
            w,
            "--today",
            "2026-11-20",
            "--db",
            db,
        ]));
        assert_eq!((code, out.as_str()), (0, "No session rule needs a review."));

        // On the end date: the repeat test holds (the pattern never came back), so handoff-five
        // renews; unproven has a `none` test, so it retires.
        let (code, out) = run(&args(&[
            "rules",
            "list",
            w,
            "--today",
            "2026-12-16",
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        let list: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(list[0]["id"], "handoff-five");
        assert_eq!(list[0]["review"]["action"], "renew", "{out}");
        assert_eq!(list[1]["review"]["action"], "retire", "{out}");
        let (code, out) = run(&args(&[
            "rules",
            "review",
            w,
            "--today",
            "2026-12-16",
            "--device",
            "mbp",
            "--db",
            db,
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        apply(&out);
        let ledger = std::fs::read_to_string(ws.join("06-context/change-ledger.jsonl")).unwrap();
        let rows: Vec<serde_json::Value> = ledger
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let kinds: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r["kind"].as_str().unwrap(), r["id"].as_str().unwrap()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("change", "handoff-five-2026-12-16"),
                ("change", "unproven-2026-12-16"),
                ("verdict", "handoff-five-2026-12-16"),
                ("verdict", "unproven-2026-12-16"),
                ("change", "handoff-five-2027-01-15"),
            ],
            "the verdicts that decided it, then the renewed term's row"
        );
        let schemas = sy_model::schema::Schemas::load().unwrap();
        assert!(sy_check::changes::problems(&ledger, &schemas).is_empty());
        let (rules, _) = sy_model::notice::load(&ws.join(".sy")).unwrap();
        let by = |id: &str| rules.iter().find(|r| r.id == id).unwrap().clone();
        assert_eq!(by("handoff-five").ends, "2027-01-15");
        assert_eq!(by("unproven").state, sy_model::notice::RuleState::Retired);
        let agents = std::fs::read_to_string(ws.join("AGENTS.md")).unwrap();
        assert!(agents.contains("Keep the Live handoff"), "{agents}");
        // `sy contract` reads the workspace's own records with no --records.
        let (code, out) = run(&args(&[
            "contract",
            "show",
            w,
            "--project",
            "warpcore",
            "--today",
            "2026-12-20",
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("In project warpcore: Keep the Live handoff") && out.contains("in place"),
            "{out}"
        );
    }

    #[test]
    fn version_names_the_model() {
        let (code, out) = run(&args(&["--version"]));
        assert_eq!(code, 0);
        assert!(
            out.starts_with("sy 0.1.0") && out.contains("model 1.0"),
            "{out}"
        );
    }

    #[test]
    fn access_doors_and_surfaces_run_with_no_path() {
        // They take no workspace or policy path; typed bare, as documented, they must not print
        // usage. Without --apply both only read.
        for cmd in ["doors", "surfaces", "hosted"] {
            let (_, out) = run(&args(&["access", cmd]));
            assert!(!out.starts_with("sy access: show"), "{cmd}: {out}");
        }
    }

    #[test]
    fn uninstall_lists_first_and_an_agent_cant_apply() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().to_str().unwrap();
        let (code, out) = run(&args(&["uninstall", "--app-data", data]));
        assert_eq!(code, 0, "{out}");
        // The home folder is the real one: on a computer where the access process starts at
        // login, the plan says it would turn that off.
        assert!(
            out.starts_with("Nothing to undo")
                || out.starts_with("Uninstalling would turn off the access process"),
            "{out}"
        );
        // A recorded write is listed, and the list writes nothing.
        let mcp = d.path().join("mcp.json");
        std::fs::write(&mcp, "{}\n").unwrap();
        std::fs::create_dir_all(d.path().join("access")).unwrap();
        std::fs::write(
            sy_access::surfaces::records_path(&d.path().join("access")),
            serde_json::json!([{
                "path": mcp.display().to_string(), "apps": ["cursor"], "key": "mcpServers",
                "shape": "plain", "entries": {}, "fingerprint": "sha256:x", "backup": null,
                "written_at": "2026-11-08T09:00:00Z"
            }])
            .to_string(),
        )
        .unwrap();
        let (code, out) = run(&args(&["uninstall", "--app-data", data]));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("mcp.json (Synapse's MCP entries"), "{out}");
        assert!(out.contains("sy uninstall --apply"), "{out}");
        // The test runs inside an agent's shell when an agent runs it; otherwise say it is one.
        if sy_access::install::agent_sign(&|k| std::env::var(k).ok()).is_some() {
            let (code, out) = run(&args(&["uninstall", "--app-data", data, "--apply"]));
            assert_eq!(code, 1, "{out}");
            assert!(out.contains("agent's shell"), "{out}");
            assert_eq!(std::fs::read_to_string(&mcp).unwrap(), "{}\n");
        }
    }

    #[test]
    fn no_arguments_prints_help() {
        assert_eq!(run(&[]).0, 0);
    }

    #[test]
    fn index_needs_a_folder_and_a_layout() {
        assert_eq!(run(&args(&["index"])).0, 2);
        assert_eq!(run(&args(&["index", "."])).0, 2);
    }

    #[test]
    fn route_needs_a_folder_and_a_request() {
        assert_eq!(run(&args(&["route"])).0, 2);
        assert_eq!(run(&args(&["route", "."])).0, 2);
        // Nothing loads: skill-loadset.py's exit code 2, with its report printed.
        assert_eq!(
            run(&args(&["route", "/nonexistent-workspace", "audit this"])).0,
            2
        );
    }

    #[test]
    fn routing_test_reports_and_gates() {
        assert_eq!(run(&args(&["routing"])).0, 2);
        assert_eq!(run(&args(&["routing", "test"])).0, 2);
        assert_eq!(
            run(&args(&["routing", "test", "/nonexistent-workspace"])).0,
            2
        );
        let ws = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/t2/minimal");
        let (code, text) = run(&args(&["routing", "test", ws]));
        assert_eq!(code, 0, "{text}");
        assert!(
            text.contains("own triggers reach their skill: 100.0%"),
            "{text}"
        );
        let (code, json) = run(&args(&["routing", "test", ws, "--json"]));
        assert_eq!(code, 0);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["dialect"], "wsx");
        assert!(v["families"]["own-trigger"]["run"].as_u64().unwrap() > 0);
        // A cases file that expects the wrong skill fails the run.
        let dir = tempfile::tempdir().unwrap();
        let cases = dir.path().join("cases.jsonl");
        std::fs::write(
            &cases,
            r#"{"id": "x", "utterance": "nothing routes here", "expect_skills": ["close-out"]}"#,
        )
        .unwrap();
        let (code, text) = run(&args(&[
            "routing",
            "test",
            ws,
            "--cases",
            cases.to_str().unwrap(),
        ]));
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("x: expected skill `close-out`"), "{text}");
    }

    #[test]
    fn routing_test_runs_on_directions_too() {
        // Stage L item L3.5: the directions families join the report (X9, X10, X8).
        let ws = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/t2/minimal");
        let (code, json) = run(&args(&["routing", "test", ws, "--json"]));
        assert_eq!(code, 0, "{json}");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        for fam in ["directions", "directions-request", "tokens"] {
            assert!(v["families"][fam]["run"].as_u64().unwrap() > 0, "{fam}");
            assert_eq!(v["families"][fam]["failed"], 0, "{fam}");
        }
        let t = &v["directions"]["tokens"]["by_skill"];
        assert!(t["call"].as_u64().unwrap() < t["today"].as_u64().unwrap());
        let (code, text) = run(&args(&["routing", "test", ws]));
        assert_eq!(code, 0, "{text}");
        assert!(
            text.contains("tokens to reach every skill: today"),
            "{text}"
        );
        let (_, json) = run(&args(&["routing", "test", ws, "--json", "--no-directions"]));
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v.get("directions").is_none());
        assert!(v["families"].get("directions").is_none());

        // A route file that sends an agent to a moved file fails the run.
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path();
        std::fs::create_dir_all(ws.join("03-skills/a")).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "# Rules\n").unwrap();
        std::fs::write(
            ws.join("03-skills/skills.registry.json"),
            r#"{"skills": {"a": {"tier": "hub", "triggers": ["alpha work"]}}, "load_chains": {"a": ["a"]}}"#,
        )
        .unwrap();
        std::fs::write(ws.join("03-skills/a/SKILL.md"), "---\nname: a\n---\n# A\n").unwrap();
        std::fs::create_dir_all(ws.join("_directions/03-skills")).unwrap();
        std::fs::write(
            ws.join("_directions/03-skills/a.json"),
            format!(
                r#"{{"direction": {{"item": {{"source": "workspace", "path": "03-skills/a"}}, "steps": [{{"path": "03-skills/a/SKILL.md", "hash": "sha256:{}", "depth": "full"}}], "generated": "2026-11-16T10:00:00Z"}}}}"#,
                "0".repeat(64)
            ),
        )
        .unwrap();
        let ws = ws.to_str().unwrap();
        let (code, text) = run(&args(&["routing", "test", ws, "--all"]));
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("route-files"), "{text}");
    }

    #[test]
    fn harness_compile_writes_only_outside_the_workspace() {
        let ws = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/t2/researcher");
        assert_eq!(
            run(&args(&["harness", "compile", ws])).0,
            2,
            "a role is required"
        );
        let (code, out) = run(&args(&[
            "harness",
            "compile",
            ws,
            "--role",
            "ux-researcher",
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("research.finding (core, expert): supply 33% → 100%"),
            "{out}"
        );
        // Not inside the workspace, even in a folder that doesn't exist yet.
        let inside = format!("{ws}/not-yet/plan");
        let (code, out) = run(&args(&[
            "harness",
            "compile",
            ws,
            "--role",
            "ux-researcher",
            "--out",
            &inside,
        ]));
        assert_eq!(code, 1, "{out}");
        assert!(!std::path::Path::new(&format!("{ws}/not-yet")).exists());
        let dir = tempfile::tempdir().unwrap();
        let out_dir = dir.path().join("plan");
        let (code, out) = run(&args(&[
            "harness",
            "compile",
            ws,
            "--role",
            "ux-researcher",
            "--out",
            out_dir.to_str().unwrap(),
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(out_dir.join("supply-plan.json").exists());
        assert!(
            out_dir
                .join("drafts/08-knowledge/research/citations-evidence-sources.md")
                .exists()
        );
        // A folder that already holds something is refused.
        assert_eq!(
            run(&args(&[
                "harness",
                "compile",
                ws,
                "--role",
                "ux-researcher",
                "--out",
                out_dir.to_str().unwrap()
            ]))
            .0,
            1
        );
    }

    #[test]
    fn harness_accept_saves_one_proposal_per_requirement_that_apply_and_undo() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/t2/researcher");
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("ws");
        let copy = std::process::Command::new("cp")
            .args(["-R", src, ws.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(copy.success());
        let ws = ws.to_str().unwrap();
        let db = dir.path().join("index.db");
        let db = db.to_str().unwrap();
        let (code, out) = run(&args(&[
            "harness",
            "accept",
            ws,
            "--role",
            "ux-researcher",
            "--only",
            "r9",
        ]));
        assert_eq!(code, 2, "an unknown requirement: {out}");
        let (code, out) = run(&args(&[
            "harness",
            "accept",
            ws,
            "--role",
            "ux-researcher",
            "--db",
            db,
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        let list: serde_json::Value = serde_json::from_str(&out).unwrap();
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 4, "the researcher's four requirements: {out}");
        let id = list[0]["proposal"]["id"].as_str().unwrap().to_owned();
        let before = std::fs::read_dir(ws).unwrap().count();
        assert_eq!(run(&args(&["apply", ws, &id, "--db", db])).0, 0);
        assert!(
            std::path::Path::new(ws)
                .join("01-frameworks/01-research-operating-model.md")
                .exists()
        );
        assert_eq!(run(&args(&["undo", ws, &id, "--db", db])).0, 0);
        assert!(
            !std::path::Path::new(ws)
                .join("01-frameworks/01-research-operating-model.md")
                .exists()
        );
        assert_eq!(std::fs::read_dir(ws).unwrap().count(), before);
    }

    #[test]
    fn check_needs_a_folder_and_a_layout() {
        assert_eq!(run(&args(&["check"])).0, 2);
        assert_eq!(run(&args(&["check", "."])).0, 2);
    }

    #[test]
    fn tool_needs_a_subcommand_and_names() {
        assert_eq!(run(&args(&["tool"])).0, 2);
        assert_eq!(run(&args(&["tool", "run", "."])).0, 2);
    }

    #[test]
    fn unknown_commands_fail_with_code_2() {
        assert_eq!(run(&args(&["frobnicate"])).0, 2);
    }

    /// Sets a file's modified time a minute back, past the writer's quiet period.
    fn settle(path: &std::path::Path) {
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(then)
            .unwrap();
    }

    #[test]
    fn fix_propose_apply_undo_end_to_end() {
        let ws = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let r = ws.path();
        let note = r.join("notes/a.md");
        let brand = r.join("brand/brand.json");
        std::fs::create_dir_all(r.join("notes")).unwrap();
        std::fs::create_dir_all(r.join("brand")).unwrap();
        std::fs::write(&brand, "{\"id\": \"n-22222222\", \"name\": \"Quokka\"}\n").unwrap();
        let original = "---\r\nid: n-33333333\r\ndraft: yes\r\n---\r\nThe app is <!-- sy:fact n-22222222.name -->Old<!-- /sy:fact -->.\r\n";
        std::fs::write(&note, original).unwrap();
        let layout = data.path().join("layout.json");
        std::fs::write(
            &layout,
            r#"{"name": "t", "layout": [{"match": "brand/*.json", "type": "data"}, {"match": "notes/*.md", "type": "context"}], "exclude": []}"#,
        )
        .unwrap();
        let db = data.path().join("ix.sqlite");
        let (root, layout, db) = (
            r.to_str().unwrap(),
            layout.to_str().unwrap(),
            db.to_str().unwrap(),
        );
        let with = |cmd: &[&str]| -> (u8, String) {
            let mut a = vec![cmd[0], root, "--layout", layout, "--db", db];
            a.extend(&cmd[1..]);
            run(&args(&a))
        };
        let plain = |cmd: &[&str]| -> (u8, String) {
            let mut a = vec![cmd[0], root, "--db", db];
            a.extend(&cmd[1..]);
            run(&args(&a))
        };
        settle(&note);
        settle(&brand);

        // The slot drifted (CRLF frontmatter isn't read by the portability check).
        let (code, out) = with(&["check", "--all"]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("facts.drift notes/a.md"), "{out}");

        let (code, out) = with(&["check", "--fix", "--json"]);
        assert_eq!(code, 0, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let id = v["fix"]["proposal"].as_str().unwrap().to_owned();
        assert!(id.starts_with("001-fix-1-issue"), "{id}");
        let fixed = std::fs::read_to_string(&note).unwrap();
        assert_eq!(
            fixed,
            original.replace("-->Old<", "-->Quokka<"),
            "only the slot, CRLF kept"
        );
        assert!(
            !v["report"]["issues"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["check"] == "facts.drift"),
            "the report after the fix: {out}"
        );

        let (code, out) = plain(&["undo"]);
        assert_eq!(
            (code, out.starts_with(&format!("Undid {id}"))),
            (0, true),
            "{out}"
        );
        assert_eq!(
            std::fs::read_to_string(&note).unwrap(),
            original,
            "byte for byte"
        );
        assert_eq!(plain(&["undo", &id]).0, 2, "already undone");

        // A fact update: the review and a saved proposal, applied later.
        let (code, out) = with(&["facts", "impact", "n-22222222.name", "Wombat"]);
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("## Slots (1)") && out.contains("Proposal 002-set-n-22222222-name"),
            "{out}"
        );
        assert!(
            std::fs::read_to_string(&brand).unwrap().contains("Quokka"),
            "not applied yet"
        );
        let id = out
            .lines()
            .find_map(|l| l.strip_prefix("Proposal "))
            .and_then(|l| l.split(':').next())
            .unwrap()
            .to_owned();
        settle(&note);
        let (code, out) = plain(&["apply", &id]);
        assert_eq!(code, 0, "{out}");
        assert_eq!(
            std::fs::read_to_string(&brand).unwrap(),
            "{\"id\": \"n-22222222\", \"name\": \"Wombat\"}\n"
        );
        assert!(
            std::fs::read_to_string(&note)
                .unwrap()
                .contains("-->Wombat<")
        );
        assert_eq!(plain(&["apply", &id]).0, 2, "already applied");

        // A file edited after the proposal was made stops it.
        let (code, out) = with(&[
            "propose",
            "--json",
            "frontmatter",
            "notes/a.md",
            "status",
            "on",
        ]);
        assert_eq!(code, 0, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(
            v["diff"].as_str().unwrap().contains("+status: \"on\""),
            "{out}"
        );
        let id = v["id"].as_str().unwrap().to_owned();
        std::fs::write(&note, "edited by hand\n").unwrap();
        settle(&note);
        let (code, out) = plain(&["apply", &id]);
        assert_eq!(code, 1);
        assert!(out.contains("changed since the proposal was made"), "{out}");
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "edited by hand\n");

        // Paths outside the workspace are refused.
        let (code, out) = with(&["propose", "frontmatter", "../escape.md", "a", "b"]);
        assert_eq!(code, 1);
        assert!(out.contains("inside the workspace"), "{out}");

        let (code, out) = plain(&["proposals", "--json"]);
        assert_eq!(code, 0);
        let states: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&out)
            .unwrap()
            .iter()
            .map(|p| p["state"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(states, ["undone", "applied", "proposed"]);
    }

    #[test]
    fn catalog_check_and_show_read_the_committed_catalog_offline() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/starter");
        let d = dir.to_string_lossy().into_owned();
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
        let (code, out) = run(&args(&["catalog", "check", "--dir", &d]));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("9 starter kits"), "{out}");
        let (code, out) = run(&args(&["catalog", "show", "writer", "--dir", &d]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("starter-default") && out.contains("link doc-coauthoring"),
            "{out}"
        );
        let (code, _) = run(&args(&["catalog", "show", "nobody", "--dir", &d]));
        assert_eq!(code, 2);
    }

    /// L2.5: a folder source is adopted and pinned by its hash alone; a hand edit shows as local
    /// drift; keep saves a proposal with a drift record; applied, the edit shows as kept.
    #[test]
    fn sources_drift_finds_a_hand_edit_and_keep_records_it() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(ws.join("skills")).unwrap();
        let up = d.path().join("up");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../sy-source/tests/fixtures/skills-repo/skills/pdf");
        std::fs::create_dir_all(up.join("skills/pdf")).unwrap();
        for f in ["SKILL.md", "reference.md"] {
            std::fs::copy(fixture.join(f), up.join("skills/pdf").join(f)).unwrap();
        }
        let (lock, _) = sy_source::connect(
            &sy_model::sources::SourcesLock::default(),
            sy_model::sources::SourceKind::GitRepo,
            up.to_str().unwrap(),
            None,
            "2026-11-17",
        )
        .unwrap();
        let id = lock.sources[0].id.clone();
        std::fs::write(ws.join("sources.lock"), lock.to_text()).unwrap();
        settle(&ws.join("sources.lock"));
        let (w, cache, db) = (
            ws.to_str().unwrap(),
            d.path().join("cache"),
            d.path().join("ix.db"),
        );
        let (cache, db) = (cache.to_str().unwrap(), db.to_str().unwrap());
        let state = d.path().join("state.json");
        let state = state.to_str().unwrap();
        let (code, out) = run(&args(&[
            "sources",
            "adopt",
            w,
            &id,
            "skills/pdf",
            "--place",
            "skills/pdf",
            "--cache",
            cache,
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        let gate: serde_json::Value = serde_json::from_str(&out).unwrap();
        let hash = gate["hash"].as_str().unwrap();
        let (code, out) = run(&args(&[
            "sources",
            "adopt",
            w,
            &id,
            "skills/pdf",
            "--place",
            "skills/pdf",
            "--cache",
            cache,
            "--hash",
            hash,
            "--db",
            db,
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        let saved: serde_json::Value = serde_json::from_str(&out).unwrap();
        let pid = saved["id"].as_str().unwrap().to_owned();
        let (code, out) = run(&args(&["apply", w, &pid, "--db", db]));
        assert_eq!(code, 0, "{out}");
        let pinned = sy_write::sources::read(&ws).unwrap().unwrap().entries[0].clone();
        assert!(pinned.pinned_by_hash(), "{pinned:?}");

        let (code, out) = run(&args(&["sources", "drift", w, "--state", state]));
        assert_eq!(
            (code, out.as_str()),
            (0, "Every adopted item matches its pin.")
        );
        std::fs::write(ws.join("skills/pdf/SKILL.md"), "mine now\n").unwrap();
        let (code, out) = run(&args(&["sources", "drift", w, "--state", state]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.starts_with("local: skills/pdf was edited by hand"),
            "{out}"
        );

        let (code, out) = run(&args(&[
            "sources",
            "drift",
            w,
            &id,
            "skills/pdf",
            "keep",
            "--db",
            db,
            "--json",
        ]));
        assert_eq!(code, 0, "{out}");
        let saved: serde_json::Value = serde_json::from_str(&out).unwrap();
        let pid = saved["id"].as_str().unwrap().to_owned();
        let store =
            sy_write::store::Store::at(&std::path::Path::new(db).with_extension("proposals"));
        let rec = store.load(&pid).unwrap().record.unwrap();
        assert_eq!(rec.origin, "drift");
        // The adopt's own ledger row was written a moment ago.
        settle(&ws.join("06-context/change-ledger.jsonl"));
        let (code, out) = run(&args(&["apply", w, &pid, "--db", db]));
        assert_eq!(code, 0, "{out}");
        let (_, out) = run(&args(&["sources", "drift", w, "--state", state]));
        assert!(
            out.starts_with("kept: skills/pdf holds edits you kept"),
            "{out}"
        );
    }

    #[test]
    fn sources_list_reads_each_connected_source_without_writing_the_workspace() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let skills = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../sy-source/tests/fixtures/skills-repo");
        let lock = sy_model::sources::SourcesLock::default();
        let (lock, _) = sy_source::connect(
            &lock,
            sy_model::sources::SourceKind::GitRepo,
            skills.to_str().unwrap(),
            None,
            "2026-11-16",
        )
        .unwrap();
        std::fs::write(ws.join("sources.lock"), lock.to_text()).unwrap();
        let cache = d.path().join("cache");
        let (code, out) = run(&args(&[
            "sources",
            "list",
            ws.to_str().unwrap(),
            "--cache",
            cache.to_str().unwrap(),
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("skills-repo (folder, muted): 3 items"),
            "{out}"
        );
        assert!(out.contains("skills/pdf"), "{out}");
        let names: Vec<_> = std::fs::read_dir(&ws).unwrap().flatten().collect();
        assert_eq!(names.len(), 1, "only sources.lock is there");
    }

    #[test]
    fn sources_switch_saves_a_proposal_and_index_shows_the_order() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let fixtures =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sy-source/tests/fixtures");
        let (lock, _) = sy_model::sources::migrate::from_claude_plugins(
            None,
            &Default::default(),
            "2026-11-16",
        );
        let (lock, _) = sy_source::connect(
            &lock,
            sy_model::sources::SourceKind::GitRepo,
            fixtures.join("skills-repo").to_str().unwrap(),
            None,
            "2026-11-16",
        )
        .unwrap();
        std::fs::write(ws.join("sources.lock"), lock.to_text()).unwrap();
        let before = std::fs::read(ws.join("sources.lock")).unwrap();
        let w = ws.to_str().unwrap();
        let db = d.path().join("store.db");
        let db = db.to_str().unwrap();
        let cache = d.path().join("cache");
        let cache = cache.to_str().unwrap();

        // Muted: the items are listed and on, but none reaches an agent.
        let (code, out) = run(&args(&["sources", "index", w, "--cache", cache]));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("muted  skills-repo"), "{out}");
        let (code, out) = run(&args(&["sources", "index", w, "--cache", cache, "--live"]));
        assert_eq!(code, 0, "{out}");
        assert!(!out.contains("skills-repo"), "{out}");

        let (code, out) = run(&args(&[
            "sources",
            "switch",
            w,
            "skills-repo",
            "off",
            "--item",
            "skills/pdf",
            "--db",
            db,
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("Switch skills/pdf in skills-repo off"),
            "{out}"
        );
        assert_eq!(
            std::fs::read(ws.join("sources.lock")).unwrap(),
            before,
            "a proposal, not a write"
        );

        let (code, out) = run(&args(&["sources", "order", w, "skills-repo", "--db", db]));
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("missing: workspace"), "{out}");
        let (code, out) = run(&args(&[
            "sources",
            "order",
            w,
            "skills-repo",
            "workspace",
            "--kind",
            "skill",
            "--db",
            db,
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Set the order for skill items"), "{out}");
        let (code, out) = run(&args(&[
            "sources",
            "prefer",
            w,
            "skills-repo:skills/pdf",
            "workspace:03-skills/pdf",
            "--db",
            db,
        ]));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Prefer skills-repo/skills/pdf first"), "{out}");
        let (code, out) = run(&args(&["sources", "prefer", w, "nocolon", "--db", db]));
        assert_eq!(code, 2, "{out}");
    }
}
