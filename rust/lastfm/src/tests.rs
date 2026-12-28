use super::*;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

fn run<F: Future>(future: F) -> F::Output {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("it hangs"),
    }
}

/// Answers the same to everything, and remembers what it was asked
struct LastFm(u16, &'static str, Mutex<Vec<(String, String)>>);

impl LastFm {
    fn new(status: u16, body: &'static str) -> LastFm {
        LastFm(status, body, Mutex::default())
    }
    fn asked(&self, name: &str) -> String {
        let asked = self.2.lock().unwrap();
        asked.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone()).unwrap_or_default()
    }
}

impl Web for LastFm {
    async fn post(&self, form: &[(&str, &str)]) -> Result<Answer, String> {
        *self.2.lock().unwrap() = form.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
        if self.0 == 0 { Err("no internet".into()) } else { Ok(Answer { status: self.0, body: self.1.into() }) }
    }
}

fn song(id: &str) -> Song {
    Song { id: id.into(), artist: "Björk".into(), title: "Jóga & more".into(), ..Song::default() }
}

fn account() -> Account {
    // As today's app keeps it
    let kept = format!(r#"{{"apiKey":"{}","apiSecret":"{}","session":"key","username":"me"}}"#, "a".repeat(32), "b".repeat(32));
    serde_json::from_str(&kept).unwrap()
}

/// The signature is the one that `signature` in `src/connections.cjs` gives for the same request.
#[test]
fn a_heard_song_is_sent_with_a_right_signature() {
    let web = LastFm::new(200, r#"{"scrobbles":{}}"#);
    run(send(&web, &account(), &Event::Heard { song: song("x"), since: 1_700_000_000 })).unwrap();
    assert_eq!(web.asked("api_sig"), "67e596820d7d5d93871ff4f8f6c10545");
    assert_eq!((web.asked("method"), web.asked("timestamp"), web.asked("format")), ("track.scrobble".into(), "1700000000".into(), "json".into()));
    run(send(&web, &account(), &Event::Started(song("x")))).unwrap();
    assert_eq!((web.asked("method"), web.asked("timestamp"), web.asked("sk")), ("track.updateNowPlaying".into(), String::new(), "key".into()));
}

#[test]
fn signing_in_takes_two_steps() {
    let (key, secret) = ("A1".repeat(16), "b2".repeat(16));
    let pending = run(connect(&LastFm::new(200, r#"{"token":"to-ken"}"#), &format!(" {key}\n"), &secret)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pending.address(), format!("https://www.last.fm/api/auth/?api_key={key}&token=to-ken"));
    let too_early = run(finish(&LastFm::new(403, r#"{"error":14,"message":"This token has not been authorized"}"#), &pending));
    assert!(too_early.err().unwrap().starts_with("Approve Timbre"));
    let web = LastFm::new(200, r#"{"session":{"name":"me","key":"s3","subscriber":0}}"#);
    let account = run(finish(&web, &pending)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((account.username.as_str(), web.asked("token").as_str(), web.asked("method").as_str()), ("me", "to-ken", "auth.getSession"));
    let kept = serde_json::to_value(&account).unwrap();
    assert_eq!(kept, serde_json::json!({"apiKey": key, "apiSecret": secret, "session": "s3", "username": "me"}));
}

#[test]
fn problems_are_told_apart() {
    let key = "a".repeat(32);
    let problem = |web: LastFm| run(connect(&web, &key, &key)).err().unwrap();
    assert_eq!(problem(LastFm::new(0, "")), "Last.fm is unavailable");
    assert_eq!(problem(LastFm::new(502, "<html>")), "Last.fm is unavailable");
    assert_eq!(problem(LastFm::new(500, "{}")), "Last.fm is unavailable");
    assert_eq!(problem(LastFm::new(200, "{}")), "Last.fm is unavailable");
    assert!(problem(LastFm::new(403, r#"{"error":10}"#)).starts_with("Last.fm rejected the request."));
    let web = LastFm::new(200, "{}");
    assert!(run(connect(&web, "too short", &key)).is_err() && web.2.lock().unwrap().is_empty());
    assert_eq!(run(send(&LastFm::new(0, ""), &account(), &Event::Started(song("x")))).unwrap_err(), "Now-playing update failed");
}

/// Plays with a call every half second. Gives the second at which the song counted.
fn counted_after(song: &Song, duration: f64, seconds: u64) -> Option<f64> {
    let mut listening = Listening::default();
    let begin = 1_700_000_000_000;
    let first = listening.update(Some(song), true, 0.0, begin);
    assert_eq!(first, (!song.book).then(|| Event::Started(song.clone())));
    let mut counted = None;
    for half in 1..=seconds * 2 {
        match listening.update(Some(song), true, duration, begin + half * 500) {
            Some(Event::Heard { since, .. }) => {
                assert!(counted.is_none(), "counted twice");
                assert_eq!(since, 1_700_000_000);
                counted = Some(half as f64 / 2.0);
            }
            None => {}
            other => panic!("{other:?}"),
        }
    }
    counted
}

#[test]
fn a_song_counts_after_half_of_it_or_four_minutes() {
    assert_eq!(counted_after(&song("x"), 200.0, 200), Some(100.0));
    assert_eq!(counted_after(&song("x"), 3000.0, 3000), Some(240.0));
    assert_eq!(counted_after(&song("x"), 31.0, 31), Some(15.5));
    assert_eq!(counted_after(&song("x"), 30.0, 30), None);
    assert_eq!(counted_after(&song("x"), 0.0, 300), None);
    assert_eq!(counted_after(&Song { book: true, ..song("x") }, 200.0, 200), None);
}

#[test]
fn pauses_and_other_songs_dont_count() {
    let (mut listening, a, b) = (Listening::default(), song("a"), song("b"));
    listening.update(Some(&a), true, 40.0, 0);
    // An hour's pause, whether the calls go on or not
    listening.update(Some(&a), false, 40.0, 1_000);
    assert_eq!(listening.update(Some(&a), false, 40.0, 3_600_000), None);
    assert_eq!(listening.update(Some(&a), true, 40.0, 3_601_000), None);
    assert_eq!(listening.update(Some(&a), true, 40.0, 7_200_000), None);
    assert!((listening.heard - 3.0).abs() < 1e-9, "{}", listening.heard);
    // The clock was set back
    assert_eq!(listening.update(Some(&a), true, 40.0, 5_000), None);
    assert_eq!(listening.update(None, false, 0.0, 6_000), None);
    assert_eq!(listening.update(Some(&b), true, 40.0, 7_000), Some(Event::Started(b)));
    assert_eq!(listening.heard, 0.0);
}
