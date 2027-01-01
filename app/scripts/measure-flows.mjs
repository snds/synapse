// The flows in design/flows/, walked the way a person would: from where the flow starts, by
// pressing what's on screen, never by typing an address. measure.mjs runs each one and writes
// .design-harness/measured/flows/<FLOW>.json (and one file per listed failure) for the design
// harness's UX-17 and UX-18. A step counts one press or one submitted answer; typing isn't a step.
//
// Each walk gets `t`: `t.press(name, role?)` presses the first visible control with that
// accessible name (exact, then starting with it), `t.see(text)` waits for text on screen,
// `t.reach(stepId)` marks a flow step reached, `t.type(label, text)` fills a box, and
// `t.here()` is the path of the address now. A walk that opens a place by address (a jump) must
// say so with `t.jump(why)`.

const FIND = (name, role) => `(() => {
  const want = ${JSON.stringify(name)}.toLowerCase();
  const role = ${JSON.stringify(role ?? null)};
  const sel = "a[href], button, [role=button], [role=link], [role=tab], [role=menuitem], [role=option], [role=switch], summary";
  const all = [...document.querySelectorAll(sel)].filter((el) => {
    const r = el.getBoundingClientRect();
    if (!(r.width > 0 && r.height > 0) || el.closest("[inert], [aria-hidden=true]") || el.disabled) return false;
    const er = el.getAttribute("role") || (el.tagName === "A" ? "link" : "button");
    return !role || er === role;
  });
  const nameOf = (el) => (el.getAttribute("aria-label") || el.innerText || el.textContent || "").trim().replace(/\\s+/g, " ").toLowerCase();
  const el = all.find((x) => nameOf(x) === want) || all.find((x) => nameOf(x).startsWith(want));
  if (!el) return false;
  el.click();
  return true;
})()`;

export function helpers(t) {
  const { browser, rec, sleep } = t;
  t.press = async (name, role) => {
    for (let i = 0; i < 30; i++) {
      if (await browser.evaluate(FIND(name, role))) {
        rec.steps++;
        (rec.pressed ??= []).push(name);
        await sleep(400);
        return;
      }
      await sleep(100);
    }
    throw new Error(`nothing to press named "${name}"${role ? ` (${role})` : ""} on ${await t.here()}`);
  };
  t.see = async (text, ms = 4000) => {
    for (let waited = 0; waited <= ms; waited += 100) {
      if (await browser.evaluate(`document.body.innerText.includes(${JSON.stringify(text)})`)) return;
      await sleep(100);
    }
    throw new Error(`"${text}" never showed on ${await t.here()}`);
  };
  t.type = async (label, text) => {
    const ok = await browser.evaluate(`(() => {
      const want = ${JSON.stringify(label)}.toLowerCase();
      const box = [...document.querySelectorAll("input, textarea")].find((el) =>
        [el.getAttribute("aria-label"), el.getAttribute("placeholder"), el.labels?.[0]?.innerText].some((s) => (s || "").toLowerCase().includes(want)));
      if (!box) return false;
      box.focus();
      const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(box), "value").set;
      set.call(box, ${JSON.stringify(text)});
      box.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    })()`);
    if (!ok) throw new Error(`no box labelled "${label}" on ${await t.here()}`);
    await sleep(200);
  };
  t.reach = (step) => rec.reached.push(step);
  t.jump = (why) => rec.jumps.push(why);
  return t;
}

