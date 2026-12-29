//! What is left of a session the PC ran out of memory for. Rust ends a program whose allocation
//! fails at once: nothing can be shown or logged after it. `Watched`, the app's allocator, therefore
//! writes one fixed line ("an allocation of N bytes failed") into the session marker, which the app
//! opened at its start; a normal end removes that file with whatever is in it, and the next start
//! reads what a session that did not end normally left there (`autosave.rs`).
//!
//! Code can do without the memory and live on. What the app writes later (a log line, an autosave)
//! then adds "still running" to the marker (`still_running`): only a failure that is the session's
//! last sign of life is told, and never as the cause.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const BEFORE: &str = "an allocation of ";
const AFTER: &str = " bytes failed\n";
const WENT_ON: &str = "still running\n";
/// The digits of the largest number.
const DIGITS: usize = 20;
/// Another thread may write in the moment between a failure and the end it brings.
const MOMENT: Duration = Duration::from_secs(1);
/// Lines at most before the next sign of life: code that lives on without the memory may ask again and again.
const MOST_LINES: usize = 16;
/// A failed request larger than this is a wrong number, not a PC without memory.
const LARGEST_BELIEVED: u64 = 1 << 36;

static MARKER: OnceLock<File> = OnceLock::new();
static WRITING: AtomicBool = AtomicBool::new(false);
static LINES: AtomicUsize = AtomicUsize::new(0);
static STARTED: OnceLock<Instant> = OnceLock::new();
/// When an allocation failed last, in milliseconds after `STARTED`; 0 for never, or told.
static FAILED: AtomicU64 = AtomicU64::new(0);

/// The system's allocator; a request it refuses leaves a line and is refused all the same.
pub struct Watched;

// SAFETY: the system's allocator keeps the promises of `GlobalAlloc`; every method hands it the
// arguments as they came and gives its answer back unchanged.
unsafe impl GlobalAlloc for Watched {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's promises about `layout` are the ones `System.alloc` asks for.
        checked(unsafe { System.alloc(layout) }, layout.size())
    }
    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: as for `alloc`.
        checked(unsafe { System.alloc_zeroed(layout) }, layout.size())
    }
    #[inline]
    unsafe fn realloc(&self, old: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: `old` came from this allocator, that is from `System`, with this `layout`.
        checked(unsafe { System.realloc(old, layout, size) }, size)
    }
    #[inline]
    unsafe fn dealloc(&self, old: *mut u8, layout: Layout) {
        // SAFETY: as for `realloc`.
        unsafe { System.dealloc(old, layout) }
    }
}

#[inline]
fn checked(answer: *mut u8, bytes: usize) -> *mut u8 {
    if answer.is_null() {
        failed(bytes);
    }
    answer
}

/// Writes the line without allocating, without a lock and without anything that can panic: the text
/// is put together on the stack and goes to the open file in one call. Nothing without that file.
#[cold]
#[inline(never)]
fn failed(bytes: usize) {
    let Some(mut marker) = MARKER.get() else { return };
    // Never inside itself; another thread that fails at the same moment has its line written.
    if WRITING.swap(true, Ordering::Acquire) {
        return;
    }
    FAILED.store(since_start().max(1), Ordering::Relaxed);
    if LINES.fetch_add(1, Ordering::Relaxed) < MOST_LINES {
        let mut digits = [b'0'; DIGITS];
        let mut left = bytes;
        for digit in digits.iter_mut().rev() {
            *digit = b'0' + (left % 10) as u8;
            left /= 10;
        }
        let number = digits.iter().skip_while(|d| **d == b'0');
        let mut line = [0u8; BEFORE.len() + DIGITS + AFTER.len()];
        let mut length = 0;
        for (place, byte) in line.iter_mut().zip(BEFORE.as_bytes().iter().chain(number).chain(AFTER.as_bytes())) {
            *place = *byte;
            length += 1;
        }
        if let Some(text) = line.get(..length) {
            let _ = marker.write_all(text);
        }
    }
    WRITING.store(false, Ordering::Release);
}

fn since_start() -> u64 {
    STARTED.get().map_or(0, |at| at.elapsed().as_millis() as u64)
}

/// The app wrote something: what failed a moment or longer ago did not end it.
pub fn still_running() {
    let failed = FAILED.load(Ordering::Relaxed);
    if failed == 0 || since_start().saturating_sub(failed) < MOMENT.as_millis() as u64 {
        return;
    }
    if let (Ok(_), Some(mut marker)) = (FAILED.compare_exchange(failed, 0, Ordering::Relaxed, Ordering::Relaxed), MARKER.get()) {
        LINES.store(0, Ordering::Relaxed);
        let _ = marker.write_all(WENT_ON.as_bytes());
    }
}

/// From now on a failed allocation leaves its line in `marker`, an existing file. Once per program.
pub fn watch(marker: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().append(true).open(marker)?;
    let _ = STARTED.set(Instant::now());
    let _ = MARKER.set(file);
    Ok(())
}

/// The size of the failed allocation that is the last line of `marker` (its text), if it is.
pub fn last_failed(marker: &str) -> Option<u64> {
    marker.lines().last()?.strip_prefix(BEFORE)?.strip_suffix(AFTER.trim_end())?.parse().ok()
}
/// Whether a failed request of `bytes` may mean that the PC was out of memory.
pub fn believed(bytes: u64) -> bool {
    bytes <= LARGEST_BELIEVED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_counts_and_a_wrong_number_is_no_lack_of_memory() {
        assert_eq!(last_failed("1760000000000\n"), None);
        assert_eq!(last_failed("1760000000000"), None, "the marker of an earlier version");
        assert_eq!(last_failed("1760000000000\nan allocation of 5 bytes failed\nan allocation of 8388608 bytes failed\n"), Some(8_388_608));
        assert_eq!(last_failed("1760000000000\nan allocation of 8388608 by"), None, "a line cut off");
        assert_eq!(last_failed("1760000000000\nan allocation of 5 bytes failed\nstill running\n"), None, "the app went on");
        assert_eq!(last_failed("1760000000000\nan allocation of 5 bytes failed\nstill running\nan allocation of 7 bytes failed\n"), Some(7));
        assert!(believed(8_388_608) && !believed(1 << 46));
    }
}
