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
}
impl App {
    pub fn new(project_name: String, cost: CostAccumulator) -> Self {
        Self { milestones: vec![], iterations: vec![], cost, last_files: vec![],
               last_tests: None, should_quit: false, project_name }
    }
    pub fn push_iteration(&mut self, entry: IterationEntry) { self.iterations.push(entry); }
    pub fn set_milestones(&mut self, ms: Vec<MilestoneSummary>) { self.milestones = ms; }
}