export const FLOWS = [
  {
    // J1: from the welcome screen to the files a new workspace would write.
    id: "FLOW-01",
    start: "/welcome",
    async walk(t) {
      helpers(t);
      // The sample is a workspace already set up, so nothing shows the welcome by itself.
      t.jump("/welcome opened by address: the sample starts with a workspace in place");
      await t.see("Connect your agents.");
      await t.press("Connect 1 app");
      t.reach("STEP-01.01");
      // A new workspace starts from Settings' Add menu, in the app's shell. The welcome page has
      // no shell, so this fails while nothing on it leads on after connecting.
      await t.press("Settings");
      await t.press("Add");
      await t.press("New workspace", "menuitem");
      await t.see("Answer a few questions");
      t.reach("STEP-01.02");
      await t.press("See the kits");
      await t.press("Use this kit");
      t.reach("STEP-01.03");
    },
  },
  {
    // J3: open the Library and start connecting a source.
    id: "FLOW-02",
    start: "/",
    async walk(t) {
      helpers(t);
      await t.press("Library");
      t.reach("STEP-02.01");
      await t.press("Connect a source");
      await t.type("Link or folder", "https://github.com/owner/skills");
      await t.see("Git repo · 12 skills");
      await t.press("Connect, muted");
      await t.see("Saved for review: Connect https://github.com/owner/skills, muted.");
      t.reach("STEP-02.02");
      // A new source shows once its proposal is applied, which the sample doesn't do, so the skills
      // are switched on in a source that is already connected.
      await t.press("obra-superpowers", "button");
      for (const skill of ["writing-plans", "executing-plans", "systematic-debugging"]) {
        await t.press(`${skill}: off`, "switch");
        await t.see(`Saved for review: Switch plugins/superpowers/skills/${skill} on.`);
      }
      t.reach("STEP-02.03");
    },
    failures: [
      {
        step: "STEP-02.02",
        async walk(t) {
          helpers(t);
          await t.press("Library");
          await t.press("Connect a source");
          await t.type("Link or folder", "not a repo");
          // The sample reads any address as a repo with 12 skills, so a wrong one can't be shown
          // here; the walk says so rather than pass. It needs a sample case for a bad address.
          await t.see("Git repo · 12 skills");
          throw new Error("the sample takes any address as a repo, so a wrong address can't be walked: needs a sample case");
        },
      },
    ],
  },
  {
    // J4: pick a harness and see its gates and last run.
    id: "FLOW-03",
    start: "/",
    async walk(t) {
      helpers(t);
      await t.press("Harnesses");
      await t.press("A research finding", "button");
      t.reach("STEP-03.01");
      await t.press("See the diagram");
      await t.see("Make the finding");
      await t.press("Last run", "button");
      await t.see("Passed");
      t.reach("STEP-03.02");
    },
  },
  {
    // J7: from the Overview to the failing checks and a fix waiting.
    id: "FLOW-04",
    start: "/",
    async walk(t) {
      helpers(t);
      await t.see("Needs you");
      t.reach("STEP-04.01");
      await t.press("Checks");
      t.reach("STEP-04.02");
      await t.press("Fixes", "tab");
      // The first fix waiting opens beside the list, with its change and Approve.
      await t.see("Waiting for you");
      await t.see("Approve");
      t.reach("STEP-04.03");
    },
    failures: [
      {
        step: "STEP-04.03",
        async walk(t) {
          helpers(t);
          await t.browser.evaluate(`window.syDev?.sample("failed")`);
          await t.press("Checks");
          await t.press("Fixes", "tab");
          await t.see("Try again");
        },
      },
    ],
  },
  {
    // Your own skills: read one, then make one.
    id: "FLOW-05",
    start: "/",
    async walk(t) {
      helpers(t);
      await t.press("Skills");
      await t.press("found-color");
      await t.see("Load chain");
      t.reach("STEP-05.01");
      await t.press("New skill", "button");
      await t.type("Name", "weekly-review");
      await t.type("What it's for", "Plan the week from open work");
      await t.press("Create skill", "button");
      await t.see("Created weekly-review");
      t.reach("STEP-05.02");
    },
    failures: [
      {
        step: "STEP-05.02",
        async walk(t) {
          helpers(t);
          await t.press("Skills");
          await t.press("New skill", "button");
          await t.press("Create skill", "button");
          await t.see("Give the skill a name.");
          // The form is still open: a name is all it takes to go on.
          await t.type("Name", "weekly-review");
          await t.press("Create skill", "button");
          await t.see("Created weekly-review");
        },
      },
    ],
  },
];
