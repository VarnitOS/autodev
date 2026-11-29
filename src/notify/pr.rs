use crate::notify::MilestoneContext;

pub(crate) fn build_pr_body(_milestone_display: &str, _task_summary: &str, _files: &str, _commits: &str) -> String {
    todo!("Task 12")
}

pub async fn create_or_find_pr(_ctx: &MilestoneContext) -> anyhow::Result<Option<String>> {
    Ok(None) // stub until Task 12
}
