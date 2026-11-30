use std::path::Path;

pub struct Task {
    pub description: String,
    pub done: bool,
    pub blocked: bool,
}

pub struct Milestone {
    pub number: u32,
    pub name: String,
    pub slug: String,
    pub tasks: Vec<Task>,
}

impl Milestone {
    pub fn done_count(&self) -> usize { self.tasks.iter().filter(|t| t.done).count() }
    pub fn total_count(&self) -> usize { self.tasks.len() }
}

const MILESTONE_PREFIX: &str = "## Milestone ";

pub fn parse_tasks(tasks_path: &Path) -> anyhow::Result<Vec<Milestone>> {
    let content = std::fs::read_to_string(tasks_path)
        .map_err(|e| anyhow::anyhow!("Failed to read {}: {}", tasks_path.display(), e))?;

    let mut milestones: Vec<Milestone> = Vec::new();

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix(MILESTONE_PREFIX) {
            // rest is e.g. "2: persistence"
            let colon = rest.find(':').unwrap_or(rest.len());
            let number: u32 = rest[..colon].trim().parse().unwrap_or(0);
            let name = if colon < rest.len() { rest[colon + 1..].trim() } else { "" }.to_string();
            let slug = make_slug(&name);
            milestones.push(Milestone { number, name, slug, tasks: Vec::new() });
        } else if let Some(ms) = milestones.last_mut() {
            if line.starts_with("- [x]") || line.starts_with("- [ ]") {
                let done = line.starts_with("- [x]");
                let blocked = line.contains("BLOCKED:");
                ms.tasks.push(Task { description: line.to_string(), done, blocked });
            }
        }
    }

    Ok(milestones)
}

pub(crate) fn make_slug(name: &str) -> String {
    name.to_ascii_lowercase()
        .chars()
        .map(|c| if c == ' ' { '-' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

pub fn count_remaining(milestones: &[Milestone]) -> usize {
    milestones.iter().map(|m| m.total_count() - m.done_count()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    const SAMPLE: &str = "# Tasks\n\n## Milestone 2: persistence\n\
        - [x] Add storage module — Acceptance: writes to disk\n\
        - [ ] Wire save_todos() — Acceptance: todos persist\n\n\
        ## Milestone 3: cli-commands\n\
        - [ ] Add `todo add` — Acceptance: adds a todo\n\
        - [ ] Add `todo list` — Acceptance: lists todos\n";

    fn sample() -> Vec<Milestone> {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(SAMPLE.as_bytes()).unwrap();
        parse_tasks(f.path()).unwrap()
    }

    #[test]
    fn parses_two_milestones() { assert_eq!(sample().len(), 2); }

    #[test]
    fn milestone_number_name_slug() {
        let ms = sample();
        assert_eq!(ms[0].number, 2);
        assert_eq!(ms[0].name, "persistence");
        assert_eq!(ms[0].slug, "persistence");
        assert_eq!(ms[1].name, "cli-commands");
        assert_eq!(ms[1].slug, "cli-commands");
    }

    #[test]
    fn task_counts() {
        let ms = sample();
        assert_eq!(ms[0].done_count(), 1);
        assert_eq!(ms[0].total_count(), 2);
        assert_eq!(ms[1].done_count(), 0);
        assert_eq!(ms[1].total_count(), 2);
    }

    #[test]
    fn count_remaining_sums_all_incomplete() {
        assert_eq!(count_remaining(&sample()), 3);
    }

    #[test]
    fn empty_file_returns_empty_vec() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"# Tasks\n").unwrap();
        assert!(parse_tasks(f.path()).unwrap().is_empty());
    }

    #[test]
    fn blocked_task_marked_correctly() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"## Milestone 1: setup\n- [x] ~~Fix it~~ BLOCKED: failed\n").unwrap();
        let ms = parse_tasks(f.path()).unwrap();
        assert!(ms[0].tasks[0].blocked);
        assert!(ms[0].tasks[0].done);
    }

    #[test]
    fn heading_without_colon_does_not_panic() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"## Milestone 2\n- [ ] Task A\n").unwrap();
        let ms = parse_tasks(f.path()).unwrap();
        assert_eq!(ms[0].number, 2);
        assert_eq!(ms[0].name, "");
    }
}
