use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use sy_model::device::key;
use sy_model::sources::content_hash;

use super::*;
use crate::order::CanAsk;
use crate::{Route, Router};

const ASKED: &str = "Build a generative UI for the store";

struct Ws {
    _d: tempfile::TempDir,
    root: PathBuf,
    device: PathBuf,
}

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A workspace with one skill of its own and OpenUI: a copied skill, a linked one, and a tool.
fn ws(edit: impl Fn(&mut Value)) -> Ws {
    let d = tempfile::tempdir().unwrap();
    let (root, device) = (d.path().join("ws"), d.path().join("device"));
    write(&root, "03-skills/app/SKILL.md", "Build it.\n");
    write(&root, "03-skills/ai/SKILL.md", "Ours.\n");
    write(
        &root,
        "03-skills/skills.registry.json",
        &json!({
            "skills": {
                "ai": {"triggers": ["generative ui"], "governed_by": ["qa"], "related": ["app"]},
                "app": {"triggers": ["generative ui"], "governed_by": ["theirs"]}
            },
            "load_chains": {}
        })
        .to_string(),
    );
    let routes = json!({"routes": {"generative ui": "load `03-skills/ai/SKILL.md`"}});
    write(
        &root,
        "02-shared-references/trigger-routes.json",
        &routes.to_string(),
    );
    let link = device.join("copies").join(key(&root)).join("items/one");
    write(&link, "SKILL.md", "Review it.\n");
    let commit = "a".repeat(40);
    let part = |id: &str, kind: &str, path: &str| {
        json!({"id": id, "kind": kind, "name": id, "on": true, "source": "openui", "path": path,
            "commit": commit, "licence": "MIT"})
    };
    let entry = |path: &str| {
        json!({"item": {"source": "openui", "path": path, "kind": "skill"}, "kind": "skill",
            "commit": commit, "licence": "MIT", "adopted": "2026-12-28"})
    };
    let mut copied = entry("skills/app");
    copied["mode"] = json!("copy");
    copied["path"] = json!("03-skills/app");
    copied["hash"] = json!(format!("sha256:{}", "0".repeat(64)));
    copied["copy_hash"] = json!(content_hash(&root.join("03-skills/app")).unwrap());
    let mut linked = entry("skills/review");
    linked["mode"] = json!("link");
    linked["hash"] = json!(content_hash(&link).unwrap());
    let mut lock = json!({
        "version": 3,
        "sources": [{"id": "openui", "kind": "git-repo", "location": "thesysdev/openui",
            "enabled": true, "muted": false, "rank": 1}],
        "stack": [["openui"], ["workspace"]],
        "integrations": [{
            "id": "openui", "name": "OpenUI", "added": "2026-12-28", "on": true,
            "projects": "all", "chats": true, "review": "off",
            "permissions": {"reads": "always", "changes": "ask-first", "runs": "ask-first",
                "sends": "ask-first"},
            "names": [{"text": "OpenUI", "parts": ["app"]}],
            "phrases": [
                {"text": "generative UI", "strength": "strong", "origin": "source",
                    "parts": ["app"]},
                {"text": "interface critique", "strength": "strong", "origin": "source",
                    "parts": ["review", "cli"]}
            ],
            "parts": [part("app", "skill", "skills/app"), part("review", "skill", "skills/review"),
                part("cli", "tool", "packages/cli")]
        }],
        "entries": [copied, linked]
    });
    edit(&mut lock);
    write(&root, FILE, &lock.to_string());
    Ws {
        _d: d,
        root,
        device,
    }
}

impl Ws {
    /// Writes this device's file: each part's line, at the lock's version.
    fn note(&self, edit: impl Fn(&mut Value)) {
        let commit = "a".repeat(40);
        let hash = |n: usize| {
            let text = fs::read_to_string(self.root.join(FILE)).unwrap();
            let lock: Value = serde_json::from_str(&text).unwrap();
            lock["entries"][n]["hash"].clone()
        };
        let copy = self.device.join("copies").join(key(&self.root));
        let mut v = json!({"version": 1, "written": "2026-12-28T00:00:00Z", "parts": [
            {"source": "openui", "item": "skills/app", "commit": commit, "hash": hash(0),
                "usable": true},
            {"source": "openui", "item": "skills/review", "commit": commit, "hash": hash(1),
                "usable": true, "copy": copy.join("items/one")},
            {"integration": "openui", "part": "cli", "commit": commit, "usable": true}
        ]});
        edit(&mut v);
        let at = self.device.join("usable-parts");
        write(&at, &format!("{}.json", key(&self.root)), &v.to_string());
    }

