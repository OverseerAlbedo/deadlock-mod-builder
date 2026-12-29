//! A failed allocation leaves one line in the session marker, and the next start knows of it.
use deadlock_desktop::{app::Application, out_of_memory::{Watched, watch}};
use std::{alloc::{GlobalAlloc, Layout}, cell::Cell, fs, path::Path, process::Command, time::Duration};

/// The app's allocator, counting what each thread asks of it.
struct Counted;
thread_local! { static ASKED: Cell<usize> = const { Cell::new(0) }; }
fn asked() {
    let _ = ASKED.try_with(|n| n.set(n.get() + 1));
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        asked();
        unsafe { Watched.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        asked();
        unsafe { Watched.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, old: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        asked();
        unsafe { Watched.realloc(old, layout, size) }
    }
    unsafe fn dealloc(&self, old: *mut u8, layout: Layout) {
        unsafe { Watched.dealloc(old, layout) }
    }
}
#[global_allocator]
static MEMORY: Counted = Counted;

const STATE: &str = "DMB_TEST_OUT_OF_MEMORY_STATE";
/// How the child ends whose failure was not its end.
const LATER: i32 = 41;
/// More than any PC gives.
const TOO_MUCH: usize = 1 << 46;

fn started(state: &Path) -> Application {
    let app = Application::new(state.to_path_buf()).unwrap();
    app.begin_session();
    app
}

/// The other half of the tests below: run by them as a program of its own.
#[test]
fn child() {
    let Some(state) = std::env::var_os(STATE) else { return };
    let app = started(Path::new(&state));
    watch(&app.session_marker()).unwrap();
    let layout = Layout::from_size_align(TOO_MUCH, 8).unwrap();
    let before = ASKED.with(Cell::get);
    let answers = unsafe { [Watched.alloc(layout), Watched.alloc_zeroed(layout)] };
    assert_eq!(ASKED.with(Cell::get), before, "writing the line allocates nothing");
    assert!(answers.iter().all(|a| a.is_null()), "the refusal is passed on");
    let line = format!("an allocation of {TOO_MUCH} bytes failed\n");
    let marker = fs::read_to_string(app.session_marker()).unwrap();
    assert_eq!(marker.matches(&line).count(), 2, "{marker}");
    let mut small = vec![1u8; 8];
    assert!(small.try_reserve_exact(TOO_MUCH - 8).is_err() && small == [1; 8], "code that can do without lives on");
    for _ in 0..40 {
        assert!(small.try_reserve_exact(TOO_MUCH - 8).is_err());
    }
    assert_eq!(fs::read_to_string(app.session_marker()).unwrap().matches(&line).count(), 16, "no more than 16 lines");
    if state.to_string_lossy().ends_with("lost") {
        // As any allocation of the app: the program ends here.
        std::hint::black_box(Vec::<u8>::with_capacity(TOO_MUCH));
        unreachable!();
    }
    if state.to_string_lossy().ends_with("later") {
        // A line at once may come from another thread of an app that is ending; one later may not.
        app.append_log("info", "At once").unwrap();
        assert!(!fs::read_to_string(app.session_marker()).unwrap().contains("still running"));
        std::thread::sleep(Duration::from_millis(1100));
        app.append_log("info", "Later").unwrap();
        app.append_log("info", "Again").unwrap();
        assert_eq!(fs::read_to_string(app.session_marker()).unwrap().matches("still running\n").count(), 1);
        std::process::exit(LATER);
    }
    app.end_session();
    assert!(!app.session_marker().exists(), "the marker goes although it is open");
}
fn run_child(state: &Path) -> Option<i32> {
    Command::new(std::env::current_exe().unwrap()).args(["--exact", "child"]).env(STATE, state).output().unwrap().status.code()
}

#[test]
fn a_normal_end_after_a_failed_allocation_leaves_nothing_to_say() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("kept");
    assert_eq!(run_child(&state), Some(0));
    let next = started(&state).recovery();
    assert!(!next.unclean && !next.memory_refused);
}

/// Ended in another way after the app had gone on: the failure is not told.
#[test]
fn a_failed_allocation_the_app_lived_on_after_is_not_told_of_a_later_end() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("later");
    assert_eq!(run_child(&state), Some(LATER));
    let next = started(&state);
    assert!(next.recovery().unclean && !next.recovery().memory_refused);
    assert!(!next.log_text().unwrap().contains("The last session ended after"));
}

#[test]
fn a_session_ended_by_a_failed_allocation_is_known_to_the_next_start_once() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("lost");
    let end = run_child(&state);
    assert!(end != Some(0) && end != Some(101), "ended by the failed allocation, not by a failed check: {end:?}");
    let next = started(&state);
    assert!(next.recovery().unclean);
    // The size is in the log; a number no PC could give is not called a lack of memory.
    assert!(next.log_text().unwrap().contains(&format!("The last session ended after an allocation of {TOO_MUCH} bytes failed.")));
    assert!(!next.recovery().memory_refused);
    next.dismiss_recovery();

    // The same end with a size of every day.
    fs::write(next.session_marker(), "1760000000000\nan allocation of 8388608 bytes failed\n").unwrap();
    let after = started(&state);
    assert!(after.recovery().unclean && after.recovery().memory_refused);
    after.dismiss_recovery();
    assert!(!after.recovery().memory_refused);
    // The start after that one: a crash of another kind.
    let last = started(&state);
    assert!(last.recovery().unclean && !last.recovery().memory_refused);
}
