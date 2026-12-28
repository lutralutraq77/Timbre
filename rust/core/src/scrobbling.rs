//! Tells Last.fm what plays. The account itself is kept safe by the app around the core.

use crate::{Player, Result};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use timbre_lastfm::{Account, Answer, Listening, Pending, Web, ADDRESS};

struct Line(reqwest::Client);

impl Web for Line {
    async fn post(&self, form: &[(&str, &str)]) -> Result<Answer> {
        // The error itself could name what was sent
        let lost = |_| "Last.fm can't be reached".to_string();
        let answer = self.0.post(ADDRESS).form(form).timeout(Duration::from_secs(15)).send().await.map_err(lost)?;
        Ok(Answer { status: answer.status().as_u16(), body: answer.text().await.map_err(lost)? })
    }
}

#[derive(Default)]
struct State {
    account: Option<Account>,
    pending: Option<Arc<Pending>>,
    error: String,
}

pub struct Scrobbling {
    web: Line,
    state: Mutex<State>,
}

impl Scrobbling {
    pub fn new(http: reqwest::Client) -> Arc<Scrobbling> {
        Arc::new(Scrobbling { web: Line(http), state: Mutex::default() })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// For the screens, without any key
    pub fn shown(&self) -> Value {
        let state = self.state();
        json!({ "name": state.account.as_ref().map(|account| &account.username), "pending": state.pending.is_some(), "error": state.error })
    }

    /// The address to open in the browser
    pub async fn connect(&self, key: &str, secret: &str) -> Result<String> {
        let pending = timbre_lastfm::connect(&self.web, key, secret).await?;
        let address = pending.address();
        self.state().pending = Some(Arc::new(pending));
        Ok(address)
    }

    /// The account, for the app to keep
    pub async fn finish(&self) -> Result<Value> {
        let pending = self.state().pending.clone().ok_or("Connect to Last.fm first.")?;
        let account = timbre_lastfm::finish(&self.web, &pending).await?;
        let kept = json!(account);
        *self.state() = State { account: Some(account), ..State::default() };
        Ok(kept)
    }

    /// The account that the app kept, or none
    pub fn set(&self, account: Option<&str>) -> Result<()> {
        let account = account.map(serde_json::from_str).transpose().map_err(|_| "The Last.fm account could not be read.")?;
        *self.state() = State { account, ..State::default() };
        Ok(())
    }

    /// Follows the player for as long as the app runs
    pub async fn follow(self: Arc<Self>, player: Arc<Player>) {
        let mut listening = Listening::default();
        loop {
            let status = player.status();
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
            // Loading isn't listening
            let event = listening.update(status.song.as_deref(), status.playing && !status.loading, status.duration, now);
            let account = self.state().account.clone();
            if let (Some(event), Some(account)) = (event, account) {
                let mine = self.clone();
                tokio::spawn(async move {
                    let error = timbre_lastfm::send(&mine.web, &account, &event).await.err().unwrap_or_default();
                    let mut state = mine.state();
                    if state.account.as_ref() == Some(&account) {
                        state.error = error;
                    }
                });
            }
            tokio::time::sleep(Duration::from_millis(if status.playing { 500 } else { 2000 })).await;
        }
    }
}
