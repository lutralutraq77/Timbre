//! Asks other places than YouTube, for the app around the core

use crate::{Core, Result};
use std::fs::File;
use std::future::Future;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

pub struct Answer {
    pub status: u16,
    pub bytes: Vec<u8>,
}

/// Waits half a minute at most, and asks now and then whether to go on
async fn patient<T>(answer: impl Future<Output = T>, mut go_on: impl FnMut() -> bool) -> Result<T> {
    let mut answer = std::pin::pin!(answer);
    for _ in 0..60 {
        if let Ok(answer) = tokio::time::timeout(Duration::from_millis(500), &mut answer).await {
            return Ok(answer);
        }
        if !go_on() {
            return Err("Cancelled".into());
        }
    }
    Err("The connection was lost.".into())
}

impl Core {
    /// Fetches something small. `None` if the place can't be reached.
    pub fn fetch(&self, address: &str, agent: &str) -> Option<Answer> {
        const MOST: usize = 8 << 20;
        self.runtime.block_on(async {
            let mut answer = self.http.get(address).header("User-Agent", agent).timeout(Duration::from_secs(20)).send().await.ok()?;
            let (status, mut bytes) = (answer.status().as_u16(), Vec::new());
            while let Some(piece) = answer.chunk().await.ok()? {
                bytes.extend(piece);
                if bytes.len() > MOST {
                    return None;
                }
            }
            Some(Answer { status, bytes })
        })
    }

    /// Fetches a file. `progress` gets how much came, and of how much if that is known; its no ends it.
    pub fn fetch_file(&self, address: &str, agent: &str, to: &Path, mut progress: impl FnMut(u64, Option<u64>) -> bool) -> Result<()> {
        let mut out = File::create(to).map_err(|why| format!("Could not save the file: {why}"))?;
        self.runtime.block_on(async {
            let lost = |_| "The connection was lost.".to_string();
            let mut answer = patient(self.http.get(address).header("User-Agent", agent).send(), || progress(0, None)).await?.map_err(lost)?;
            if !answer.status().is_success() {
                return Err("The file could not be downloaded.".into());
            }
            let (all, mut come) = (answer.content_length(), 0u64);
            loop {
                let piece = patient(answer.chunk(), || progress(come, all)).await?.map_err(lost)?;
                let Some(piece) = piece else { break };
                come += piece.len() as u64;
                out.write_all(&piece).map_err(|why| format!("Could not save the file: {why}"))?;
                if !progress(come, all) {
                    return Err("Cancelled".into());
                }
            }
            if come == 0 || all.is_some_and(|all| all != come) { Err("The connection was lost.".into()) } else { Ok(()) }
        })
    }
}
