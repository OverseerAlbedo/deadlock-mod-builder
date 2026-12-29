//! What a failed run tells about the program that is chosen as Blender.
use deadlock_core::process::{CommandSpec, ProcessResult, ToolExecutor};
use deadlock_core::CoreError;
use deadlock_preparation::blender::{fault, Fault};
use std::path::PathBuf;

/// A program that answers `--version` with an exit code and a text, or does not start.
struct Program(Option<i32>, &'static str, PathBuf);
impl ToolExecutor for Program {
    fn run(&self, spec: &CommandSpec) -> deadlock_core::Result<ProcessResult> {
        assert_eq!(spec.args, ["--version"], "only its version is asked");
        let out = self.2.join("stdout.txt");
        std::fs::write(&out, self.1).unwrap();
        match self.0 {
            None => Err(CoreError::io("Launch", std::io::Error::from_raw_os_error(193))),
            Some(0) => Ok(ProcessResult { command_id: "version".into(), code: Some(0), success: true, stdout_path: out.clone(), stderr_path: out, receipt_path: PathBuf::new(),
                elapsed_ns: 1, stdout_bytes: self.1.len() as u64, stderr_bytes: 0, dropped_live_events: 0 }),
            code => Err(CoreError::ToolFailed { program: "program".into(), code, stdout: out.clone(), stderr: out, diagnostics: String::new() }),
        }
    }
}
#[test]
fn only_a_program_that_does_not_start_or_is_not_blender_is_at_fault() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("blender.exe");
    std::fs::write(&path, b"program").unwrap();
    let asked = |code, text| fault(&path, &Program(code, text, temp.path().into())).map(|(fault, _)| fault);
    assert_eq!(asked(None, ""), Some(Fault::NotStarted));
    // A library of the program is missing: Windows ends it before it runs.
    assert_eq!(asked(Some(0xC000_0135_u32 as i32), ""), Some(Fault::NotStarted));
    assert_eq!(asked(Some(2), "unknown option"), Some(Fault::NotBlender));
    assert_eq!(asked(Some(0), "Another program 5.2.2\n"), Some(Fault::NotBlender));
    // Blender itself, also in a version that the app does not support: the failed file's own reason stays.
    assert_eq!(asked(Some(0), "Blender 5.2.2 LTS\n"), None);
    assert_eq!(asked(Some(0), "Blender 2.79.0\n"), None);
    // A path that names nothing any more is told where the path is checked.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(asked(None, ""), None);
}
