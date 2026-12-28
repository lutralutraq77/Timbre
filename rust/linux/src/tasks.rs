//! Long work: one at a time, with its progress in the window and a way to cancel it

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const CANCELLED: &str = "Cancelled";

#[derive(Default)]
pub struct Tasks(Mutex<Option<Task>>);

struct Task {
    label: String,
    done: usize,
    total: usize,
    cancel: Arc<AtomicBool>,
}

/// The task that is under way. It is over when this is dropped.
pub struct Working<'a> {
    tasks: &'a Tasks,
    pub cancel: Arc<AtomicBool>,
}

impl Tasks {
    fn now(&self) -> std::sync::MutexGuard<'_, Option<Task>> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn begin(&self, label: &str) -> Result<Working<'_>, String> {
        let mut now = self.now();
        if let Some(task) = &*now {
            return Err(format!("Wait until this is done: {}.", task.label.to_lowercase()));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *now = Some(Task { label: label.into(), done: 0, total: 0, cancel: cancel.clone() });
        Ok(Working { tasks: self, cancel })
    }

    pub fn cancel(&self) {
        if let Some(task) = &*self.now() {
            task.cancel.store(true, Relaxed);
        }
    }

    pub fn busy(&self) -> bool {
        self.now().is_some()
    }

    /// What the screens say about it
    pub fn text(&self) -> Value {
        match &*self.now() {
            Some(Task { label, total: 0, .. }) => json!(format!("{label}…")),
            Some(Task { label, done, total, .. }) => json!(format!("{label} · {}%", done * 100 / total)),
            None => Value::Null,
        }
    }
}

impl Working<'_> {
    /// Says how far it is, and whether to go on
    pub fn at(&self, done: usize, total: usize) -> bool {
        if let Some(task) = &mut *self.tasks.now() {
            (task.done, task.total) = (done, total);
        }
        !self.cancelled()
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

impl Drop for Working<'_> {
    fn drop(&mut self) {
        *self.tasks.now() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_task_at_a_time_and_it_can_be_cancelled() {
        let tasks = Tasks::default();
        let one = tasks.begin("Checking files").unwrap();
        assert_eq!(tasks.text(), "Checking files…");
        assert!(one.at(1, 3));
        assert_eq!(tasks.text(), "Checking files · 33%");
        assert_eq!(tasks.begin("Other").err().unwrap(), "Wait until this is done: checking files.");
        tasks.cancel();
        assert!(!one.at(2, 3));
        drop(one);
        assert_eq!((tasks.text(), tasks.busy()), (Value::Null, false));
        assert!(!tasks.begin("Other").unwrap().cancelled());
    }
}
