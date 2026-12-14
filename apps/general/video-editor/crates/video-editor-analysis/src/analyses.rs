use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rikka_file_format::SourceStamp;
use rikka_sync::{Condvar, Mutex};
use rikka_worker::{Stop, Worker};
use video_editor_project::Project;

use crate::cache::{self, Cached, HEARING, SHOTS};
use crate::error::{Error, Result};
use crate::hearing::{Hearing, hear, hear_program};
use crate::shots::{Shots, detect};

const WORKERS: [&str; 2] = [
    "rikka-video-editor-analysis-0",
    "rikka-video-editor-analysis-1",
];

type Answer<T> = Box<dyn FnOnce(Result<Arc<T>, Arc<Error>>) + Send>;

pub struct Analyses {
    inner: Arc<Inner>,
    _workers: Vec<Worker<Arc<Inner>>>,
}

struct Inner {
    cache: Option<PathBuf>,
    closed: AtomicBool,
    state: Mutex<State>,
    queued: Condvar,
}

#[derive(Default)]
struct State {
    hearings: HashMap<PathBuf, Known<Hearing>>,
    shots: HashMap<PathBuf, Known<Shots>>,
    waiting: VecDeque<Job>,
}

enum Known<T> {
    Pending(Vec<Answer<T>>),
    Done(SourceStamp, Arc<T>),
}

enum Job {
    Hear(PathBuf),
    Shots(PathBuf, f64),
    Program {
        project: Arc<Project>,
        span: Range<i64>,
        answer: Answer<Hearing>,
    },
}

trait Analysis: Sized + Send + Sync + 'static {
    const CACHED: Cached;

    fn known(state: &mut State) -> &mut HashMap<PathBuf, Known<Self>>;

    fn encode(stamp: &SourceStamp, found: &Self) -> Vec<u8>;

    fn decode(stamp: &SourceStamp, bytes: &[u8]) -> Result<Self>;
}

impl Analysis for Hearing {
    const CACHED: Cached = HEARING;

    fn known(state: &mut State) -> &mut HashMap<PathBuf, Known<Hearing>> {
        &mut state.hearings
    }

    fn encode(stamp: &SourceStamp, found: &Hearing) -> Vec<u8> {
        cache::encode_hearing(stamp, found)
    }

    fn decode(stamp: &SourceStamp, bytes: &[u8]) -> Result<Hearing> {
        cache::decode_hearing(stamp, bytes)
    }
}

impl Analysis for Shots {
    const CACHED: Cached = SHOTS;

    fn known(state: &mut State) -> &mut HashMap<PathBuf, Known<Shots>> {
        &mut state.shots
    }

    fn encode(stamp: &SourceStamp, found: &Shots) -> Vec<u8> {
        cache::encode_shots(stamp, found)
    }

    fn decode(stamp: &SourceStamp, bytes: &[u8]) -> Result<Shots> {
        cache::decode_shots(stamp, bytes)
    }
}

impl Analyses {
    pub fn new(cache: Option<PathBuf>) -> Result<Analyses> {
        let inner = Arc::new(Inner {
            cache,
            closed: AtomicBool::new(false),
            state: Mutex::new(State::default()),
            queued: Condvar::new(),
        });
        let workers = WORKERS
            .into_iter()
            .map(|name| {
                let worker = Arc::clone(&inner);
                Worker::spawn(name, Arc::clone(&inner), move || {
                    Ok::<_, Infallible>(move || worker.work())
                })
            })
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Error::Spawn)?;
        Ok(Analyses {
            inner,
            _workers: workers,
        })
    }

    pub fn hearing(
        &self,
        path: &Path,
        answer: impl FnOnce(Result<Arc<Hearing>, Arc<Error>>) + Send + 'static,
    ) {
        self.inner
            .request(path, Box::new(answer), || Job::Hear(path.to_path_buf()));
    }

    pub fn shots(
        &self,
        path: &Path,
        rate: f64,
        answer: impl FnOnce(Result<Arc<Shots>, Arc<Error>>) + Send + 'static,
    ) {
        self.inner.request(path, Box::new(answer), || {
            Job::Shots(path.to_path_buf(), rate)
        });
    }

    pub fn program(
        &self,
        project: Arc<Project>,
        span: Range<i64>,
        answer: impl FnOnce(Result<Arc<Hearing>, Arc<Error>>) + Send + 'static,
    ) {
        self.inner.queue(Job::Program {
            project,
            span,
            answer: Box::new(answer),
        });
    }

    #[must_use]
    pub fn has_hearing(&self, path: &Path) -> bool {
        self.inner.is_done::<Hearing>(path)
    }

    #[must_use]
    pub fn has_shots(&self, path: &Path) -> bool {
        self.inner.is_done::<Shots>(path)
    }
}

