use std::path::Path;

use super::error::{CoreError, CoreResult};

pub fn remove_dir_if_exists(path: &Path) -> CoreResult<()> {
    if path.exists() {
        std::fs::remove_dir_all(path)
            .map_err(|error| CoreError::io(format!("removing {}", path.display()), error))?;
    }
    Ok(())
}

pub fn tail_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_non_empty_lines() {
        let text = (1..=30)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n\n");
        let tail = tail_lines(&text, 20);
        assert!(tail.starts_with("11\n"));
        assert!(tail.ends_with("30"));
    }

    #[test]
    fn removing_a_missing_folder_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        remove_dir_if_exists(&dir.path().join("missing")).unwrap();
        let nested = dir.path().join("a/b");
        std::fs::create_dir_all(&nested).unwrap();
        remove_dir_if_exists(&dir.path().join("a")).unwrap();
        assert!(!dir.path().join("a").exists());
    }
}
