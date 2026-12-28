//! Which song plays, and which comes next

use crate::Repeat;
use std::collections::HashSet;

/// What the queue has to know about a song. The core and the screens each hold songs in their own way.
pub trait Queued {
    fn id(&self) -> &str;
    /// The song on YouTube that a download came from, or empty
    fn source_id(&self) -> &str;
    fn book(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Queue<S> {
    pub songs: Vec<S>,
    pub at: usize,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub autoplay: bool,
    /// Set by "Play next": this one follows, also when shuffling
    chosen_next: bool,
    heard: HashSet<String>,
}

impl<S> Default for Queue<S> {
    fn default() -> Self {
        Self { songs: Vec::new(), at: 0, shuffle: false, repeat: Repeat::Off, autoplay: true, chosen_next: false, heard: HashSet::new() }
    }
}

impl<S: Queued> Queue<S> {
    pub fn new(songs: Vec<S>) -> Self {
        Self { songs, ..Self::default() }
    }

    pub fn current(&self) -> Option<&S> {
        self.songs.get(self.at)
    }

    pub fn play(&mut self, songs: Vec<S>, at: usize) {
        self.songs = songs;
        self.heard.clear();
        self.go_to(at);
    }

    pub fn go_to(&mut self, at: usize) {
        self.at = at.min(self.songs.len().saturating_sub(1));
        self.chosen_next = false;
        if let Some(song) = self.songs.get(self.at) {
            self.heard.insert(song.id().to_string());
        }
    }

    pub fn play_next(&mut self, song: S) {
        let place = if self.songs.is_empty() { 0 } else { self.at + 1 };
        self.songs.insert(place, song);
        self.chosen_next = place > 0;
    }

    pub fn add(&mut self, song: S) {
        self.songs.push(song);
    }

    /// The current song stays
    pub fn remove(&mut self, index: usize) {
        if index == self.at || index >= self.songs.len() {
            return;
        }
        self.songs.remove(index);
        if index < self.at {
            self.at -= 1;
        } else if index == self.at + 1 {
            self.chosen_next = false;
        }
    }

    /// Takes a song that no longer exists out of the queue. True if it was the current one.
    pub fn forget(&mut self, id: &str) -> bool {
        let current = self.current().is_some_and(|s| s.id() == id);
        let before = self.songs.iter().take(self.at).filter(|s| s.id() == id).count();
        self.songs.retain(|s| s.id() != id);
        self.at = (self.at - before).min(self.songs.len().saturating_sub(1));
        current
    }

    /// Where the next song is, or `None` at the end. `random(n)` gives a number below `n`.
    pub fn following(&mut self, random: impl Fn(usize) -> usize) -> Option<usize> {
        if self.songs.is_empty() {
            return None;
        }
        let after = (self.at + 1 < self.songs.len()).then_some(self.at + 1);
        if !self.shuffle || self.chosen_next {
            return after.or((self.repeat == Repeat::All).then_some(0));
        }
        let mut choices = self.not_heard();
        if choices.is_empty() && self.repeat == Repeat::All {
            self.heard.clear();
            choices = self.not_heard();
            if choices.is_empty() {
                return Some(self.at);
            }
        }
        (!choices.is_empty()).then(|| choices[random(choices.len())])
    }

    fn not_heard(&self) -> Vec<usize> {
        (0..self.songs.len()).filter(|i| *i != self.at && !self.heard.contains(self.songs[*i].id())).collect()
    }

    /// True when autoplay has to look for similar songs
    pub fn runs_out(&self) -> bool {
        let left = if self.shuffle { self.not_heard().len() } else { self.songs.len().saturating_sub(self.at + 1) };
        self.autoplay && self.repeat == Repeat::Off && left <= 2 && self.current().is_some_and(|s| !s.book())
    }

    pub fn add_similar(&mut self, songs: Vec<S>) {
        let own = |s: &S| if s.source_id().is_empty() { s.id().to_string() } else { s.source_id().to_string() };
        let mut seen: HashSet<String> = self.songs.iter().map(own).collect();
        self.songs.extend(songs.into_iter().filter(|s| !s.book() && seen.insert(own(s))));
    }
}

impl Queued for crate::Song {
    fn id(&self) -> &str {
        &self.id
    }
    fn source_id(&self) -> &str {
        &self.source_id
    }
    fn book(&self) -> bool {
        self.book
    }
}

/// Whatever holds a song can be queued
impl<T: std::ops::Deref<Target: Queued>> Queued for T {
    fn id(&self) -> &str {
        (**self).id()
    }
    fn source_id(&self) -> &str {
        (**self).source_id()
    }
    fn book(&self) -> bool {
        (**self).book()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Song;
    use std::rc::Rc;

    fn song(id: &str) -> Rc<Song> {
        Rc::new(Song { id: id.into(), ..Song::default() })
    }
    fn queue(ids: &str) -> Queue<Rc<Song>> {
        Queue::new(ids.chars().map(|c| song(&c.to_string())).collect())
    }
    fn ids(queue: &Queue<Rc<Song>>) -> String {
        queue.songs.iter().map(|s| s.id.as_str()).collect()
    }

    #[test]
    fn goes_on_to_the_next_and_stops_or_starts_over_at_the_end() {
        let mut q = queue("ab");
        assert_eq!(q.following(|_| 0), Some(1));
        q.go_to(1);
        assert_eq!(q.following(|_| 0), None);
        q.repeat = Repeat::All;
        assert_eq!(q.following(|_| 0), Some(0));
    }

    #[test]
    fn play_next_comes_right_after_the_current_song_even_when_shuffling() {
        let mut q = queue("abcd");
        q.go_to(1);
        q.shuffle = true;
        q.play_next(song("x"));
        assert_eq!(ids(&q), "abxcd");
        assert_eq!(q.following(|n| n - 1), Some(2));
        q.remove(2);
        assert_eq!(q.following(|n| n - 1), Some(3), "removed again, so shuffle decides");
    }

    #[test]
    fn shuffle_plays_every_song_once() {
        let mut q = queue("abcde");
        q.shuffle = true;
        q.play(q.songs.clone(), 2);
        let mut heard = vec![2];
        while let Some(next) = q.following(|n| n / 2) {
            q.go_to(next);
            heard.push(next);
        }
        heard.sort();
        assert_eq!(heard, [0, 1, 2, 3, 4]);
        q.repeat = Repeat::All;
        assert!(q.following(|_| 0).is_some_and(|n| n != q.at));
    }

    #[test]
    fn removing_keeps_the_current_song() {
        let mut q = queue("abc");
        q.go_to(1);
        q.remove(1);
        assert_eq!(ids(&q), "abc");
        q.remove(0);
        assert_eq!((ids(&q).as_str(), q.current().unwrap().id.as_str()), ("bc", "b"));
        assert!(!q.forget("c"));
        assert!(q.forget("b"));
        assert!(q.current().is_none());
    }

    #[test]
    fn autoplay_adds_similar_songs_once_and_only_near_the_end() {
        let mut q = queue("abcd");
        assert!(!q.runs_out());
        q.go_to(1);
        assert!(q.runs_out());
        q.add_similar(vec![song("a"), song("x"), song("x")]);
        assert_eq!(ids(&q), "abcdx");
        q.go_to(4);
        q.repeat = Repeat::One;
        assert!(!q.runs_out());
    }
}