impl std::fmt::Debug for Analyses {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Analyses")
            .field("cache", &self.inner.cache)
            .finish_non_exhaustive()
    }
}

impl Stop for Inner {
    fn stop(&self) {
        self.closed.store(true, Ordering::Release);
        let _state = self.state.lock();
        self.queued.notify_all();
    }
}

impl Inner {
    fn request<T: Analysis>(&self, path: &Path, answer: Answer<T>, job: impl FnOnce() -> Job) {
        let fresh = cache::stamp(path);
        let mut state = self.state.lock();
        let known = T::known(&mut state);
        match (known.get_mut(path), &fresh) {
            (Some(Known::Pending(answers)), _) => {
                answers.push(answer);
                return;
            }
            (Some(Known::Done(stamp, found)), Ok(now)) if stamp == now => {
                let found = Arc::clone(found);
                drop(state);
                answer(Ok(found));
                return;
            }
            _ => {}
        }
        if let Err(error) = fresh {
            known.remove(path);
            drop(state);
            answer(Err(Arc::new(error)));
            return;
        }
        known.insert(path.to_path_buf(), Known::Pending(vec![answer]));
        state.waiting.push_back(job());
        drop(state);
        self.queued.notify_one();
    }

    fn queue(&self, job: Job) {
        self.state.lock().waiting.push_back(job);
        self.queued.notify_one();
    }

    fn is_done<T: Analysis>(&self, path: &Path) -> bool {
        let Ok(now) = cache::stamp(path) else {
            return false;
        };
        let mut state = self.state.lock();
        matches!(T::known(&mut state).get(path), Some(Known::Done(stamp, _)) if *stamp == now)
    }

    fn work(&self) {
        while let Some(job) = self.next() {
            let stopped = || self.closed.load(Ordering::Acquire);
            match job {
                Job::Hear(path) => self.settle(&path, |path| hear(path, &stopped)),
                Job::Shots(path, rate) => self.settle(&path, |path| detect(path, rate, &stopped)),
                Job::Program {
                    project,
                    span,
                    answer,
                } => answer(
                    hear_program(project, span, &stopped)
                        .map(Arc::new)
                        .map_err(Arc::new),
                ),
            }
        }
    }

    fn next(&self) -> Option<Job> {
        let mut state = self.state.lock();
        loop {
            if self.closed.load(Ordering::Acquire) {
                return None;
            }
            if let Some(job) = state.waiting.pop_front() {
                return Some(job);
            }
            state = self.queued.wait(state);
        }
    }

    fn settle<T: Analysis>(&self, path: &Path, analyse: impl FnOnce(&Path) -> Result<T>) {
        let result = cache::stamp(path).and_then(|stamp| {
            let found = self.cached::<T>(&stamp).map_or_else(
                || -> Result<T> {
                    let found = analyse(path)?;
                    self.store(&stamp, &found);
                    Ok(found)
                },
                Ok,
            )?;
            Ok((stamp, Arc::new(found)))
        });
        let mut state = self.state.lock();
        let known = T::known(&mut state);
        let answers = match known.remove(path) {
            Some(Known::Pending(answers)) => answers,
            Some(Known::Done(..)) | None => Vec::new(),
        };
        let result = match result {
            Ok((stamp, found)) => {
                known.insert(path.to_path_buf(), Known::Done(stamp, Arc::clone(&found)));
                Ok(found)
            }
            Err(error) => Err(Arc::new(error)),
        };
        drop(state);
        for answer in answers {
            answer(result.clone());
        }
    }

    fn cached<T: Analysis>(&self, stamp: &SourceStamp) -> Option<T> {
        let file = T::CACHED.file(self.cache.as_deref()?, stamp);
        let bytes = std::fs::read(&file).ok()?;
        T::decode(stamp, &bytes)
            .inspect_err(|error| {
                tracing::debug!(%error, path = %file.display(), "discarding analysis cache");
            })
            .ok()
    }

    fn store<T: Analysis>(&self, stamp: &SourceStamp, found: &T) {
        let Some(folder) = self.cache.as_deref() else {
            return;
        };
        let file = T::CACHED.file(folder, stamp);
        let written = std::fs::create_dir_all(folder)
            .and_then(|()| rikka_fs::replace(&file, T::encode(stamp, found)));
        if let Err(error) = written {
            tracing::debug!(%error, path = %file.display(), "failed to write analysis cache");
        }
    }
}
