use crate::cost::CostAccumulator;

pub struct MilestoneSummary { pub name: String, pub done: usize, pub total: usize }
#[derive(Debug, PartialEq)]
pub enum IterationEntryStatus { Running, Done, Blocked }
pub struct IterationEntry {
    pub timestamp: String, pub iter_num: u32, pub max_iter: u32,
    pub task: String, pub status: IterationEntryStatus,
    pub duration_secs: Option<u64>, pub commit_hash: Option<String>,
}
pub struct App {
    pub milestones: Vec<MilestoneSummary>, pub iterations: Vec<IterationEntry>,
    pub cost: CostAccumulator, pub last_files: Vec<String>,
    pub last_tests: Option<String>, pub should_quit: bool, pub project_name: String,
    pub pending_notifications: Vec<(String, String)>,
}
impl App {
    pub fn new(project_name: String, cost: CostAccumulator) -> Self {
        Self { milestones: vec![], iterations: vec![], cost, last_files: vec![],
               last_tests: None, should_quit: false, project_name,
               pending_notifications: vec![] }
    }
    pub fn push_iteration(&mut self, entry: IterationEntry) { self.iterations.push(entry); }
    pub fn set_milestones(&mut self, ms: Vec<MilestoneSummary>) { self.milestones = ms; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::CostAccumulator;

    #[test]
    fn push_iteration_stores_entry() {
        let mut app = App::new("my-project".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        app.push_iteration(IterationEntry {
            timestamp: "01:42:37".into(),
            iter_num: 4, max_iter: 50,
            task: "Implement save_todos()".into(),
            status: IterationEntryStatus::Done,
            duration_secs: Some(3),
            commit_hash: Some("d9a7776".into()),
        });
        assert_eq!(app.iterations.len(), 1);
        assert_eq!(app.iterations[0].commit_hash.as_deref(), Some("d9a7776"));
    }

    #[test]
    fn set_milestones_replaces() {
        let mut app = App::new("x".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        app.set_milestones(vec![
            MilestoneSummary { name: "persistence".into(), done: 3, total: 4 },
        ]);
        assert_eq!(app.milestones[0].done, 3);
    }

    #[test]
    fn should_quit_starts_false() {
        let app = App::new("x".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        assert!(!app.should_quit);
    }

    #[test]
    fn pending_notifications_starts_empty_and_accumulates() {
        let mut app = App::new("x".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        assert!(app.pending_notifications.is_empty());
        app.pending_notifications.push(("setup".into(), "Setup".into()));
        app.pending_notifications.push(("auth".into(), "Auth".into()));
        assert_eq!(app.pending_notifications.len(), 2);
        assert_eq!(app.pending_notifications[0].0, "setup");
        assert_eq!(app.pending_notifications[1].1, "Auth");
    }
}
