# The interview

The interview builds a workspace tailored to the person's answers, in 15 minutes or less of their time.
A live agent asks the questions in its own words, but the engine decides every step and builds the setup with no model.
This is Stage L item L6.2 ([plan 18 §7.2](../plan/18-workspace-layers.md#72-the-guided-start-d243); D243, D263, X16; screens SY-82 and SY-84).
The code is `sy_plan::interview`; the service's half is `sy-service`'s `interviews` module.

## The script is data

The script is [`templates/interview/script.json`](../../templates/interview/script.json).
It holds:

- **The questions, in order.** Seven topics: what you use agents for, your agent apps, the work you ship, how you file things, what agents should remember, what they must never do, and research my public work.
- **When an answer is vague.** Too few words, nothing in it that a rule knows, or two personas equally likely. A vague answer gets the question's follow-up, once. The interview asks three follow-ups at most.
- **What each answer sets.** Each rule is a list of words. A word ending in `*` matches any word it starts (`design*` matches "designer"). A rule that matches can set a field of Create's spec, add to a persona's score, add a Synapse default, and name what it gives for the setup's table.
- **Where the answer's own words go.** `raw` puts the answer, cleaned to one line, in a field (`contexts.work.summary`). `list` turns named things into a list (`surfaces.agents: [claude, cursor]`). `links` keeps http and https links. `banned` splits the answer into things never to do.
- **When to suggest a starter persona.** After two skips in a row, once the time estimate passes the budget, or when the person says so ("just set it up"). The suggestion is the closest persona so far, offered as a way to skip ahead.
- **The timing model** (below).

To change the interview, change this file. `cargo test -p sy-plan --lib interview` checks that every persona and default it names exists, that the nine personas can each be reached from their own words, and that the result passes the Create gate.

## The same answers always make the same setup

- `interview::next(script, catalog, replies)` is the next step: a question, its follow-up, or done. It also gives the progress (question 4 of 7, each topic's state, the follow-ups so far) and the minutes left.
- `interview::tailor(script, catalog, replies, person)` is the setup. The closest persona is its base: the highest score, ties to the lower number, and the everyday persona when nothing points anywhere. `start::apply` turns it into Create's spec, as for a persona pick. The answers' fields and defaults go on top.
- A follow-up's words count double toward the persona, since it was asked to settle a mixed answer.
- Each part of the setup says which answer it came from, quoted in the person's words: the contract, the method, the skills, the filing, the connectors, the checks and the research links.
- The closest persona is named only as context. Someone who finishes the interview doesn't pick a persona (D263).

Everything the person types is cleaned before it reaches a profile field: one line, no YAML or list marks, within a length.

## The agent's part

The agent says each step in its own words, and nothing else.

1. `interview_ask {id, replies}` works out the next step and starts a run on the agent app `id` through the bridge (L1.2). The script and the replies so far are packed with the `read` tool's bounds, inside `<item-data>`, as data (LS1). The request names only the step to ask.
2. The app follows the run with `bridge_run`.
3. `interview_said {run}` gives the words to show: the agent's question, or the script's own words when the run failed, said nothing, ran long or asked no question.

The agent never decides what is asked next, and its words never reach the spec.
With no agent app connected, the interview runs on the script's own words.

## The first skills, drafted from the answers

So the setup visibly reacts to what the person says, an agent drafts their first few skills from their answers.
In the interview, the answers to "what you use agents for" and "the work you ship" are the input; in the New workspace wizard, "Work and personal" (role, what the work involves, interests).

1. Once the person stops typing (or sends an answer), the app calls `skills_draft {id, about: {role, summary, interests}}`.
   The run is on the smallest Claude model (`--model haiku` for a Claude Code account; other agent apps keep their own model), with a two-minute limit.
   The person's words go in as fenced data with the `read` tool's bounds (LS1), each capped at 1,000 characters; the request names only the format: a JSON list of at most five skills.
2. The app follows the run with `bridge_run`, then `skills_drafted {run}` gives the skills.
   `sy_plan::draft::parse` reads only a JSON list: names become slugs, texts are cleaned to one line within a length, the pattern skills every workspace has are left out, and at most five are kept.
3. The drafted skills show on the same screen, and the person can drop any. The kept ones go into Create's spec as hub skills at an intermediate level; `interview_plan` takes them as `skills` and reads them through the same parser again, and the setup's skills row names them.

With no agent app connected, or a run that fails, times out or gives nothing usable, there are no drafted skills and the screen works as before.
Drafting runs while the person keeps answering, so it adds no waiting to the X16 estimate below.

## Suggested so far: the bundled matching model

Beside the questions, the app shows the Synapse defaults that fit the answers so far (SY-92; D273 §1).
Every step carries them as `suggested`: `by` says how they were matched, and `items` lists each default's id, name, part and score.

- **The catalog is Synapse's own defaults** (`templates/defaults/defaults.json`), never anything from the person's library (D252). The defaults every workspace gets (`personas: all`) are left out, since suggesting them says nothing about the answers.
- **With the matching model** (`by: "model"`): `all-MiniLM-L6-v2` (Apache-2.0) runs on the device through candle (`crates/sy-embed`). Each default's name and description is compared with each answer by meaning; a default's score is its best match with any answer, in thousandths. At most five are shown, each at least 300 and within 150 of the best, ties in the manifest's order. The same answers always give the same list.
- **Without it** (`by: "keywords"`, score empty): the script's rules name defaults for the answers' words, then the closest persona's own defaults are added once any answer points to a persona.
- **As the person types:** `interview_next` takes the answer being typed as `draft`. It counts toward `suggested` only, not as an answer.

The model's files are not in git. `cargo run -p sy-embed --features fetch --bin sy-embed-fetch` downloads them from one pinned address (`crates/sy-embed/src/pin.rs`), checks each SHA-256, makes the weights half size (about 45 MB) and writes them to the cache. The app's build copies them from the cache into its resources (`app/src-tauri/models/`), and `tauri build` runs the fetch first. The service loads them from `SY_EMBED_DIR`, then the app's resources, then the cache, each file checked against its pin. With no checked copy anywhere, everything matches by keywords and nothing fails.

## The service's methods

| Method | Gives |
|---|---|
| `interview_next {replies, draft?}` | The next step, the progress and the minutes left, the suggestion when there is one, and what's suggested so far (`draft` is the answer being typed) |
| `interview_ask {id, replies}` | The next step, and the run that says it |
| `interview_said {run}` | The words to show for that run |
| `interview_plan {replies, name?, skills?}` | The spec, the setup's table (`rows`), its size, the closest persona, the files, the Create gate's errors, and about how many tokens an agent reads at each session start |
| `skills_draft {id, about}` | A run that drafts the first few skills from what the person said (below) |
| `skills_drafted {run}` | That run's skills, made safe; none when it gave nothing usable |

Writing the setup is `create_write` with the plan's spec, as for a persona.

## The screens

`/start?view=interview` is SY-82 and `/start?view=setup` is SY-84. The preview after them is `/start?view=preview&pick=interview`.
The welcome's "Start the interview" opens the interview; it says "Continue the interview" when one is saved.
The interview is kept in the app window's storage on every change, so "Save and exit" comes back to it.
"Change something" on SY-84 shows each answer as a field; a change rebuilds the setup from the new words.
Every start screen says where the person is: the section and the part within it, in the header and the overline ("Step 2 of 4 // About you · question 4 of 7"). On a phone the header's line moves under the top row.

## The X16 estimate

X16 says a first-time run reaches the baseline in 15 minutes or less of the person's time.
`interview::timing` is the harness. A simulated person answers the script through the real step machine, so a vague answer draws its follow-up.
Their time for each step is reading the question, thinking, typing the reply, and waiting for the agent to say the next question. Agent work that doesn't keep them waiting isn't counted.
The steps around the interview that the baseline needs are added at the script's estimates: choosing apps to wire, reading the setup, and naming, previewing and writing it.

The model: reading at 230 words a minute, typing at 190 characters a minute, 12 seconds to think, a 6-second wait for each question.
The estimate, from `cargo test -p sy-plan --lib x16 -- --nocapture`:

| Person | Follow-ups | Interview | To the baseline |
|---|---|---|---|
| Brief: short answers | 0 | 3:09 | 6:24 |
| Typical: J1's designer | 1 | 5:16 | 8:31 |
| Slow and wordy: 70% of the model's speed, every follow-up | 3 | 8:29 | 13:07 |

At 60% of the model's speed, the slow person takes 15:19; that is when the script's over-budget suggestion to skip to a persona appears.
The real X16 run, with a person and a live agent, is a check for the owner.

## Not built here

- **Research my public work** is L6.3 ([research.md](research.md), SY-83): the interview keeps the links the person gives (`contexts.public.links`), and the step after it searches them. What the person keeps reaches `interview_plan` as `found` (or a pasted bio as `bio`).
- **The preview and write** (L6.7, SY-87, SY-88): the interview's result goes to the same preview step as a persona's.
- **Asking the chat to change the setup.** The chat panel isn't on the start screens, so SY-84's changes go through the answers' fields for now.
