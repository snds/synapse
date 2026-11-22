//! The pinned download against a tiny server on this machine: no network.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use sy_models::{DownloadError, ModelSpec, Models, Progress, Status};

/// What the server does with each request.
#[derive(Clone, Copy)]
enum Mode {
    /// Answers ranges with 206.
    Ranges,
    /// Ignores ranges: always the whole file with 200.
    NoRanges,
}

struct Server {
    url: String,
    /// The `Range` header of each request, in order.
    ranges: Arc<Mutex<Vec<Option<String>>>>,
}

/// Serve `body` at `/model.gguf`. The first request is cut off after `cut_first` bytes, when set.
fn serve(body: Vec<u8>, mode: Mode, cut_first: Option<usize>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
    let ranges = Arc::new(Mutex::new(Vec::new()));
    let seen = ranges.clone();
    std::thread::spawn(move || {
        for (i, stream) in listener.incoming().enumerate() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut range = None;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("range")
                {
                    range = Some(value.trim().to_owned());
                }
            }
            seen.lock().unwrap().push(range.clone());
            let start = match (mode, &range) {
                (Mode::Ranges, Some(r)) => r
                    .strip_prefix("bytes=")
                    .and_then(|r| r.strip_suffix('-'))
                    .and_then(|n| n.parse::<usize>().ok()),
                _ => None,
            };
            let head = match start {
                Some(s) if s >= body.len() => {
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
                }
                Some(s) => format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                    body.len() - s,
                    s,
                    body.len() - 1,
                    body.len()
                ),
                None => format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                ),
            };
            let _ = stream.write_all(head.as_bytes());
            let from = start.filter(|s| *s < body.len()).unwrap_or(0);
            let mut slice = if head.contains(" 416 ") {
                &body[..0]
            } else {
                &body[from..]
            };
            if i == 0
                && let Some(cut) = cut_first
            {
                slice = &slice[..cut.min(slice.len())];
            }
            let _ = stream.write_all(slice);
            let _ = stream.flush();
        }
    });
    Server { url, ranges }
}

