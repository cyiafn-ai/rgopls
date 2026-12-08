//! Repository state the gate insists on: hooks installed, work on a topic
//! branch, and the checked tree being exactly what is committed or pushed.

use std::path::Path;

use crate::process::git;

/// The directory of tracked hooks, relative to the repository root.
const HOOKS_PATH: &str = ".githooks";
/// The branch that only pull requests may change.
const PROTECTED_BRANCH: &str = "main";
/// What git reports for the commit of a ref that does not exist.
const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

pub fn install_hooks(root: &Path) -> Result<(), String> {
    git(root, &["config", "core.hooksPath", HOOKS_PATH]).map(drop)
}

pub fn ensure_hooks_installed(root: &Path) -> Result<(), String> {
    let configured = git(root, &["config", "--get", "core.hooksPath"]).unwrap_or_default();
    if configured == HOOKS_PATH {
        Ok(())
    } else {
        Err("git hooks are not installed: run `cargo xtask install-hooks`".to_owned())
    }
}

pub fn ensure_topic_branch(root: &Path) -> Result<(), String> {
    if git(root, &["branch", "--show-current"])? == PROTECTED_BRANCH {
        Err(format!(
            "commits on `{PROTECTED_BRANCH}` are not allowed: work on a branch and open a pull request"
        ))
    } else {
        Ok(())
    }
}

/// Fails if the working tree differs from the index, because the gate checks
/// the files on disk and those must be exactly what gets committed.
pub fn ensure_index_matches_worktree(root: &Path) -> Result<(), String> {
    let status = git(root, &["status", "--porcelain"])?;
    let unstaged: Vec<&str> = status
        .lines()
        .filter(|line| !is_fully_staged(line))
        .collect();
    if unstaged.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "stage or stash these files first, so the checked tree is the committed tree:\n{}",
            unstaged.join("\n")
        ))
    }
}

/// A porcelain status line whose worktree column is blank has no unstaged part.
fn is_fully_staged(status_line: &str) -> bool {
    status_line.chars().nth(1) == Some(' ')
}

/// Validates the ref updates git feeds a pre-push hook on stdin, one per line
/// as `<local ref> <local commit> <remote ref> <remote commit>`.
pub fn ensure_pushable(root: &Path, updates: &str) -> Result<(), String> {
    let head = git(root, &["rev-parse", "HEAD"])?;
    for update in updates.lines() {
        let mut fields = update.split_whitespace().skip(1);
        let (Some(commit), Some(remote_ref)) = (fields.next(), fields.next()) else {
            return Err(format!("unexpected pre-push input: {update}"));
        };
        if remote_ref == format!("refs/heads/{PROTECTED_BRANCH}") {
            return Err(format!(
                "pushing to `{PROTECTED_BRANCH}` is not allowed: open a pull request"
            ));
        }
        if commit != NO_COMMIT && commit != head {
            return Err(format!(
                "{remote_ref} would receive {commit}, but the gate can only vouch for HEAD: check that branch out and push again"
            ));
        }
    }
    if git(root, &["status", "--porcelain"])?.is_empty() {
        Ok(())
    } else {
        Err(
            "commit or stash local changes first, so the checked tree is the pushed tree"
                .to_owned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::is_fully_staged;

    #[test]
    fn only_lines_with_a_blank_worktree_column_are_staged() {
        for staged in ["M  src/a.rs", "A  src/b.rs", "R  old -> new", "D  gone.rs"] {
            assert!(is_fully_staged(staged), "{staged} is fully staged");
        }
        for unstaged in [
            "MM src/a.rs",
            " M src/a.rs",
            "?? new.rs",
            "AM src/b.rs",
            " D gone.rs",
        ] {
            assert!(
                !is_fully_staged(unstaged),
                "{unstaged} has unstaged changes"
            );
        }
    }
}
