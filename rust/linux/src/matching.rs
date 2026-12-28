//! Which record in a catalogue is the song in a file. The length says most about a badly tagged file,
//! so another version of the song comes lower in the list, but is still shown.

use gtk::glib::{self, NormalizeMode};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub provider: &'static str,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// In seconds
    pub length: f64,
    pub year: u32,
}

/// What is known about the file. With `query`, the user typed it instead of title and artist.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub query: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length: f64,
}

const VARIANTS: [&str; 17] = ["live", "remix", "cover", "instrumental", "karaoke", "acoustic", "demo", "reprise", "sped up", "spedup", "slowed", "nightcore", "radio edit", "extended", "edit", "mix", "version"];
/// These only name another recording inside brackets or after a dash
const WEAK: [&str; 4] = ["edit", "mix", "version", "extended"];

/// Small letters without accents, and nothing but words
fn fold(text: &str) -> String {
    let is_accent = |letter: char| matches!(u32::from(letter), 0x300..=0x36f | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff | 0x20d0..=0x20ff | 0xfe20..=0xfe2f);
    let letters: String = glib::normalize(text, NormalizeMode::All).to_lowercase().chars().filter(|letter| !is_accent(*letter) && !"’'`".contains(*letter))
        .map(|letter| if letter.is_alphanumeric() || letter == '_' { letter } else { ' ' }).collect();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has(text: &str, words: &str) -> bool {
    format!(" {text} ").contains(&format!(" {words} "))
}

/// What is outside brackets, and what is inside
fn brackets(text: &str) -> (String, String) {
    let (mut outside, mut inside, mut rest) = (String::new(), String::new(), text);
    while let Some(start) = rest.find(['(', '[', '{']) {
        let Some(end) = rest[start..].find([')', ']', '}']) else { break };
        outside += &rest[..start];
        outside.push(' ');
        inside += &rest[start..=start + end];
        inside.push(' ');
        rest = &rest[start + end + 1..];
    }
    (outside + rest, inside)
}

fn variants(text: &str) -> HashSet<&'static str> {
    let folded = fold(text);
    let after_dash = text.rsplit_once(" - ").map_or("", |(_, after)| after);
    let context = fold(&format!("{} {after_dash}", brackets(text).1));
    VARIANTS.into_iter().filter(|word| has(&folded, word) && (!WEAK.contains(word) || has(&context, word))).collect()
}

/// The words of a title that name the song, without "2011 Remaster" and the like
fn words(title: &str) -> HashSet<String> {
    let folded = fold(&brackets(title).0);
    let words: Vec<&str> = folded.split(' ').filter(|word| !word.is_empty()).collect();
    let is_year = |at: usize| words.get(at).is_some_and(|word| word.len() == 4 && word.bytes().all(|letter| letter.is_ascii_digit()));
    let is = |at: usize, any: &[&str]| words.get(at).is_some_and(|word| any.contains(word));
    let (remaster, issue) = (["remaster", "remastered"], ["issue", "reissue"]);
    let mut left = HashSet::new();
    let mut at = 0;
    while at < words.len() {
        if is(at, &["feat", "ft", "featuring"]) {
            break;
        }
        let noise = if is_year(at) && (is(at + 1, &remaster) || is(at + 1, &issue)) || is(at, &remaster) && is_year(at + 1) {
            2
        } else if is(at, &["official"]) && is(at + 1, &["music"]) && is(at + 2, &["video", "audio"]) {
            3
        } else if is(at, &["official"]) && is(at + 1, &["video", "audio"]) || is(at, &["bonus"]) && is(at + 1, &["track"])
            || is(at, &["single", "album"]) && is(at + 1, &["version"]) || is(at, &["original"]) && is(at + 1, &["mix"]) {
            2
        } else {
            usize::from(is(at, &["remaster", "remastered", "explicit", "clean", "deluxe", "anniversary", "hd", "hq"]))
        };
        if noise == 0 {
            left.insert(words[at].to_string());
        }
        at += noise.max(1);
    }
    left
}

