//! T4 (Stage 3 item 8): each other-format fixture in `corpus/t4/` is detected as the dialect it's
//! named for, every file is accounted for by that dialect's layout map, and its plan writes it
//! back byte for byte.

use std::path::{Path, PathBuf};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/t4")
}

#[test]
fn every_format_is_detected_accounted_for_and_round_trips() {
    let mut seen = 0;
    for entry in std::fs::read_dir(corpus()).unwrap().flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let inv = sy_plan::inventory::inventory(&dir, None).unwrap();
        assert_eq!(
            inv.dialect.dialect, name,
            "{name}: detected as {} ({:?})",
            inv.dialect.dialect, inv.dialect.evidence
        );
        assert!(
            inv.unknown.is_empty(),
            "{name}: no rule for {:?}",
            inv.unknown
        );
        assert!(
            (inv.accounted - 1.0).abs() < f64::EPSILON,
            "{name}: {} accounted",
            inv.accounted
        );

        let layout = sy_plan::dialect::layout(&name).unwrap();
        let plan = sy_plan::from_folder(&dir, layout, &name, &name).unwrap();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("copy");
        sy_plan::write(&plan, Some(&dir), &dest).unwrap();
        assert_eq!(
            sy_plan::folder_files(&dir),
            sy_plan::folder_files(&dest),
            "{name}"
        );
        for f in sy_plan::folder_files(&dir) {
            assert_eq!(
                std::fs::read(dir.join(&f)).unwrap(),
                std::fs::read(dest.join(&f)).unwrap(),
                "{name}: {f}"
            );
        }
        seen += 1;
    }
    assert_eq!(seen, 6, "the six formats");
}
