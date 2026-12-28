//! Tells Last.fm what the user listens to, by the rules of today's Android app. The app gives the
//! connection to the internet, keeps the account safe, and says what plays.

mod listening;
mod md5;
mod waiting;

pub use listening::{Event, Listening};
pub use waiting::{flush, Waiting};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use timbre_library::Song;

/// Where every request goes
pub const ADDRESS: &str = "https://ws.audioscrobbler.com/2.0/";

pub struct Answer {
    pub status: u16,
    pub body: String,
}

pub trait Web: Sync {
    /// Sends a form (`application/x-www-form-urlencoded`) to [`ADDRESS`], for 15 seconds at most.
    /// An answer with an error status is an answer too. Keep the form out of logs: it holds keys.
    fn post(&self, form: &[(&str, &str)]) -> impl Future<Output = Result<Answer, String>> + Send;
}

/// The names are those that today's app keeps under lock and key, so its account can be read.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    api_key: String,
    api_secret: String,
    session: String,
    #[serde(default)]
    pub username: String,
}

/// Waits for the user to say yes in the browser
pub struct Pending {
    api_key: String,
    api_secret: String,
    token: String,
}

impl Pending {
    /// Open this in the browser
    pub fn address(&self) -> String {
        format!("https://www.last.fm/api/auth/?api_key={}&token={}", self.api_key, self.token)
    }
}

/// The first step, with the key and secret that the user got from Last.fm
pub async fn connect(web: &impl Web, api_key: &str, api_secret: &str) -> Result<Pending, String> {
    let is_key = |text: &str| text.len() == 32 && text.bytes().all(|letter| letter.is_ascii_hexdigit());
    let (api_key, api_secret) = (api_key.trim(), api_secret.trim());
    if !is_key(api_key) || !is_key(api_secret) {
        return Err("Enter valid Last.fm application credentials".into());
    }
    let answer = request(web, api_key, api_secret, "auth.getToken", &[]).await?;
    let token = answer["token"].as_str().filter(|token| !token.is_empty() && token.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-_".contains(&letter)));
    Ok(Pending { api_key: api_key.into(), api_secret: api_secret.into(), token: token.ok_or(UNAVAILABLE)?.into() })
}

/// The second step, after the user said yes. It can be tried again if they hadn't yet.
pub async fn finish(web: &impl Web, pending: &Pending) -> Result<Account, String> {
    let answer = request(web, &pending.api_key, &pending.api_secret, "auth.getSession", &[("token", &pending.token)]).await?;
    let session = &answer["session"];
    Ok(Account {
        api_key: pending.api_key.clone(),
        api_secret: pending.api_secret.clone(),
        session: session["key"].as_str().ok_or(UNAVAILABLE)?.into(),
        username: session["name"].as_str().unwrap_or_default().into(),
    })
}

/// Sends what [`Listening`] says.
pub async fn send(web: &impl Web, account: &Account, event: &Event) -> Result<(), String> {
    let about = |song: &Song| [("sk", account.session.clone()), ("artist", song.artist.clone()), ("track", song.title.clone())];
    let (method, mut values, failed) = match event {
        Event::Started(song) => ("track.updateNowPlaying", about(song).to_vec(), "Now-playing update failed"),
        Event::Heard { song, .. } => ("track.scrobble", about(song).to_vec(), "Scrobble failed"),
    };
    if let Event::Heard { since, .. } = event {
        values.push(("timestamp", since.to_string()));
    }
    let values: Vec<(&str, &str)> = values.iter().map(|(name, value)| (*name, value.as_str())).collect();
    request(web, &account.api_key, &account.api_secret, method, &values).await.map(|_| ()).map_err(|_| failed.into())
}

const UNAVAILABLE: &str = "Last.fm is unavailable";

/// The status and the answer, if Last.fm can be reached
async fn ask(web: &impl Web, api_key: &str, secret: &str, method: &str, values: &[(&str, &str)]) -> Result<(u16, Option<Value>), String> {
    let mut form = [&[("method", method), ("api_key", api_key)], values].concat();
    form.sort();
    let signature = signature(&form, secret);
    form.extend([("api_sig", signature.as_str()), ("format", "json")]);
    let answer = web.post(&form).await.map_err(|_| UNAVAILABLE)?;
    Ok((answer.status, serde_json::from_str(&answer.body).ok().filter(Value::is_object)))
}

async fn request(web: &impl Web, api_key: &str, secret: &str, method: &str, values: &[(&str, &str)]) -> Result<Value, String> {
    let (status, value) = ask(web, api_key, secret, method, values).await?;
    // Last.fm explains a refusal in the answer, also beside an error status
    match value {
        Some(value) if value["error"] == 14 => Err("Approve Timbre in your browser, then finish the connection.".into()),
        Some(value) if !value["error"].is_null() => Err("Last.fm rejected the request. Approve access and check your credentials.".into()),
        Some(value) if (200..300).contains(&status) => Ok(value),
        _ => Err(UNAVAILABLE.into()),
    }
}

/// `form` is in order of the names.
fn signature(form: &[(&str, &str)], secret: &str) -> String {
    let all: String = form.iter().flat_map(|(name, value)| [*name, *value]).collect();
    md5::md5(&(all + secret))
}

#[cfg(test)]
mod tests;