fn similarity(one: &str, other: &str) -> f64 {
    let (one, other) = (words(one), words(other));
    if one.is_empty() || other.is_empty() {
        return 0.0;
    }
    2.0 * one.intersection(&other).count() as f64 / (one.len() + other.len()) as f64
}

fn length_score(file: f64, record: f64) -> Option<f64> {
    if file <= 0.0 || record <= 0.0 {
        return None;
    }
    let gap = (file - record).abs();
    Some(match gap {
        ..=1.0 => 1.0,
        ..=3.0 => 0.95,
        ..=10.0 => 0.75 - (gap - 3.0) * 0.03,
        ..=30.0 => 0.5 - (gap - 10.0) * 0.015,
        _ => (0.2 - (gap - 30.0) * 0.002).max(0.0),
    })
}

pub fn score(facts: &Facts, record: &Record) -> f64 {
    let title = match &facts.query {
        Some(query) => similarity(query, &format!("{} {}", record.title, record.artist)),
        None => similarity(&facts.title, &record.title),
    };
    let fits = |known: &str, other: &str| f64::from(similarity(known, other) >= 0.6);
    // What isn't known is left out, and doesn't count against the record
    let mut parts = vec![(0.4, title)];
    parts.extend(length_score(facts.length, record.length).map(|score| (0.5, score)));
    if !facts.artist.is_empty() {
        parts.push((0.15, fits(&facts.artist, &record.artist)));
    }
    if !facts.album.is_empty() {
        parts.push((0.04, fits(&facts.album, &record.album)));
    }
    let score = parts.iter().map(|(weight, value)| weight * value).sum::<f64>() / parts.iter().map(|(weight, _)| weight).sum::<f64>();
    let same = variants(facts.query.as_deref().unwrap_or(&facts.title)) == variants(&record.title);
    if same { score } else { score * 0.55 }
}

/// Best first
pub fn rank(facts: &Facts, mut records: Vec<Record>) -> Vec<Record> {
    records.sort_by(|one, other| score(facts, other).total_cmp(&score(facts, one)));
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(title: &str, artist: &str, length: f64) -> Record {
        Record { title: title.into(), artist: artist.into(), length, ..Record::default() }
    }

    #[test]
    fn the_right_length_and_version_come_first() {
        let facts = Facts { title: "Heroes".into(), artist: "David Bowie".into(), length: 371.0, ..Facts::default() };
        let records = vec![record("Heroes (Live)", "David Bowie", 371.0), record("Heroes - Single Version", "David Bowie", 215.0), record("\"Heroes\" (2017 Remaster)", "David Bowie", 372.0), record("Changes", "David Bowie", 215.0)];
        let titles: Vec<String> = rank(&facts, records).into_iter().map(|record| record.title).collect();
        assert_eq!(titles[0], "\"Heroes\" (2017 Remaster)");
        assert_eq!(titles[1], "Heroes (Live)");
    }

    #[test]
    fn additions_and_accents_do_not_matter() {
        assert_eq!(similarity("Beyoncé – Déjà Vu feat. Jay-Z", "beyonce deja vu"), 1.0);
        assert_eq!(similarity("Song 2011 Remaster", "Song (Official Music Video)"), 1.0);
        assert_eq!(similarity("", "Song"), 0.0);
        assert_eq!(variants("Mix Tape"), HashSet::new());
        assert_eq!(variants("Tape (Extended Mix)"), ["extended", "mix"].into());
    }

    #[test]
    fn what_the_user_typed_is_compared_with_title_and_artist() {
        let facts = Facts { query: Some("ada first song".into()), ..Facts::default() };
        assert!(score(&facts, &record("First Song", "Ada", 0.0)) > 0.99);
        assert!(score(&facts, &record("First Song", "Someone", 0.0)) < 0.9);
    }
}
