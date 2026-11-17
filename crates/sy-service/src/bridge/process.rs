//! Runs one agent program: a clean environment, the prompt on stdin, each output line handed on
//! as it comes, and the whole group stopped on request or at the time limit.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::Launch;

/// How long output is still read once the program has ended (a child it left may hold it open).
const GRACE: Duration = Duration::from_secs(2);
/// The most of the program's error output kept, from its end.
pub const STDERR_TAIL: usize = 4000;

/// How a run ended.
#[derive(Debug, Default)]
pub struct Exit {
    pub code: Option<i32>,
    pub timed_out: bool,
    pub stopped: bool,
    /// The end of its error output.
    pub stderr: String,
    /// It never started: why.
    pub failed_to_start: Option<String>,
}

fn tail(b: &[u8], n: usize) -> String {
    let s = String::from_utf8_lossy(b);
    let start = s.len().saturating_sub(n);
    let start = (start..=s.len())
        .find(|i| s.is_char_boundary(*i))
        .unwrap_or(s.len());
    s[start..].to_owned()
}

/// Stops the program and, on Linux and macOS, everything in its process group.
fn stop_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .env_clear()
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// Runs `launch` with `input` on stdin. Only `launch.env` reaches the program: nothing of this
/// process's own environment does.
pub fn run(
    launch: &Launch,
    input: &str,
    timeout: Duration,
    stop: &AtomicBool,
    on_line: &mut dyn FnMut(&str),
) -> Exit {
    let mut cmd = Command::new(&launch.program);
    cmd.args(&launch.args)
        .env_clear()
        .envs(launch.env.iter().map(|(k, v)| (k, v)))
        .current_dir(&launch.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Exit {
                failed_to_start: Some(format!("{} didn't start: {e}", launch.program.display())),
                ..Exit::default()
            };
        }
    };
    let mut stdin = child.stdin.take();
    let input = input.to_owned();
    std::thread::spawn(move || {
        if let Some(s) = stdin.as_mut() {
            let _ = s.write_all(input.as_bytes());
        }
        drop(stdin);
    });
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let err_buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    if let Some(mut err) = child.stderr.take() {
        let sink = err_buf.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = err.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if let Ok(mut b) = sink.lock() {
                    b.extend_from_slice(&chunk[..n]);
                    let over = b.len().saturating_sub(STDERR_TAIL * 2);
                    b.drain(..over);
                }
            }
        });
    }
    let start = Instant::now();
    let mut exit = Exit::default();
    let mut ended_at: Option<Instant> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(line) => on_line(&line),
            // The output closed: everything was read.
            Err(mpsc::RecvTimeoutError::Disconnected) if ended_at.is_some() => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if ended_at.is_none() {
            if let Ok(Some(status)) = child.try_wait() {
                exit.code = status.code();
                ended_at = Some(Instant::now());
            } else if stop.load(Ordering::SeqCst) {
                exit.stopped = true;
                stop_group(&mut child);
            } else if start.elapsed() >= timeout {
                exit.timed_out = true;
                stop_group(&mut child);
            }
        } else if ended_at.is_some_and(|t| t.elapsed() >= GRACE) {
            // Something the program started still holds its output.
            stop_group(&mut child);
            while let Ok(line) = rx.try_recv() {
                on_line(&line);
            }
            break;
        }
    }
    let _ = child.wait();
    exit.stderr = err_buf
        .lock()
        .map(|b| tail(&b, STDERR_TAIL))
        .unwrap_or_default();
    exit
}
