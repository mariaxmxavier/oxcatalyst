//! List repository skills as sorted, repository-relative SKILL.md paths.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn list_skills(root: &Path) -> io::Result<Vec<String>> {
    let harnesses = root.join("harnesses");
    let mut files = Vec::new();
    collect(&harnesses, &mut files)?;
    let mut relative = files
        .into_iter()
        .map(|file| {
            file.strip_prefix(root)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect::<Vec<_>>();
    relative.sort();
    Ok(relative)
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if entry.file_name() != "node_modules" {
                collect(&path, files)?;
            }
        } else if kind.is_file() && entry.file_name() == "SKILL.md" {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn root() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "oxcatalyst-list-skills-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ))
    }

    #[test]
    fn returns_sorted_relative_skill_files_and_skips_node_modules() {
        let root = root();
        for relative in [
            "harnesses/z/SKILL.md",
            "harnesses/a/deep/SKILL.md",
            "harnesses/a/node_modules/pkg/SKILL.md",
            "harnesses/node_modules/pkg/SKILL.md",
        ] {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        assert_eq!(
            list_skills(&root).unwrap(),
            vec!["harnesses/a/deep/SKILL.md", "harnesses/z/SKILL.md"]
        );
        let _ = fs::remove_dir_all(root);
    }
}
