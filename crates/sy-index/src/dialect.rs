//! The dialect layer (plan 18 §5.1, D244, Stage L item L0.3): the index reads any workspace shape
//! through an adapter that maps the shape's folders onto the model's types.
//!
//! A [`Dialect`] does two jobs. It says how well a workspace's files fit its signs, and it
//! classifies each file. The built-in dialects are data (`docs/model/dialects/*.dialect.json`,
//! in the shape of `dialect.schema.json`), loaded here:
//!
//! | Dialect | Signs | Rules |
//! |---|---|---|
//! | `layered` | `03-skills/` with `06-context/`, `07-projects/`, `08-knowledge/` or `.wsx/` | the files `wsx` adds, then `snds-workspace.layout.json` |
//! | `para` | `*Areas/` and `*Resources/`, with `*Projects/` or an archive | PARA's folders, then `obsidian-vault.layout.json` |
//! | `zettelkasten` | a note named by a 12-digit timestamp, or a slip-box folder | permanent, literature, fleeting and structure notes, then the vault's |
//! | `neutral` | none: the fallback | a few common files, then the vault's, then everything else as `data` (`unclassified`) |
//!
//! Detection is ordered and explainable. Every dialect whose signs hold gets a score: one point
//! per sign that held. The highest score wins; a tie goes to the dialect listed first. When no
//! dialect's signs hold, the fallback is used, so detection never fails.
//!
//! A bare [`Layout`] is also a dialect (with no signs), so every caller that opens the index
//! with a layout map keeps working, with the same classes and the same cache.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use sy_model::dialect::{DialectDef, Fit};
use sy_model::layout::{Class, Layout};
use sy_model::node::NodeType;

/// A workspace shape: its signs and how it classifies files.
pub trait Dialect: Send + Sync + fmt::Debug {
    /// A short slug, such as `layered`.
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    /// The neutral dialect used when no other fits.
    fn is_fallback(&self) -> bool {
        false
    }
    /// How well these workspace-relative files (`/` separators) fit the dialect's signs, or
    /// `None` when they don't.
    fn fit(&self, files: &[&str]) -> Option<Fit>;
    /// The full layout map the dialect resolves to.
    fn layout(&self) -> &Layout;
    /// The class of one workspace-relative path. Unknown files are reported, never dropped.
    fn classify(&self, path: &str) -> Class<'_> {
        self.layout().classify(path)
    }
    /// Changes whenever the dialect would classify any file differently. The index rebuilds its
    /// cache when it changes.
    fn fingerprint(&self) -> String {
        format!("{:?}", self.layout())
    }
}

/// A layout map on its own: a dialect with no signs. Its fingerprint is the one the index used
/// before the dialect layer, so an existing index isn't rebuilt.
impl Dialect for Layout {
    fn id(&self) -> &str {
        "layout-map"
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn fit(&self, _: &[&str]) -> Option<Fit> {
        None
    }
    fn layout(&self) -> &Layout {
        self
    }
}

impl Dialect for Arc<dyn Dialect> {
    fn id(&self) -> &str {
        (**self).id()
    }
    fn name(&self) -> &str {
        (**self).name()
    }
    fn is_fallback(&self) -> bool {
        (**self).is_fallback()
    }
    fn fit(&self, files: &[&str]) -> Option<Fit> {
        (**self).fit(files)
    }
    fn layout(&self) -> &Layout {
        (**self).layout()
    }
    fn classify(&self, path: &str) -> Class<'_> {
        (**self).classify(path)
    }
    fn fingerprint(&self) -> String {
        (**self).fingerprint()
    }
}

/// A dialect read from a `*.dialect.json` file, with its layout resolved.
#[derive(Debug, Clone)]
pub struct DataDialect {
    pub def: DialectDef,
    layout: Layout,
}

impl DataDialect {
    /// The subtype the fallback gives a file no rule matched (as `data`).
    pub const UNCLASSIFIED: &'static str = "unclassified";
}

impl Dialect for DataDialect {
    fn id(&self) -> &str {
        &self.def.id
    }
    fn name(&self) -> &str {
        &self.def.name
    }
    fn is_fallback(&self) -> bool {
        self.def.fallback
    }
    fn fit(&self, files: &[&str]) -> Option<Fit> {
        self.def.detect.as_ref()?.fit(files.iter().copied())
    }
    fn layout(&self) -> &Layout {
        &self.layout
    }
    /// The fallback never leaves a file unknown: one no rule matched is `data`, `unclassified`.
    /// A rule can't say "after the rules this dialect extends", so this one line is code.
    fn classify(&self, path: &str) -> Class<'_> {
        match self.layout.classify(path) {
            Class::Unknown if self.def.fallback => Class::Typed {
                node_type: NodeType::Data,
                subtype: Some(Self::UNCLASSIFIED),
            },
            c => c,
        }
    }
    fn fingerprint(&self) -> String {
        format!(
            "dialect {} fallback={} {:?}",
            self.def.id, self.def.fallback, self.layout
        )
    }
}

/// The built-in layout maps a dialect may extend, by id (the file name before `.layout.json`).
pub const LAYOUT_MAPS: [(&str, &str); 7] = [
    (
        "snds-workspace",
        include_str!("../../../docs/model/dialects/snds-workspace.layout.json"),
    ),
    (
        "wsx-flat",
        include_str!("../../../docs/model/dialects/wsx-flat.layout.json"),
    ),
    (
        "claude-skills",
        include_str!("../../../docs/model/dialects/claude-skills.layout.json"),
    ),
    (
        "cursor-rules",
        include_str!("../../../docs/model/dialects/cursor-rules.layout.json"),
    ),
    (
        "obsidian-vault",
        include_str!("../../../docs/model/dialects/obsidian-vault.layout.json"),
    ),
    (
        "agents-md",
        include_str!("../../../docs/model/dialects/agents-md.layout.json"),
    ),
    (
        "plain",
        include_str!("../../../docs/model/dialects/plain.layout.json"),
    ),
];