    fn router(&self) -> Router {
        let mut r = Router::load(&self.root);
        let mut warnings = Vec::new();
        r.known = Known::on_device(&self.root, &self.device, &mut warnings);
        assert_eq!(warnings, Vec::<String>::new());
        r
    }

    fn ask(&self, request: &str) -> Route {
        self.router().route(request)
    }

    fn loads(&self, request: &str) -> Vec<String> {
        self.ask(request).load_set.load
    }
}

#[test]
fn an_integration_leads_and_the_agent_is_told() {
    let w = ws(|_| {});
    let r = w.ask(ASKED);
    assert_eq!(r.load_set.load, ["openui:app"]);
    assert_eq!(r.load_set.paths, ["03-skills/app/SKILL.md"]);
    assert_eq!(
        r.load_set.lenses,
        ["qa"],
        "the backup's check stays, the copy's doesn't join"
    );
    assert_eq!(
        r.hints.lines[..2],
        [
            "- \"generative ui\" → OpenUI leads; backup: ai",
            "- OpenUI app (skill): `03-skills/app/SKILL.md`"
        ]
    );
    let all = r.hints.lines.join("\n");
    assert!(all.contains("the bans in `03-skills/ai/SKILL.md`"), "{all}");
    assert!(
        all.contains("load `03-skills/ai/SKILL.md` (backup)"),
        "{all}"
    );
    assert!(
        !all.contains("skill `ai`"),
        "the backup's own hint goes: {all}"
    );
}

#[test]
fn off_it_changes_nothing_and_its_copy_is_still_not_a_workspace_skill() {
    let w = ws(|l| l["integrations"][0]["on"] = json!(false));
    let r = w.ask(ASKED);
    assert_eq!(r.integrated, None);
    assert_eq!(r.load_set.load, ["ai"]);
    assert_eq!(r.load_set.lenses, ["qa"]);
    let muted = ws(|l| l["sources"][0]["muted"] = json!(true));
    assert_eq!(muted.loads(ASKED), ["ai"]);
}

#[test]
fn a_linked_skill_is_read_from_this_devices_copy() {
    let w = ws(|_| {});
    let asked = "Write an interface critique";
    let lines = w.ask(asked).hints.lines.join("\n");
    assert!(
        lines.contains("isn't on this device. Get thesysdev/openui@"),
        "{lines}"
    );
    w.note(|_| {});
    let r = w.ask(asked);
    assert_eq!(r.load_set.load, ["openui:review", "openui:cli"]);
    assert_eq!(r.load_set.paths.len(), 1, "a tool isn't a file to read");
    assert!(r.load_set.paths[0].ends_with("SKILL.md"));
    // A path outside this workspace's own copies is never followed.
    let outside = w.root.join("03-skills/ai");
    w.note(|v| v["parts"][1]["copy"] = json!(outside));
    assert_eq!(w.ask(asked).load_set.paths, Vec::<String>::new());
}

#[test]
fn a_changed_copy_isnt_used() {
    let w = ws(|_| {});
    w.note(|_| {});
    write(&w.root, "03-skills/app/.DS_Store", "x");
    assert_eq!(
        w.loads(ASKED),
        ["openui:app"],
        "Finder's file isn't a change"
    );
    write(&w.root, "03-skills/app/SKILL.md", "Something else.\n");
    assert_eq!(w.loads(ASKED), ["ai"]);
    let copy = w.device.join("copies").join(key(&w.root));
    write(&copy, "items/one/SKILL.md", "Something else.\n");
    assert_eq!(w.loads("Write an interface critique"), ["openui:cli"]);
}

#[test]
fn a_pause_holds_only_at_the_locks_version_and_held_holds_everywhere() {
    let w = ws(|_| {});
    let pause = |v: &mut Value| {
        v["parts"][0]["usable"] = json!(false);
        v["parts"][0]["why"] = json!("licence");
    };
    w.note(pause);
    assert_eq!(w.loads(ASKED), ["ai"]);
    w.note(|v| {
        pause(v);
        v["parts"][0]["commit"] = json!("b".repeat(40));
    });
    assert_eq!(w.loads(ASKED), ["openui:app"]);
    w.note(|v| {
        pause(v);
        v["version"] = json!(2);
    });
    assert_eq!(
        w.loads(ASKED),
        ["openui:app"],
        "a newer file pauses nothing"
    );

    let w = ws(|l| {
        l["entries"][0]["held"] = json!("quarantined");
        l["integrations"][0]["parts"][2]["held"] = json!("removed");
    });
    w.note(|_| {});
    assert_eq!(w.loads(ASKED), ["ai"]);
    assert_eq!(w.loads("Write an interface critique"), ["openui:review"]);
}