/// Bytes that look like nothing in particular, the same every run.
fn body(len: usize) -> Vec<u8> {
    let mut x: u32 = 0x9e37_79b9;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn spec(url: &str, bytes: &[u8]) -> ModelSpec {
    ModelSpec {
        id: "writer".into(),
        file_name: "model.gguf".into(),
        url: url.into(),
        sha256: sha(bytes),
        size: bytes.len() as u64,
    }
}

fn keep_going(_: Progress) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

#[test]
fn a_good_hash_is_moved_into_place_and_recorded_ready() {
    let bytes = body(300_000);
    let server = serve(bytes.clone(), Mode::Ranges, None);
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let spec = spec(&server.url, &bytes);

    let mut seen = Vec::new();
    let rec = models
        .download(&spec, &mut |p| {
            seen.push(p);
            ControlFlow::Continue(())
        })
        .unwrap();

    assert_eq!(std::fs::read(models.file_path(&spec)).unwrap(), bytes);
    assert!(!models.partial_path(&spec).exists());
    assert_eq!(rec.status, Status::Ready);
    assert_eq!(rec.bytes, bytes.len() as u64);
    assert_eq!(rec.sha256.as_deref(), Some(spec.sha256.as_str()));
    assert!(rec.downloaded_at.is_some() && rec.last_used.is_some());
    assert_eq!(models.record("writer").unwrap(), rec, "state.json agrees");

    assert!(seen.windows(2).all(|w| w[0].done < w[1].done));
    assert_eq!(
        seen.last(),
        Some(&Progress {
            done: bytes.len() as u64,
            total: bytes.len() as u64
        })
    );

    // Ready already: no second request.
    models.download(&spec, &mut keep_going).unwrap();
    assert_eq!(server.ranges.lock().unwrap().len(), 1);
}

#[test]
fn a_wrong_hash_deletes_the_file_and_fails() {
    let bytes = body(100_000);
    let server = serve(bytes.clone(), Mode::Ranges, None);
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let mut spec = spec(&server.url, &bytes);
    spec.sha256 = sha(b"some other file");

    let err = models.download(&spec, &mut keep_going).unwrap_err();
    assert!(matches!(err, DownloadError::HashMismatch { .. }), "{err:?}");
    assert!(!models.file_path(&spec).exists());
    assert!(!models.partial_path(&spec).exists());
    let rec = models.record("writer").unwrap();
    assert_eq!(rec.status, Status::Failed);
    assert_eq!(rec.bytes, 0);
    assert!(rec.error.unwrap().contains("deleted"));
}

#[test]
fn a_broken_download_resumes_with_a_range_request() {
    let bytes = body(250_000);
    let server = serve(bytes.clone(), Mode::Ranges, Some(70_000));
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let spec = spec(&server.url, &bytes);

    let err = models.download(&spec, &mut keep_going).unwrap_err();
    assert!(
        matches!(
            err,
            DownloadError::Network(_) | DownloadError::Incomplete { .. }
        ),
        "{err:?}"
    );
    assert_eq!(
        std::fs::metadata(models.partial_path(&spec)).unwrap().len(),
        70_000
    );
    let rec = models.record("writer").unwrap();
    assert_eq!((rec.status, rec.bytes), (Status::Failed, 70_000));

    let rec = models.download(&spec, &mut keep_going).unwrap();
    assert_eq!(rec.status, Status::Ready);
    assert_eq!(std::fs::read(models.file_path(&spec)).unwrap(), bytes);
    assert_eq!(
        *server.ranges.lock().unwrap(),
        vec![None, Some("bytes=70000-".to_owned())]
    );
}

#[test]
fn stopping_keeps_what_arrived_and_the_next_try_resumes() {
    let bytes = body(400_000);
    let server = serve(bytes.clone(), Mode::Ranges, None);
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let spec = spec(&server.url, &bytes);

    let err = models
        .download(&spec, &mut |p| {
            if p.done >= 100_000 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap_err();
    assert!(matches!(err, DownloadError::Stopped), "{err:?}");
    let kept = std::fs::metadata(models.partial_path(&spec)).unwrap().len();
    assert!(kept >= 100_000 && kept < bytes.len() as u64);
    let rec = models.record("writer").unwrap();
    assert_eq!(
        (rec.status, rec.bytes, rec.error),
        (Status::Absent, kept, None)
    );

    models.download(&spec, &mut keep_going).unwrap();
    assert_eq!(std::fs::read(models.file_path(&spec)).unwrap(), bytes);
    assert_eq!(
        server.ranges.lock().unwrap()[1],
        Some(format!("bytes={kept}-"))
    );
}

#[test]
fn a_server_that_ignores_ranges_starts_over_and_still_checks_out() {
    let bytes = body(200_000);
    let server = serve(bytes.clone(), Mode::NoRanges, Some(50_000));
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let spec = spec(&server.url, &bytes);

    models.download(&spec, &mut keep_going).unwrap_err();
    models.download(&spec, &mut keep_going).unwrap();
    assert_eq!(std::fs::read(models.file_path(&spec)).unwrap(), bytes);
}

#[test]
fn a_partial_file_already_whole_is_checked_without_the_network() {
    let bytes = body(10_000);
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    // Nothing listens here: any request would fail.
    let spec = spec("http://127.0.0.1:9/model.gguf", &bytes);
    std::fs::create_dir_all(models.dir()).unwrap();
    std::fs::write(models.partial_path(&spec), &bytes).unwrap();

    let rec = models.download(&spec, &mut keep_going).unwrap();
    assert_eq!(rec.status, Status::Ready);
}

#[test]
fn more_than_the_model_size_is_refused() {
    let bytes = body(50_000);
    let server = serve(bytes.clone(), Mode::Ranges, None);
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));
    let mut spec = spec(&server.url, &bytes);
    spec.size = 20_000;

    let err = models.download(&spec, &mut keep_going).unwrap_err();
    assert!(matches!(err, DownloadError::TooLarge), "{err:?}");
    assert!(!models.partial_path(&spec).exists());
}

#[test]
fn an_unpinned_model_or_a_plain_http_address_is_never_fetched() {
    let dir = tempfile::tempdir().unwrap();
    let models = Models::at(dir.path().join("models"));

    let unpinned = sy_models::writer();
    assert!(
        !unpinned.is_pinned(),
        "set the hash when the release asset exists"
    );
    assert!(matches!(
        models.download(&unpinned, &mut keep_going),
        Err(DownloadError::NotPinned)
    ));

    let mut plain = spec("http://example.com/model.gguf", b"x");
    plain.size = 1;
    assert!(matches!(
        models.download(&plain, &mut keep_going),
        Err(DownloadError::NotHttps(_))
    ));
    assert!(!models.state_path().exists(), "nothing was recorded");
}