/// The built-in dialects, in detection order (a tie goes to the earlier one). The fallback is last.
pub const BUILTIN: [(&str, &str); 4] = [
    (
        "layered",
        include_str!("../../../docs/model/dialects/layered.dialect.json"),
    ),
    (
        "para",
        include_str!("../../../docs/model/dialects/para.dialect.json"),
    ),
    (
        "zettelkasten",
        include_str!("../../../docs/model/dialects/zettelkasten.dialect.json"),
    ),
    (
        "neutral",
        include_str!("../../../docs/model/dialects/neutral.dialect.json"),
    ),
];

/// A built-in layout map by id.
pub fn layout_map(id: &str) -> Result<Layout, String> {
    let (_, json) = LAYOUT_MAPS
        .iter()
        .find(|(n, _)| *n == id)
        .ok_or_else(|| format!("no dialect or layout map named {id}"))?;
    Layout::from_json(json)
}

/// Which dialect a workspace was read in, and why.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Detected {
    pub dialect: String,
    /// The winner's score: how many of its signs held. 0 for the fallback.
    pub score: usize,
    /// The signs that held, each with the first file that matched it.
    pub evidence: Vec<String>,
    /// The other dialects whose signs held, as (id, score), best first.
    pub also: Vec<(String, usize)>,
}

/// An ordered set of dialects with exactly one fallback.
#[derive(Debug, Clone)]
pub struct Dialects {
    list: Vec<Arc<dyn Dialect>>,
}

impl Dialects {
    /// The four built-in dialects: layered, PARA, Zettelkasten and the neutral fallback.
    pub fn builtin() -> Self {
        let mut d = Dialects { list: Vec::new() };
        for (id, json) in BUILTIN {
            d.push(json)
                .unwrap_or_else(|e| panic!("built-in dialect {id}: {e}"));
        }
        d
    }

    /// Adds a dialect from its JSON, checked against `dialect.schema.json`. It goes before the
    /// fallback, after the dialects already listed, so a tie still goes to a built-in one. It may
    /// extend a dialect already listed or a built-in layout map.
    pub fn add(&mut self, json: &str) -> Result<(), String> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        sy_model::schema::Schemas::load()?
            .validate("dialect", &value)
            .map_err(|e| e.join("; "))?;
        self.push(json)
    }

    fn push(&mut self, json: &str) -> Result<(), String> {
        let def = DialectDef::from_json(json)?;
        if self.get(&def.id).is_some() {
            return Err(format!("a dialect named {} is already listed", def.id));
        }
        if def.fallback && self.list.iter().any(|d| d.is_fallback()) {
            return Err(format!(
                "dialect {}: there is already a fallback ({})",
                def.id,
                self.fallback().id()
            ));
        }
        let layout = def.resolve(|parent| match self.get(parent) {
            Some(d) => Ok(d.layout().clone()),
            None => layout_map(parent),
        })?;
        let dialect: Arc<dyn Dialect> = Arc::new(DataDialect { def, layout });
        let at = self
            .list
            .iter()
            .position(|d| d.is_fallback())
            .unwrap_or(self.list.len());
        self.list.insert(at, dialect);
        Ok(())
    }

    /// The dialect ids, in detection order.
    pub fn ids(&self) -> Vec<&str> {
        self.list.iter().map(|d| d.id()).collect()
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn Dialect>> {
        self.list.iter().find(|d| d.id() == id).cloned()
    }

    /// The neutral dialect. Every set built by [`Dialects::builtin`] has one.
    pub fn fallback(&self) -> Arc<dyn Dialect> {
        self.list
            .iter()
            .find(|d| d.is_fallback())
            .cloned()
            .expect("a dialect set always has a fallback")
    }

    /// Picks the dialect for these workspace-relative files. Never fails: with no fit, it's
    /// the fallback.
    pub fn detect_files(&self, files: &[&str]) -> (Arc<dyn Dialect>, Detected) {
        let mut fits: Vec<(usize, &Arc<dyn Dialect>, Fit)> = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, d)| !d.is_fallback())
            .filter_map(|(i, d)| d.fit(files).map(|f| (i, d, f)))
            .collect();
        // Best score first; on a tie, the earlier dialect.
        fits.sort_by(|a, b| b.2.score.cmp(&a.2.score).then(a.0.cmp(&b.0)));
        let also = |skip: usize| {
            fits.iter()
                .skip(skip)
                .map(|(_, d, f)| (d.id().to_owned(), f.score))
                .collect()
        };
        match fits.first() {
            Some((_, d, f)) => (
                (*d).clone(),
                Detected {
                    dialect: d.id().to_owned(),
                    score: f.score,
                    evidence: f.evidence.clone(),
                    also: also(1),
                },
            ),
            None => {
                let fb = self.fallback();
                let detected = Detected {
                    dialect: fb.id().to_owned(),
                    score: 0,
                    evidence: vec![],
                    also: also(0),
                };
                (fb, detected)
            }
        }
    }

    /// Picks the dialect for a workspace folder, from the same files a full index would read
    /// (the walk's ignore rules, never inside `.git` or a nested repository).
    pub fn detect(&self, root: &Path) -> (Arc<dyn Dialect>, Detected) {
        let (stats, _) = crate::index::walk(root);
        let files: Vec<&str> = stats.iter().map(|s| s.rel.as_str()).collect();
        self.detect_files(&files)
    }
}

impl Default for Dialects {
    fn default() -> Self {
        Self::builtin()
    }
}
