#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
/// Leaves a line when the PC runs out of memory.
#[global_allocator]
static MEMORY: deadlock_desktop::out_of_memory::Watched = deadlock_desktop::out_of_memory::Watched;

fn main() {
    deadlock_desktop::run();
}
