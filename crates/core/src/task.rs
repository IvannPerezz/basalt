//! Progress events for long-running tasks.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, IpcError};

/// Minimum time between two progress events of the same task (about 10 per second).
pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(transparent)]
pub struct TaskId(Uuid);

impl TaskId {
    #[must_use]
    #[allow(clippy::new_without_default)] // A default would hide that every id is unique.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TaskEvent {
    pub task_id: TaskId,
    pub state: TaskState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TaskState {
    Started,
    /// `total` is absent while the size is still unknown.
    Progress {
        done: u64,
        total: Option<u64>,
    },
    Finished,
    Failed {
        error: IpcError,
    },
    Cancelled,
}

/// Receives task events. The desktop app forwards them to the UI; the CLI prints them.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: TaskEvent);
}

/// Reports one task, limiting how often progress reaches the sink.
///
/// Progress never goes backwards. Skipped updates are not lost: the latest one is
/// emitted before the task ends.
pub struct TaskReporter<'a> {
    id: TaskId,
    sink: &'a dyn EventSink,
    last_emit: Option<Instant>,
    latest: (u64, Option<u64>),
    pending: bool,
}

impl<'a> TaskReporter<'a> {
    #[must_use]
    pub fn start(sink: &'a dyn EventSink) -> Self {
        Self::resume(TaskId::new(), sink)
    }

    /// Like [`Self::start`], with an id that was already given to someone.
    #[must_use]
    pub fn resume(id: TaskId, sink: &'a dyn EventSink) -> Self {
        let reporter = Self {
            id,
            sink,
            last_emit: None,
            latest: (0, None),
            pending: false,
        };
        reporter.emit(TaskState::Started);
        reporter
    }

    #[must_use]
    pub fn id(&self) -> TaskId {
        self.id
    }

    pub fn progress(&mut self, done: u64, total: Option<u64>) {
        self.progress_at(done, total, Instant::now());
    }

    fn progress_at(&mut self, done: u64, total: Option<u64>, now: Instant) {
        self.latest = (self.latest.0.max(done), total);
        self.pending = true;
        let due = self
            .last_emit
            .is_none_or(|last| now.duration_since(last) >= PROGRESS_INTERVAL);
        if due {
            self.last_emit = Some(now);
            self.flush();
        }
    }

    /// Ends the task, emitting exactly one final state.
    pub fn end(mut self, result: Result<(), AppError>) {
        self.flush();
        self.emit(match result {
            Ok(()) => TaskState::Finished,
            Err(AppError::Cancelled) => TaskState::Cancelled,
            Err(error) => TaskState::Failed {
                error: error.into(),
            },
        });
    }

    fn flush(&mut self) {
        if std::mem::take(&mut self.pending) {
            let (done, total) = self.latest;
            self.emit(TaskState::Progress { done, total });
        }
    }

    fn emit(&self, state: TaskState) {
        self.sink.emit(TaskEvent {
            task_id: self.id,
            state,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<TaskEvent>>);

    impl EventSink for Recorder {
        fn emit(&self, event: TaskEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    impl Recorder {
        fn states(&self) -> Vec<TaskState> {
            let events = self.0.lock().unwrap();
            events.iter().map(|e| e.state.clone()).collect()
        }
    }

    fn progress(done: u64) -> TaskState {
        TaskState::Progress {
            done,
            total: Some(1000),
        }
    }

    #[test]
    fn limits_updates_and_flushes_the_last_one() {
        let sink = Recorder::default();
        let mut task = TaskReporter::start(&sink);
        let t0 = Instant::now();
        // 1000 updates, one per millisecond.
        for ms in 0..1000 {
            task.progress_at(ms + 1, Some(1000), t0 + Duration::from_millis(ms));
        }
        task.end(Ok(()));

        let states = sink.states();
        assert_eq!(states.len(), 1 + 10 + 1 + 1);
        assert_eq!(states[0], TaskState::Started);
        assert_eq!(states[11], progress(1000));
        assert_eq!(states[12], TaskState::Finished);
    }

    #[test]
    fn progress_never_goes_backwards() {
        let sink = Recorder::default();
        let mut task = TaskReporter::start(&sink);
        let t0 = Instant::now();
        task.progress_at(500, Some(1000), t0);
        task.progress_at(100, Some(1000), t0 + PROGRESS_INTERVAL);
        assert_eq!(sink.states()[1..], [progress(500), progress(500)]);
    }

    #[test]
    fn cancellation_is_not_a_failure() {
        let sink = Recorder::default();
        TaskReporter::start(&sink).end(Err(AppError::Cancelled));
        assert_eq!(sink.states(), [TaskState::Started, TaskState::Cancelled]);
    }
}
