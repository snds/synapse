//! The identity round trip on a real snapshot (local only: `SY_LIVE_ROOT=<snapshot>`): the
//! folder's plan, written into an empty folder, reproduces every file byte for byte.

use std::path::PathBuf;

#[test]
#[ignore = "needs SY_LIVE_ROOT"]
fn a_snapshot_round_trips() {
    let Some(root) = std::env::var_os("SY_LIVE_ROOT").map(PathBuf::from) else {
        return;
    };
    let layout = sy_model::layout::Layout::from_json(include_str!(
        "../../../docs/model/dialects/snds-workspace.layout.json"
    ))
    .unwrap();
    let t = std::time::Instant::now();
    let plan = sy_plan::from_folder(&root, layout, "snapshot", "snds-workspace").unwrap();
    let planned = t.elapsed();
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("copy");
    let w = sy_plan::write(&plan, Some(&root), &dest).unwrap();
    let on_disk = sy_plan::folder_files(&root);
    let written = sy_plan::folder_files(&dest);
    let missing: Vec<&String> = on_disk.iter().filter(|f| !written.contains(f)).collect();
    println!(
        "plan: {} files, {} nodes, {} edges in {:?}; wrote {} files, {} bytes; snapshot has {} files, {} not in the plan",
        plan.files.len(),
        plan.nodes.len(),
        plan.edges.len(),
        planned,
        w.files,
        w.bytes,
        on_disk.len(),
        missing.len()
    );
    for f in missing.iter().take(10) {
        println!("  not planned: {f}");
    }
    println!(
        "links: {}, excluded: {}",
        plan.links.len(),
        plan.excluded.len()
    );
    for e in &plan.excluded {
        println!("  excluded: {} ({})", e.path, e.reason);
    }
    // Every entry accounted for: written, or excluded with a reason.
    let accounted = written.len() + plan.excluded.len();
    assert_eq!(
        accounted,
        on_disk.len(),
        "every entry is written or excluded"
    );
    for f in &written {
        let (a, b) = (root.join(f), dest.join(f));
        if std::fs::symlink_metadata(&a)
            .unwrap()
            .file_type()
            .is_symlink()
        {
            assert_eq!(
                std::fs::read_link(&a).unwrap(),
                std::fs::read_link(&b).unwrap(),
                "{f}"
            );
        } else {
            assert_eq!(
                std::fs::read(&a).unwrap(),
                std::fs::read(&b).unwrap(),
                "{f}"
            );
        }
    }
}
