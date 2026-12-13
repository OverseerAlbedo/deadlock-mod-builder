//! Step timings → Run: the last runs of each project, so the page can show an earlier run again.
//!
//! Every operation already saves its report as `operations/<run id>/timings.json`. This keeps a small list per
//! project (`timing-runs.json` in the state folder) of the runs a person starts on the project (`KEPT_OPERATIONS`:
//! analyze, prepare, build and the like), newest first, at most `KEPT_RUNS`. The previews and reads that pages start
//! on their own are left out, so they cannot push the run a person wants to look at out of the list.
use crate::app::{AppError, Application, Result};
use chrono::{DateTime, Utc};
use deadlock_core::{TimingReport, TimingStatus};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

/// How many runs of one project are kept.
pub const KEPT_RUNS: usize = 10;
/// The operations whose runs are kept: the ones a person starts on the project's model and mod.
pub const KEPT_OPERATIONS: &[&str] = &[
    "Analyze project",
    "Build project",
    "Install verified package",
    "Prepare project sources",
    "Validate original model toolchain",
    "Prepare character model",
    "Re-export corrected character",
    "Import and analyze preparation source",
    "Resume preparation review",
    "Accept prepared character",
    "Analyze model",
    "Analyze materials",
    "Verify included cloth reference",
    "Make a clip from an animation",
    "Prepare an ability object",
];

/// One kept run, as the Run picker lists it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimingRun {
    pub run_id: String,
    pub operation: String,
    pub started_utc: DateTime<Utc>,
    pub status: TimingStatus,
    pub total_ns: u64,
}

type Kept = BTreeMap<String, Vec<TimingRun>>;

/// A run id as the timing recorder makes it (a UUID); anything else is never joined to a path.
fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl Application {
    fn kept_runs_path(&self) -> PathBuf {
        self.state_directory.join("timing-runs.json")
    }
    fn run_report_path(&self, run_id: &str) -> PathBuf {
        self.state_directory.join("operations").join(run_id).join("timings.json")
    }
    fn read_kept(&self) -> Kept {
        std::fs::read(self.kept_runs_path())
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default()
    }
    /// The project whose runs are kept from now on (the open project; none before one is open).
    pub fn set_timing_project(&self, project: Option<String>) {
        *self.timing_project.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
            project.filter(|id| !id.trim().is_empty());
    }
    pub(crate) fn timing_project(&self) -> Option<String> {
        self.timing_project.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
    /// Adds a finished run whose report was saved to its project's list (newest first, at most `KEPT_RUNS`).
    pub(crate) fn keep_timing_run(&self, project: &str, report: &TimingReport) -> Result<()> {
        if !KEPT_OPERATIONS.contains(&report.operation.as_str()) || !plain_id(&report.run_id) {
            return Ok(());
        }
        let mut kept = self.read_kept();
        let runs = kept.entry(project.to_owned()).or_default();
        runs.retain(|run| run.run_id != report.run_id);
        runs.insert(
            0,
            TimingRun {
                run_id: report.run_id.clone(),
                operation: report.operation.clone(),
                started_utc: report.started_utc,
                status: report.status,
                total_ns: report.total_ns,
            },
        );
        runs.truncate(KEPT_RUNS);
        deadlock_core::safety::write_json(&self.kept_runs_path(), &kept).map_err(AppError::from)
    }
    /// The kept runs of a project, newest first; a run whose saved report is gone is left out.
    pub fn timing_runs(&self, project: &str) -> Vec<TimingRun> {
        let mut runs = self.read_kept().remove(project).unwrap_or_default();
        runs.retain(|run| plain_id(&run.run_id) && self.run_report_path(&run.run_id).is_file());
        runs.sort_by(|a, b| b.started_utc.cmp(&a.started_utc));
        runs
    }
    /// The saved report of a kept run.
    pub fn timing_run(&self, run_id: &str) -> Result<TimingReport> {
        let known = plain_id(run_id) && self.read_kept().values().flatten().any(|run| run.run_id == run_id);
        let path = if known { self.run_report_path(run_id) } else { self.state_directory.join("operations").join("unknown run").join("timings.json") };
        deadlock_core::timing::read_report(&path).map_err(AppError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(app: &Application, operation: &str) -> TimingReport {
        app.operation(operation, |_, _| Ok(())).unwrap().1
    }

    #[test]
    fn keeps_the_last_ten_runs_of_each_project_newest_first() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().into()).unwrap();
        app.set_timing_project(Some("first".into()));
        let first: Vec<TimingReport> = (0..12).map(|_| run(&app, "Build project")).collect();
        app.set_timing_project(Some("second".into()));
        let second = run(&app, "Analyze project");
        let kept = app.timing_runs("first");
        assert_eq!(kept.len(), KEPT_RUNS);
        let newest: Vec<&str> = first.iter().rev().take(KEPT_RUNS).map(|r| r.run_id.as_str()).collect();
        let mut listed: Vec<&str> = kept.iter().map(|r| r.run_id.as_str()).collect();
        // Runs started in the same instant keep their order of saving.
        listed.sort_by_key(|id| newest.iter().position(|n| n == id).unwrap());
        assert_eq!(listed, newest);
        assert!(kept.windows(2).all(|pair| pair[0].started_utc >= pair[1].started_utc));
        assert_eq!(app.timing_runs("second").iter().map(|r| r.run_id.clone()).collect::<Vec<_>>(), vec![second.run_id.clone()]);
        assert_eq!(app.timing_run(&second.run_id).unwrap().operation, "Analyze project");
        assert_eq!(kept[0].status, TimingStatus::Succeeded);
    }

    #[test]
    fn leaves_out_previews_runs_without_a_project_and_reports_that_are_gone() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().into()).unwrap();
        run(&app, "Build project");
        assert!(app.timing_runs("first").is_empty());
        app.set_timing_project(Some("first".into()));
        run(&app, "Load model preview");
        app.waiting_operation("Preview local image", |_, _| Ok(())).unwrap();
        assert!(app.timing_runs("first").is_empty());
        let gone = run(&app, "Prepare character model");
        let kept = run(&app, "Build project");
        std::fs::remove_dir_all(folder.path().join("operations").join(&gone.run_id)).unwrap();
        assert_eq!(app.timing_runs("first").iter().map(|r| r.run_id.clone()).collect::<Vec<_>>(), vec![kept.run_id]);
        assert!(app.timing_run(&gone.run_id).is_err());
        assert!(app.timing_run("../first").is_err());
        assert!(app.timing_runs("other").is_empty());
    }

    #[test]
    fn a_failed_run_is_kept_with_its_result() {
        let folder = tempfile::tempdir().unwrap();
        let app = Application::new(folder.path().into()).unwrap();
        app.set_timing_project(Some("first".into()));
        let _ = app.operation("Build project", |_, _| -> Result<()> { Err(AppError::validation("Stopped", "fixture")) });
        assert_eq!(app.timing_runs("first")[0].status, TimingStatus::Failed);
    }

    #[test]
    fn every_kept_operation_is_an_operation_of_the_back_end() {
        let sources = [include_str!("app.rs"), include_str!("workflows.rs"), include_str!("preparation.rs"),
            include_str!("objects.rs"), include_str!("made_clips.rs")].concat();
        for name in KEPT_OPERATIONS {
            assert!(sources.contains(&format!("\"{name}\"")), "{name} is not an operation name");
        }
    }
}