#[test]
fn where_it_is_on() {
    let w = ws(|l| {
        l["integrations"][0]["projects"] = json!(["p_1"]);
        l["integrations"][0]["chats"] = json!(false);
    });
    let r = w.router();
    let leads = |p: Project| {
        let route = r.route_for(ASKED, &p, &Caller::default());
        route.integrated.is_some()
    };
    assert!(leads(Project::Known("p_1".into())));
    assert!(!leads(Project::Known("p_2".into())));
    assert!(!leads(Project::Outside) && !leads(Project::Unknown));
}

#[test]
fn a_terminal_asks_in_one_line() {
    let w = ws(|_| {});
    let caller = Caller {
        can_ask: CanAsk::Line,
        ..Caller::default()
    };
    let r = w.router();
    let r = r.route_for(
        "Try generating UIs for the store",
        &Project::Unknown,
        &caller,
    );
    assert_eq!(
        r.hints.lines,
        [
            "- end the reply with this line: \"generating UIs\" may mean OpenUI's \"generative ui\". Say \"use OpenUI\" to switch."
        ]
    );
}

#[test]
fn a_lock_that_doesnt_read_routes_as_before() {
    let w = ws(|l| l["stack"] = json!([["ghost"], ["workspace"]]));
    let r = Router::load(&w.root);
    let said = r
        .warnings
        .iter()
        .any(|w| w.contains("ghost isn't an integration"));
    assert!(said, "{:?}", r.warnings);
    assert!(r.route(ASKED).integrated.is_none());
}

#[test]
fn what_this_device_learned_holds_for_its_workspace() {
    let w = ws(|_| {});
    let learn = |v: Value| {
        let at = w.device.join("routing-learned");
        write(&at, &format!("{}.json", key(&w.root)), &v.to_string());
    };
    let change = |phrase: &str, change: &str, state: &str| {
        json!({"item": "openui", "phrase": phrase, "change": change, "state": state,
            "parts": ["app"]})
    };
    learn(json!({"version": 1, "changes": [change("generative ui", "step-back", "waiting")]}));
    assert_eq!(w.loads(ASKED), ["openui:app"]);
    learn(
        json!({"version": 1, "changes": [change("generative ui", "step-back", "confirmed"),
        change("chat screens", "add-phrase", "confirmed")]}),
    );
    assert_eq!(w.loads(ASKED), ["ai"]);
    assert_eq!(w.loads("Design the chat screen"), ["openui:app"]);
    learn(json!({"version": 2, "changes": [change("generative ui", "step-back", "confirmed")]}));
    assert_eq!(
        w.loads(ASKED),
        ["openui:app"],
        "a newer file holds nothing here"
    );

    learn(
        json!({"version": 1, "answers": [{"term": "generating UIs", "answer": "once",
        "for": ["openui", "generative UI"], "chat": "c_1", "asked": "2026-12-28"}]}),
    );
    let r = w.router();
    let ask = |chat: &str| {
        let caller = Caller {
            chat: Some(chat.to_owned()),
            can_ask: CanAsk::Card,
            ..Caller::default()
        };
        let route = r.route_for("Try generating UIs", &Project::Unknown, &caller);
        let order = route.integrated.unwrap().order;
        (order.load, order.ask)
    };
    assert_eq!(ask("c_1").0, ["openui:app"]);
    assert_eq!(ask("c_2"), (vec![], None), "it isn't asked again");
}

#[test]
fn an_app_says_where_a_request_was_made() {
    let asking: Asking = serde_json::from_value(json!({"request": "x", "project": "outside",
        "chat": "c_1", "can_ask": "card", "set_aside": [["openui", "generative ui"]]}))
    .unwrap();
    let (project, caller) = asking.split();
    assert_eq!(project, Project::Outside);
    assert_eq!(caller.can_ask, CanAsk::Card);
    assert_eq!(caller.set_aside.len(), 1);
    let (project, _) = Asking::default().split();
    assert_eq!(project, Project::Unknown);
}
