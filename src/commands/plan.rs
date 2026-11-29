use std::path::Path;

pub fn cmd_plan(description: Option<String>, repo_path: &Path) -> anyhow::Result<()> {
    let autodev_dir = repo_path.join(".autodev");
    if !autodev_dir.exists() {
        return Err(anyhow::anyhow!(
            "No .autodev directory found. Run 'autodev init' first."
        ));
    }

    let spec_path = autodev_dir.join("SPEC.md");
    if spec_path.exists() {
        let content = std::fs::read_to_string(&spec_path)?;
        if !content.trim().is_empty() && !content.contains("(pending)") {
            println!("Plan already exists. Edit .autodev/TASKS.md or delete .autodev/SPEC.md to regenerate.");
            return Ok(());
        }
    }

    let questions_path = autodev_dir.join("QUESTIONS.md");

    if questions_path.exists() {
        // Phase 2: answers to questions → generate TASKS.md
        let questions = std::fs::read_to_string(&questions_path)?;
        let spec = std::fs::read_to_string(&spec_path).unwrap_or_default();
        let prompt = build_phase2_prompt(&spec, &questions);
        run_claude(&prompt, repo_path)?;
    } else if let Some(desc) = description {
        // Phase 1: description → SPEC.md + QUESTIONS.md
        let prompt = build_phase1_prompt(&desc);
        run_claude(&prompt, repo_path)?;
    } else {
        return Err(anyhow::anyhow!(
            "No description provided. Usage: autodev plan \"<description>\""
        ));
    }

    Ok(())
}

fn run_claude(prompt: &str, repo_path: &Path) -> anyhow::Result<()> {
    let status = std::process::Command::new("claude")
        .arg("--print")
        .arg(prompt)
        .current_dir(repo_path)
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                anyhow::anyhow!("autodev: 'claude' not found on PATH. Install Claude Code first.")
            } else {
                anyhow::anyhow!("Failed to spawn claude: {}", e)
            }
        })?
        .wait()?;

    if !status.success() {
        return Err(anyhow::anyhow!("claude exited with status: {}", status));
    }
    Ok(())
}

fn build_phase1_prompt(description: &str) -> String {
    format!(
        "You are helping plan a software project. The user wants to build: {}\n\n\
        Please:\n\
        1. Write a detailed project specification and save it to .autodev/SPEC.md\n\
        2. Ask clarifying questions and save them to .autodev/QUESTIONS.md\n\
        Format questions as a numbered list.\n\
        When done, output: AUTODEV_STATUS: DONE",
        description
    )
}

fn build_phase2_prompt(spec: &str, questions: &str) -> String {
    format!(
        "Based on this specification:\n{}\n\nAnd these Q&A:\n{}\n\n\
        Please create a detailed task breakdown in .autodev/TASKS.md.\n\
        Format as:\n\
        ## Milestone N: name\n\
        - [ ] Task description — Acceptance: criteria\n\n\
        When done, output: AUTODEV_STATUS: DONE",
        spec, questions
    )
}
