//! Sources read in place, watched and re-listed into the one index (Stage L L3.2). These use the
//! system's file events, so they fail inside a sandbox that blocks them; run them outside it.

use std::path::Path;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sy_index::items::{ItemQuery, ListedItem, SourceListing};
use sy_index::{Dialects, Index, ItemsChange};
use sy_model::sources::{ItemKind, Source, SourceKind, SourcesLock};
use sy_service::source_watch::{Heard, Relist, SourceWatch};
use sy_service::watch;

/// A stand-in connector: every `.md` file in the folder is a skill.
fn lister(dir: &Path) -> Arc<Relist> {
    let dir = dir.to_path_buf();
    Arc::new(move |id: &str| {
        let rd = std::fs::read_dir(&dir).map_err(|e| e.to_string())?;
        let mut items: Vec<ListedItem> = rd
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.strip_suffix(".md")
                    .map(|stem| ListedItem::new(n.clone(), ItemKind::Skill, stem))
            })
            .collect();
        items.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(SourceListing {
            source: id.to_owned(),
            format: "folder".to_owned(),
            items,
            ..SourceListing::default()
        })
    })
}

#[test]
fn a_change_in_a_watched_folder_relists_its_source() {
    let ws = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    std::fs::write(src.path().join("one.md"), "# One\n").unwrap();
    let (dialect, _) = Dialects::builtin().detect(ws.path());
    let mut ix = Index::open_in_memory(ws.path(), dialect).unwrap();
    ix.refresh().unwrap();
    ix.sync_items(None).unwrap();
    let mine = Source {
        id: "mine".to_owned(),
        kind: SourceKind::GitRepo,
        location: src.path().to_string_lossy().into_owned(),
        git_ref: None,
        enabled: true,
        muted: false,
        rank: 2,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    };
    ix.set_lock(&SourcesLock {
        sources: vec![mine],
        ..SourcesLock::default()
    })
    .unwrap();
    let ix = Arc::new(Mutex::new(ix));
    let (tx, rx) = channel::<(String, Result<ItemsChange, String>)>();
    let tx = Mutex::new(tx);
    let heard: Arc<Heard> = Arc::new(move |id: &str, r| {
        let _ = tx.lock().unwrap().send((id.to_owned(), r));
    });
    let (_w, failed) = SourceWatch::start(
        ix.clone(),
        vec![("mine".to_owned(), src.path().to_path_buf())],
        watch::Timing::default(),
        lister(src.path()),
        heard,
    );
    assert!(failed.is_empty(), "{failed:?}");
    std::thread::sleep(Duration::from_millis(400));
    while rx.try_recv().is_ok() {}

    std::fs::write(src.path().join("two.md"), "# Two\n").unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let (id, r) = rx.recv_timeout(left).expect("the folder's change is heard");
        assert_eq!(id, "mine");
        let change = r.expect("listed");
        if change.added.iter().any(|a| a.path == "two.md") {
            break;
        }
    }
    let ix = ix.lock().unwrap();
    let mine = ix
        .items(&ItemQuery {
            source: Some("mine".to_owned()),
            ..ItemQuery::default()
        })
        .unwrap();
    assert_eq!(mine.len(), 2);
}
