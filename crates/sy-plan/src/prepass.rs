//! Import D (Stage 3 item 4): the pre-pass before the deep scan. It runs the rule checks on the
//! snapshot, finds the skills no request reaches, and splits the files agents will read into
//! packets of [`MIN`]–[`MAX`] files, computed from the graph rather than drawn by hand (scan v1's
//! map was Sean's workspace's own).
//!
//! **Read deeply:** skills, frameworks, doctrine (context, routes, the contract, templates,
//! navigation), knowledge, project batons and READMEs, references and memory. **Inventory only**
//! (counted, opened by an agent only to judge something): project notes, skill resources, code,
//! data, assets, adapters, app settings, sessions and the archive. A workspace with no skills,
//! knowledge or doctrine (a plain notes vault) has its notes read deeply instead, by top folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use sy_index::{FileRow, Index};

/// A packet's size: big enough to judge across files, small enough for one pass.
pub const MIN: usize = 45;
pub const MAX: usize = 100;

/// The node types agents read deeply, and the family each packs with.
fn family(f: &FileRow, notes_deep: bool) -> Option<&'static str> {
    if f.class != "typed" {
        return None;
    }
    let sub = f.subtype.as_deref().unwrap_or("");
    Some(match f.node_type.as_deref()? {
        "skill" => "skills",
        "knowledge" => "knowledge",
        "framework" | "context" | "route" | "workspace" | "template" | "nav" => "doctrine",
        "project" if sub == "baton" || f.path.ends_with("README.md") => "projects",
        "memory" | "reference" => "references",
        "note" if notes_deep => "notes",
        _ => return None,
    })
}

/// The node types that make a workspace more than a set of notes.
fn has_doctrine(files: &[FileRow]) -> bool {
    files.iter().any(|f| {
        matches!(
            f.node_type.as_deref(),
            Some("skill" | "knowledge" | "framework" | "context")
        )
    })
}

fn text_field(f: &FileRow, key: &str) -> Option<String> {
    let fm = f.frontmatter.as_ref()?;
    let direct = fm.get(key).and_then(|v| v.as_str());
    let meta = fm
        .get("metadata")
        .and_then(|m| m.get(key))
        .and_then(|v| v.as_str());
    direct.or(meta).map(str::to_owned)
}

/// A skill's name: its `name` field, else its folder (for a `SKILL.md`) or its file name.
fn skill_name(f: &FileRow) -> String {
    if let Some(n) = text_field(f, "name").filter(|n| !n.trim().is_empty()) {
        return n;
    }
    let mut parts = f.path.rsplit('/');
    let file = parts.next().unwrap_or_default();
    if file == "SKILL.md" {
        return parts.next().unwrap_or("top level").to_owned();
    }
    file.split_once('.')
        .map_or(file, |(stem, _)| if stem.is_empty() { file } else { stem })
        .to_owned()
}

