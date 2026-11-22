use super::*;

#[test]
fn cosine_of_a_vector_with_itself_is_one_and_with_nothing_is_zero() {
    let mut a = [0.0f32; DIM];
    a[0] = 3.0;
    a[1] = 4.0;
    assert!((cosine(&a, &a) - 1.0).abs() < 1e-6);
    let zero = [0.0f32; DIM];
    assert_eq!(cosine(&a, &zero), 0.0);
    let mut b = [0.0f32; DIM];
    b[2] = 1.0;
    assert_eq!(cosine(&a, &b), 0.0);
}

#[test]
fn every_pin_is_a_sha256() {
    for (n, h) in SOURCE.iter().chain(SHIPPED) {
        assert_eq!(h.len(), 64, "{n}");
        assert!(
            h.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "{n}"
        );
    }
    assert!(SHIPPED.iter().any(|(n, _)| *n == WEIGHTS));
    assert!(SOURCE_BASE.starts_with("https://") && SOURCE_BASE.ends_with('/'));
}

#[test]
fn a_folder_without_the_files_does_not_load() {
    let dir = std::env::temp_dir().join("sy-embed-empty-test");
    let _ = std::fs::create_dir_all(&dir);
    let e = Model::load(&dir).err().expect("no files, no model");
    assert!(e.contains("config.json"), "{e}");
}

#[test]
fn a_file_that_does_not_match_its_pin_is_refused() {
    let dir = std::env::temp_dir().join("sy-embed-badpin-test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.json"), "{}").unwrap();
    let e = Model::load(&dir).err().expect("a wrong file, no model");
    assert!(e.contains("doesn't match its pin"), "{e}");
}

/// The model, or a clear note that the model tests are skipped.
pub(crate) fn model() -> Option<&'static Model> {
    let m = shared();
    if m.is_none() {
        eprintln!(
            "SKIPPED: the matching model isn't cached. Run \
             `cargo run -p sy-embed --features fetch --bin sy-embed-fetch` to fetch it \
             (or set {DIR_ENV} to a folder holding it)."
        );
    }
    m
}

#[test]
fn vectors_have_length_one_and_the_same_text_gives_the_same_numbers() {
    let Some(m) = model() else { return };
    let a = m.embed(&["I write long-form fiction"]).unwrap();
    let b = m
        .embed(&["something else first", "I write long-form fiction"])
        .unwrap();
    assert_eq!(
        a[0], b[1],
        "a text's vector doesn't depend on the rest of the call"
    );
    let again = m.embed(&["I write long-form fiction"]).unwrap();
    assert_eq!(a, again);
    let norm: f32 = a[0].iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!((norm - 1.0).abs() < 1e-4, "{norm}");
}

#[test]
fn meaning_is_closer_than_unrelated_text() {
    let Some(m) = model() else { return };
    let v = m
        .embed(&[
            "I write novels and short stories",
            "a style guide for your writing voice",
            "track investors for a fundraising round",
        ])
        .unwrap();
    let near = cosine(&v[0], &v[1]);
    let far = cosine(&v[0], &v[2]);
    assert!(near > far, "writing {near} vs fundraising {far}");
}

#[cfg(feature = "fetch")]
#[test]
fn half_size_weights_keep_names_and_shapes_and_are_the_same_each_time() {
    use safetensors::{Dtype, SafeTensors, tensor::TensorView};
    let a: Vec<u8> = [1.0f32, -2.5, 0.125, 65504.0]
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let b: Vec<u8> = [7i64].iter().flat_map(|i| i.to_le_bytes()).collect();
    let src = safetensors::serialize(
        vec![
            (
                "w".to_owned(),
                TensorView::new(Dtype::F32, vec![2, 2], &a).unwrap(),
            ),
            (
                "ids".to_owned(),
                TensorView::new(Dtype::I64, vec![1], &b).unwrap(),
            ),
        ],
        None,
    )
    .unwrap();
    let out = fetch::half(&src).unwrap();
    assert_eq!(out, fetch::half(&src).unwrap());
    let st = SafeTensors::deserialize(&out).unwrap();
    let w = st.tensor("w").unwrap();
    assert_eq!(w.dtype(), Dtype::F16);
    assert_eq!(w.shape(), &[2, 2]);
    let vals: Vec<f32> = w
        .data()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| half::f16::from_le_bytes(*c).to_f32())
        .collect();
    assert_eq!(vals, vec![1.0, -2.5, 0.125, 65504.0]);
    assert_eq!(st.tensor("ids").unwrap().dtype(), Dtype::I64);
}
