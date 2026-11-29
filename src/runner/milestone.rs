pub struct Task { pub description: String, pub done: bool, pub blocked: bool }
pub struct Milestone {
    pub number: u32, pub name: String, pub slug: String, pub tasks: Vec<Task>,
}
impl Milestone {
    pub fn done_count(&self) -> usize { self.tasks.iter().filter(|t| t.done).count() }
    pub fn total_count(&self) -> usize { self.tasks.len() }
}
pub fn parse_tasks(_tasks_path: &std::path::Path) -> anyhow::Result<Vec<Milestone>> {
    todo!("Task 5")
}
pub fn count_remaining(milestones: &[Milestone]) -> usize {
    milestones.iter().map(|m| m.total_count() - m.done_count()).sum()
}
