//! What the program chosen as Blender last answered when it was asked for its version, kept while the app runs, for
//! Settings: it asks often, and a program is started at most once for the same file (path, size and time).
use crate::blender::Fault;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, LazyLock, Mutex},
    time::{Duration, Instant, SystemTime},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    /// Blender, in a version that the app supports or one it could not read.
    Blender,
    /// Blender, in this version, which Prepare model refuses.
    Unsupported([u32; 3]),
    Fault(Fault),
    /// It gave no answer that tells either.
    Unclear,
}
enum State {
    /// Since when, and what it answered before: that counts until it answers anew.
    Asked(Instant, Option<Answer>),
    Answered(Answer),
}
type Stamp = (u64, SystemTime);
#[derive(Default)]
struct Memory {
    known: Mutex<HashMap<PathBuf, (Stamp, State)>>,
    changed: Condvar,
}
static MEMORY: LazyLock<Arc<Memory>> = LazyLock::new(Default::default);

fn stamp(executable: &Path) -> Option<Stamp> {
    let data = std::fs::metadata(executable).ok().filter(|data| data.is_file())?;
    Some((data.len(), data.modified().ok()?))
}
/// Keeps an answer that a step got from the program as it is now.
pub fn remember(executable: &Path, answer: Answer) {
    if let Some(stamp) = stamp(executable) {
        MEMORY.keep(executable, stamp, answer);
    }
}
/// The kept answer; the program is not started.
pub fn known(executable: &Path) -> Option<Answer> {
    let now = stamp(executable)?;
    let known = MEMORY.known.lock().unwrap_or_else(|e| e.into_inner());
    match known.get(executable) {
        Some((stamp, State::Answered(answer) | State::Asked(_, Some(answer)))) if *stamp == now => Some(*answer),
        _ => None,
    }
}
/// The kept answer, or what `ask` answers. `ask` runs on a thread of its own and is waited for no longer than `wait`,
/// counted from its start: later it is what the program answered before, or None, and the answer is kept for the next
/// question. `again` asks a program anew that was not known to be Blender.
pub fn answer(executable: &Path, wait: Duration, again: bool, ask: impl FnOnce() -> Answer + Send + 'static) -> Option<Answer> {
    let now = stamp(executable)?;
    let mut known = MEMORY.known.lock().unwrap_or_else(|e| e.into_inner());
    let settled = match known.get(executable) {
        Some((stamp, State::Asked(..))) => *stamp == now,
        Some((stamp, State::Answered(answer))) => *stamp == now && (!again || matches!(answer, Answer::Blender | Answer::Unsupported(_))),
        None => false,
    };
    if !settled {
        let before = match known.get(executable) {
            Some((stamp, State::Answered(answer))) if *stamp == now => Some(*answer),
            _ => None,
        };
        known.insert(executable.to_path_buf(), (now, State::Asked(Instant::now(), before)));
        let (memory, path) = (MEMORY.clone(), executable.to_path_buf());
        std::thread::spawn(move || {
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask)).unwrap_or(Answer::Unclear);
            memory.keep(&path, now, if answer == Answer::Unclear { before.unwrap_or(answer) } else { answer });
        });
    }
    loop {
        let (left, before) = match known.get(executable) {
            Some((stamp, State::Answered(answer))) if *stamp == now => return Some(*answer),
            Some((stamp, State::Asked(since, before))) if *stamp == now => (wait.saturating_sub(since.elapsed()), *before),
            _ => return None,
        };
        if left.is_zero() {
            return before;
        }
        known = MEMORY.changed.wait_timeout(known, left).unwrap_or_else(|e| e.into_inner()).0;
    }
}
impl Memory {
    fn keep(&self, executable: &Path, stamp: Stamp, answer: Answer) {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        known.insert(executable.to_path_buf(), (stamp, State::Answered(answer)));
        self.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::{AtomicUsize, Ordering::SeqCst}, mpsc};

    /// For a question that is answered: longer than a busy PC needs to start a thread.
    const LONG: Duration = Duration::from_secs(120);
    const WRONG: Answer = Answer::Fault(Fault::NotBlender);

    /// A question whose program answers only when the sender is used: until then it hangs.
    fn hanging() -> (mpsc::Sender<Answer>, impl FnOnce() -> Answer + Send + 'static) {
        let (tell, told) = mpsc::channel();
        (tell, move || told.recv().unwrap())
    }
    fn until(path: &Path, wanted: Answer) {
        let end = Instant::now() + LONG;
        while known(path) != Some(wanted) {
            assert!(Instant::now() < end, "{:?}", known(path));
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn a_program_is_asked_once_for_the_same_file_and_nobody_waits_for_one_that_hangs() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("blender.exe");
        let starts = Arc::new(AtomicUsize::new(0));
        let ask = |again: bool, answer: Answer| {
            let starts = starts.clone();
            super::answer(&path, LONG, again, move || { starts.fetch_add(1, SeqCst); answer })
        };
        assert_eq!((ask(false, WRONG), starts.load(SeqCst)), (None, 0), "a path that names nothing");
        std::fs::write(&path, b"one").unwrap();
        assert_eq!(known(&path), None);
        assert_eq!([ask(false, WRONG), ask(false, WRONG), known(&path)], [Some(WRONG); 3]);
        assert_eq!(starts.load(SeqCst), 1);
        // Asked anew on the user's word, unless it is known to be Blender.
        assert_eq!([ask(true, Answer::Blender), ask(true, WRONG)], [Some(Answer::Blender); 2]);
        assert_eq!(starts.load(SeqCst), 2);
        // Another file at the path. It hangs: one wait, then none, and its late answer is kept.
        std::fs::write(&path, b"another").unwrap();
        assert_eq!(known(&path), None);
        let (tell, hangs) = hanging();
        let wait = Duration::from_secs(1);
        assert_eq!(answer(&path, wait, false, hangs), None);
        let began = Instant::now();
        for again in [false, true].repeat(30) {
            assert_eq!(answer(&path, wait, again, || unreachable!("it is asked already")), None);
        }
        // Sixty questions that each waited would take sixty seconds. Half of that is far more than a busy PC needs for
        // sixty that do not.
        assert!(began.elapsed() < Duration::from_secs(30), "{:?}", began.elapsed());
        tell.send(WRONG).unwrap();
        until(&path, WRONG);
        // What a step learned counts too.
        remember(&path, Answer::Blender);
        assert_eq!((ask(false, WRONG), starts.load(SeqCst)), (Some(Answer::Blender), 2));
    }
    #[test]
    fn a_kept_fault_stays_while_the_program_is_asked_anew() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("blender.exe");
        std::fs::write(&path, b"one").unwrap();
        assert_eq!(answer(&path, LONG, false, || WRONG), Some(WRONG));
        let (tell, hangs) = hanging();
        let wait = Duration::from_millis(50);
        assert_eq!(answer(&path, wait, true, hangs), Some(WRONG));
        assert_eq!([answer(&path, wait, false, || unreachable!()), answer(&path, wait, true, || unreachable!()), known(&path)], [Some(WRONG); 3]);
        // The new answer takes its place.
        tell.send(Answer::Blender).unwrap();
        until(&path, Answer::Blender);
        // No answer is none: what it said before stays.
        remember(&path, WRONG);
        assert_eq!(answer(&path, LONG, true, || Answer::Unclear), Some(WRONG));
        // It is not kept for another file at the path.
        std::fs::write(&path, b"another").unwrap();
        let (_tell, hangs) = hanging();
        assert_eq!(answer(&path, wait, true, hangs), None);
    }
}