/// The key a file groups by within its family.
fn key(f: &FileRow, fam: &str) -> String {
    match fam {
        // Skills by domain, then by their hub (a hub groups with its spokes).
        "skills" => {
            let domain = text_field(f, "domain").unwrap_or_else(|| "no domain".to_owned());
            let hub = text_field(f, "hub")
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| skill_name(f));
            format!("{domain} / {hub}")
        }
        // Knowledge by its domain field or folder.
        "knowledge" => text_field(f, "domain").unwrap_or_else(|| {
            let parts: Vec<&str> = f.path.split('/').collect();
            if parts.len() > 2 {
                parts[1].to_owned()
            } else {
                "general".to_owned()
            }
        }),
        // Notes by their top folder.
        "notes" => f
            .path
            .split_once('/')
            .map_or("top level", |(top, _)| top)
            .to_owned(),
        _ => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Packet {
    pub id: String,
    pub family: String,
    /// What it holds, in words: the groups merged into it.
    pub label: String,
    pub files: Vec<String>,
}

/// Groups packed into packets. A group of [`MIN`] or more is split evenly into parts of at most
/// [`MAX`] (so each part holds at least half of [`MAX`]); smaller groups in a family share
/// packets, in order, up to [`MAX`]; a last share still under [`MIN`] joins the family's smallest
/// packet with room. A family smaller than [`MIN`] in all is one small packet.
pub fn pack(groups: &BTreeMap<(String, String), Vec<String>>) -> Vec<Packet> {
    type Bin = (BTreeSet<String>, Vec<String>);
    let mut families: BTreeMap<&str, (Vec<Bin>, Vec<Bin>)> = BTreeMap::new();
    for ((fam, key), files) in groups {
        let (whole, shared) = families.entry(fam.as_str()).or_default();
        if files.len() >= MIN {
            let parts = files.len().div_ceil(MAX);
            let size = files.len().div_ceil(parts);
            for c in files.chunks(size) {
                whole.push((BTreeSet::from([key.clone()]), c.to_vec()));
            }
            continue;
        }
        match shared.last_mut() {
            Some(bin) if bin.1.len() + files.len() <= MAX => {
                bin.0.insert(key.clone());
                bin.1.extend(files.iter().cloned());
            }
            _ => shared.push((BTreeSet::from([key.clone()]), files.clone())),
        }
    }
    let mut out: Vec<(String, Bin)> = Vec::new();
    for (fam, (whole, shared)) in families {
        let tail_small = shared.last().is_some_and(|b| b.1.len() < MIN);
        let mut bins: Vec<Bin> = whole.into_iter().chain(shared).collect();
        if tail_small && bins.len() > 1 {
            let last = bins.pop().expect("more than one bin");
            let room = bins
                .iter_mut()
                .filter(|b| b.1.len() + last.1.len() <= MAX)
                .min_by_key(|b| b.1.len());
            match room {
                Some(b) => {
                    b.0.extend(last.0);
                    b.1.extend(last.1);
                }
                None => bins.push(last),
            }
        }
        out.extend(bins.into_iter().map(|b| (fam.to_owned(), b)));
    }
    out.into_iter()
        .enumerate()
        .map(|(i, (fam, (keys, files)))| {
            let named: Vec<&str> = keys
                .iter()
                .map(String::as_str)
                .filter(|k| !k.is_empty())
                .collect();
            Packet {
                id: format!("p{}", i + 1),
                label: if named.is_empty() {
                    fam.clone()
                } else {
                    format!("{fam}: {}", named.join(", "))
                },
                family: fam,
                files,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleCount {
    pub check: String,
    /// The most severe of the check's issues.
    pub severity: sy_check::Severity,
    /// Files covered.
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Prepass {
    pub dialect: String,
    pub packets: Vec<Packet>,
    /// Files agents read deeply, and those only counted.
    pub deep: usize,
    pub inventory_only: usize,
    /// Skills nothing reaches: see [`Reach`].
    pub unreachable: Vec<String>,
    pub reach: Reach,
    /// Baseline requests that load a foundation after a skill that isn't one.
    pub foundations_late: usize,
    /// The rule checks' issues, by check, most severe first.
    pub rule_findings: Vec<RuleCount>,
    pub issues: Vec<sy_check::Issue>,
    pub baseline_requests: usize,
    pub baseline_stable: bool,
}

/// How the skills are reached. A skill is **routed** when a baseline request loads it or names it
/// as a lens; **bundled** when it sits in the folder of a reached skill (a hub that wraps vendored
/// skills); **named** when a reached skill's text names it. The last two repeat until nothing
/// changes. The rest are unreachable: no request, hub or bundle leads an agent to them.
///
/// A workspace with no router of its own (no registry) leaves the choice to the tool: a skill is
/// **described** when the agent can pick it by its description, **applied** when the tool applies
/// it by itself (`alwaysApply`, `globs`, a `.cursorrules` file), and **invoked** when it is a
/// command the person runs by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reach {
    /// The workspace routes requests itself.
    pub has_router: bool,
    pub routed: usize,
    pub described: usize,
    pub applied: usize,
    pub invoked: usize,
    pub bundled: usize,
    pub named: usize,
    pub unreachable: Vec<String>,
}

/// Whether `text` names `name` as a whole word (skill names hold letters, digits and hyphens).
fn names(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    text.match_indices(name).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + name.len()..].chars().next();
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

fn reachability(
    root: &Path,
    files: &[FileRow],
    routed: BTreeSet<String>,
    has_router: bool,
) -> Reach {
    // Each skill: its name, folder and text.
    let rows: Vec<&FileRow> = files
        .iter()
        .filter(|f| f.node_type.as_deref() == Some("skill"))
        .collect();
    let skills: Vec<(String, String, String)> = rows
        .iter()
        .map(|f| {
            let dir = f.path.rsplit_once('/').map_or("", |(d, _)| d).to_owned();
            let text = std::fs::read_to_string(root.join(&f.path)).unwrap_or_default();
            (skill_name(f), dir, text)
        })
        .collect();
    let mut reach = Reach {
        has_router,
        ..Reach::default()
    };
    let mut reached: Vec<bool> = skills.iter().map(|(n, _, _)| routed.contains(n)).collect();
    reach.routed = reached.iter().filter(|r| **r).count();
    if !has_router {
        for (i, f) in rows.iter().enumerate() {
            if reached[i] {
                continue;
            }
            let fm = f.frontmatter.as_ref();
            let applied = f.path == ".cursorrules"
                || fm
                    .and_then(|m| m.get("alwaysApply"))
                    .and_then(serde_json::Value::as_bool)
                    == Some(true)
                || fm
                    .and_then(|m| m.get("globs"))
                    .is_some_and(|g| !g.is_null() && g != "" && g != &serde_json::json!([]));
            let described = text_field(f, "description").is_some_and(|d| !d.trim().is_empty());
            let invoked = f.path.contains("commands/");
            if applied {
                reach.applied += 1;
            } else if described {
                reach.described += 1;
            } else if invoked {
                reach.invoked += 1;
            } else {
                continue;
            }
            reached[i] = true;
        }
    }
    loop {
        let mut changed = false;
        for i in 0..skills.len() {
            if reached[i] {
                continue;
            }
            let (name, dir, _) = &skills[i];
            let bundled = (0..skills.len()).any(|j| {
                reached[j]
                    && !skills[j].1.is_empty()
                    && dir.starts_with(&format!("{}/", skills[j].1))
            });
            let named =
                !bundled && (0..skills.len()).any(|j| reached[j] && names(&skills[j].2, name));
            if bundled || named {
                reached[i] = true;
                changed = true;
                if bundled {
                    reach.bundled += 1;
                } else {
                    reach.named += 1;
                }
            }
        }
        if !changed {
            break;
        }
    }
    reach.unreachable = skills
        .iter()
        .zip(&reached)
        .filter(|(_, r)| !**r)
        .map(|((n, _, _), _)| n.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    reach
}

/// The pre-pass of a snapshot in its dialect, with the baseline's edge cases.
pub fn prepass(
    root: &Path,
    dialect_name: &str,
    edge_cases: &[sy_route::baseline::EdgeCase],
) -> Result<Prepass, String> {
    let layout = crate::dialect::layout(dialect_name)?;
    let mut ix = Index::open_in_memory(root, layout).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let files = ix.files().map_err(|e| e.to_string())?;

    // Packets.
    let mut groups: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut deep = 0;
    let notes_deep = !has_doctrine(&files);
    for f in &files {
        if let Some(fam) = family(f, notes_deep) {
            deep += 1;
            groups
                .entry((fam.to_owned(), key(f, fam)))
                .or_default()
                .push(f.path.clone());
        }
    }
    for list in groups.values_mut() {
        list.sort();
    }
    let packets = pack(&groups);

    // Reachability, from the baseline, the lens lists and the hubs' text.
    let base = sy_route::baseline::baseline(root, edge_cases);
    let router = sy_route::Router::load(root);
    let is_foundation = |s: &str| router.tier(s) == Some("foundation");
    let foundations_late = base
        .rows
        .iter()
        .filter(|r| sy_route::baseline::foundation_late(&r.expect.load, &is_foundation))
        .count();
    let mut reached: BTreeSet<String> = BTreeSet::new();
    for r in &base.rows {
        reached.extend(r.expect.load.iter().cloned());
        reached.extend(r.expect.lenses.iter().cloned());
    }
    let has_router = router.skill_count() > 0;
    let reach = reachability(root, &files, reached, has_router);
    // The rule checks on the snapshot.
    let report = sy_check::run(&ix).map_err(|e| e.to_string())?;
    let mut by_check: BTreeMap<&str, RuleCount> = BTreeMap::new();
    for i in &report.issues {
        let r = by_check.entry(&i.check).or_insert_with(|| RuleCount {
            check: i.check.clone(),
            severity: i.severity,
            count: 0,
        });
        r.severity = r.severity.min(i.severity);
        r.count += i.count.max(1);
    }
    let mut rule_findings: Vec<RuleCount> = by_check.into_values().collect();
    rule_findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.check.cmp(&b.check))
    });
    Ok(Prepass {
        dialect: dialect_name.to_owned(),
        inventory_only: files.len() - deep,
        deep,
        packets,
        unreachable: reach.unreachable.clone(),
        reach,
        foundations_late,
        rule_findings,
        issues: report.issues,
        baseline_requests: base.rows.len(),
        baseline_stable: base.stable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_counts_only_as_a_whole_word() {
        assert!(names("load found-color first", "found-color"));
        assert!(names("[[found-color]]", "found-color"));
        assert!(!names("found-colorway", "found-color"));
        assert!(!names("uid-found-color", "found-color"));
        assert!(!names("motion-design", "motion"));
    }

    #[test]
    fn skills_are_reached_by_routing_bundles_and_names() {
        let d = tempfile::tempdir().unwrap();
        let skill = |path: &str, name: &str, body: &str| {
            let p = d.path().join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, format!("---\nname: {name}\n---\n{body}\n")).unwrap();
            FileRow {
                path: path.to_owned(),
                class: "typed".to_owned(),
                node_type: Some("skill".to_owned()),
                subtype: None,
                id: None,
                title: None,
                fm_status: Some("ok".to_owned()),
                fm_error: None,
                frontmatter: Some(serde_json::json!({ "name": name })),
                size: 0,
            }
        };
        let files = vec![
            skill("s/hub/SKILL.md", "hub", "Then load spoke."),
            skill(
                "s/hub/skills/vendored/SKILL.md",
                "vendored",
                "Also see deep.",
            ),
            skill("s/spoke/SKILL.md", "spoke", ""),
            skill("s/deep/SKILL.md", "deep", ""),
            skill(
                "s/lonely/SKILL.md",
                "lonely",
                "Mentions hub, but nothing mentions it.",
            ),
        ];
        let r = reachability(d.path(), &files, BTreeSet::from(["hub".to_owned()]), true);
        assert_eq!((r.routed, r.bundled, r.named), (1, 1, 2), "{r:?}");
        assert_eq!(r.unreachable, ["lonely"]);
        // With no router, a skill with a description is the agent's to pick.
        let mut files = files;
        files[3].frontmatter =
            Some(serde_json::json!({ "name": "deep", "description": "When deep." }));
        let r = reachability(d.path(), &files, BTreeSet::new(), false);
        assert_eq!((r.described, r.bundled, r.named), (1, 0, 0), "{r:?}");
        assert_eq!(r.unreachable, ["hub", "lonely", "spoke", "vendored"]);
    }

    #[test]
    fn packets_stay_between_the_bounds_and_keep_every_file_once() {
        let mut groups = BTreeMap::new();
        let files =
            |n: usize, p: &str| (0..n).map(|i| format!("{p}/{i:03}.md")).collect::<Vec<_>>();
        groups.insert(
            ("skills".to_owned(), "design / ui".to_owned()),
            files(230, "a"),
        );
        groups.insert(
            ("skills".to_owned(), "design / color".to_owned()),
            files(10, "b"),
        );
        groups.insert(
            ("skills".to_owned(), "engineering / x".to_owned()),
            files(20, "c"),
        );
        groups.insert(("doctrine".to_owned(), String::new()), files(30, "d"));
        let packets = pack(&groups);
        let all: Vec<&String> = packets.iter().flat_map(|p| &p.files).collect();
        assert_eq!(all.len(), 290, "every file once");
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), 290);
        assert!(
            packets.iter().all(|p| p.files.len() <= MAX),
            "{:?}",
            packets.iter().map(|p| p.files.len()).collect::<Vec<_>>()
        );
        assert!(
            packets
                .iter()
                .all(|p| p.files.iter().all(|f| f.starts_with('d')) == (p.family == "doctrine")),
            "families don't mix"
        );
        // The big group splits evenly; the small skill groups share; doctrine stands alone.
        let sizes: Vec<usize> = packets.iter().map(|p| p.files.len()).collect();
        assert_eq!(
            sizes,
            [30, 77, 77, 76, 30],
            "{:?}",
            packets.iter().map(|p| &p.label).collect::<Vec<_>>()
        );
        assert!(
            packets
                .iter()
                .any(|p| p.label == "skills: design / color, engineering / x")
        );
        // A small last share joins a packet with room.
        let mut groups = BTreeMap::new();
        groups.insert(("knowledge".to_owned(), "a".to_owned()), files(60, "a"));
        groups.insert(("knowledge".to_owned(), "b".to_owned()), files(12, "b"));
        let packets = pack(&groups);
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].label, "knowledge: a, b");
        assert_eq!(packets[0].files.len(), 72);
    }
}
