//! FFmpeg, which is on the computer already for today's app: for damaged files, repairs and WebM tags

use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Done {
    pub good: bool,
    /// The end of what it complained about
    pub said: String,
}

/// It says nothing for so long only when it hangs
const STALL: Duration = Duration::from_secs(180);

/// Runs it, and hands each piece of its output to `take`. `cancel` stops it.
pub fn run(arguments: &[&str], cancel: &AtomicBool, mut take: impl FnMut(&[u8])) -> Result<Done, String> {
    let mut child = Command::new("ffmpeg").args(["-hide_banner", "-nostdin"]).args(arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|why| if why.kind() == ErrorKind::NotFound { "Install FFmpeg to use this.".to_string() } else { format!("FFmpeg could not be started: {why}") })?;
    let (mut out, mut errors) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (start, heard) = (Instant::now(), Arc::new(AtomicU64::new(0)));
    let alive = { let heard = heard.clone(); move || heard.store(start.elapsed().as_secs(), Relaxed) };
    let (ended, child) = (AtomicBool::new(false), std::sync::Mutex::new(child));
    std::thread::scope(|scope| {
        let hears = alive.clone();
        let errors = scope.spawn(move || {
            let (mut said, mut piece) = (Vec::new(), [0; 4096]);
            while let Ok(size @ 1..) = errors.read(&mut piece) {
                hears();
                said.extend(&piece[..size]);
                let extra = said.len().saturating_sub(20_000);
                said.drain(..extra);
            }
            String::from_utf8_lossy(&said).into_owned()
        });
        // Its output can only be waited for, so someone else watches the clock
        let (is_over, process) = (&ended, &child);
        let watch = scope.spawn(move || while !is_over.load(Relaxed) {
            let quiet = start.elapsed().as_secs().saturating_sub(heard.load(Relaxed));
            if cancel.load(Relaxed) || quiet > STALL.as_secs() {
                let _ = process.lock().unwrap().kill();
                break;
            }
            std::thread::park_timeout(Duration::from_millis(100));
        });
        let mut piece = vec![0; 1 << 16];
        while let Ok(size @ 1..) = out.read(&mut piece) {
            alive();
            take(&piece[..size]);
        }
        let said = errors.join().unwrap_or_default();
        ended.store(true, Relaxed);
        watch.thread().unpark();
        let _ = watch.join();
        let good = child.lock().unwrap().wait().is_ok_and(|status| status.success());
        if cancel.load(Relaxed) { Err(crate::tasks::CANCELLED.into()) } else { Ok(Done { good, said }) }
    })
}

/// The same, one line at a time
pub fn lines(arguments: &[&str], cancel: &AtomicBool, mut take: impl FnMut(&str)) -> Result<Done, String> {
    let mut rest = Vec::new();
    run(arguments, cancel, |piece| {
        rest.extend_from_slice(piece);
        let Some(end) = rest.iter().rposition(|byte| *byte == b'\n') else { return };
        let whole: Vec<u8> = rest.drain(..=end).collect();
        BufReader::new(&whole[..]).lines().map_while(Result::ok).for_each(|line| take(&line));
    })
}
