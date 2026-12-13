//! Install local skill symlinks into Claude and Agent Skills directories.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn default_destinations(home: &Path) -> [PathBuf; 2] {
    [
        home.join(".claude").join("skills"),
        home.join(".agents").join("skills"),
    ]
}

pub fn link_skills(root: &Path, destinations: &[PathBuf]) -> io::Result<Vec<String>> {
    let root = fs::canonicalize(root)?;
    let mut skills = Vec::new();
    collect_skills(&root.join("harnesses"), &mut skills)?;
    skills.sort_by(|a, b| a.0.cmp(&b.0));

    for destination in destinations {
        if is_symlink_into_repo(destination, &root).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("checking destination {}: {error}", destination.display()),
            )
        })? {
            let resolved = fs::canonicalize(destination).unwrap_or_else(|_| destination.clone());
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "error: {} is a symlink into this repo ({}). Remove it and re-run; the script will recreate it as a real dir.",
                    destination.display(),
                    resolved.display()
                ),
            ));
        }
        fs::create_dir_all(destination).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("creating destination {}: {error}", destination.display()),
            )
        })?;
    }

    let mut output = Vec::new();
    for destination in destinations {
        for (name, source) in &skills {
            let target = destination.join(name);
            remove_existing_target(&target).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("removing {}: {error}", target.display()),
                )
            })?;
            create_directory_symlink(source, &target).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!(
                        "could not link {} to {}: {error}",
                        target.display(),
                        source.display()
                    ),
                )
            })?;
            output.push(format!(
                "linked {name} -> {} ({})",
                source.display(),
                destination.display()
            ));
        }
    }
    Ok(output)
}

fn collect_skills(directory: &Path, skills: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            let name = entry.file_name();
            if name != "node_modules" && name != "deprecated" && name != "misc" {
                collect_skills(&path, skills)?;
            }
        } else if kind.is_file() && entry.file_name() == "SKILL.md" {
            let parent = path.parent().expect("SKILL.md has a parent");
            let name = parent
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            skills.push((name, parent.to_owned()));
        }
    }
    Ok(())
}

fn is_symlink_into_repo(destination: &Path, root: &Path) -> io::Result<bool> {
    let metadata = match fs::symlink_metadata(destination) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if !metadata.file_type().is_symlink() {
        return Ok(false);
    }
    let resolved = fs::canonicalize(destination).or_else(|_| {
        let target = fs::read_link(destination)?;
        let target = if target.is_absolute() {
            target
        } else {
            destination.parent().unwrap_or(Path::new(".")).join(target)
        };
        normalize_existing_ancestor(&target)
    })?;
    Ok(resolved.starts_with(root))
}

fn normalize_existing_ancestor(path: &Path) -> io::Result<PathBuf> {
    let mut ancestor = path;
    let mut suffix = Vec::new();
    while !ancestor.exists() {
        let Some(name) = ancestor.file_name() else {
            break;
        };
        suffix.push(name.to_owned());
        ancestor = ancestor
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no existing path ancestor"))?;
    }
    let mut resolved = fs::canonicalize(ancestor)?;
    for component in suffix.into_iter().rev() {
        resolved.push(component);
    }
    Ok(resolved)
}

fn remove_existing_target(target: &Path) -> io::Result<()> {
    let Ok(metadata) = fs::symlink_metadata(target) else {
        return Ok(());
    };
    if metadata.file_type().is_symlink() || metadata.is_file() {
        fs::remove_file(target)
    } else if metadata.is_dir() {
        fs::remove_dir_all(target)
    } else {
        fs::remove_file(target)
    }
}

#[cfg(unix)]
fn create_directory_symlink(source: &Path, target: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

#[cfg(windows)]
fn create_directory_symlink(source: &Path, target: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_dir(source, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "oxcatalyst-link-skills-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn temp_roots_are_unique_when_parallel_tests_create_them_at_once() {
        // Parallel test threads can read the clock in the same tick; the
        // per-process counter must still keep every root distinct.
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    (0..500).map(|_| temp_root()).collect::<Vec<_>>()
                })
            })
            .collect();
        let roots: Vec<PathBuf> = handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect();
        let unique: std::collections::HashSet<&PathBuf> = roots.iter().collect();
        assert_eq!(unique.len(), roots.len());
    }

    fn skill(root: &Path, relative: &str) {
        let file = root.join("harnesses").join(relative).join("SKILL.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "---\nname: x\n---\n").unwrap();
    }

    fn supports_symlinks(root: &Path) -> bool {
        let target = root.join("symlink-capability-target");
        let link = root.join("symlink-capability-link");
        if fs::create_dir_all(&target).is_err() {
            return false;
        }
        let supported = create_directory_symlink(&target, &link).is_ok();
        let _ = fs::remove_file(link);
        supported
    }

    #[test]
    fn links_only_promoted_skills_into_both_destinations_and_replaces_existing_dirs() {
        let root = temp_root();
        if !supports_symlinks(&root) {
            let _ = fs::remove_dir_all(root);
            return;
        }
        skill(&root, "shared/alpha");
        skill(&root, "shared/in-progress/beta");
        skill(&root, "shared/deprecated/old");
        skill(&root, "shared/misc/old");
        skill(&root, "shared/node_modules/pkg");
        let dest_a = root.join("home/.claude/skills");
        let dest_b = root.join("home/.agents/skills");
        fs::create_dir_all(dest_a.join("alpha")).unwrap();
        fs::write(dest_a.join("alpha/old.txt"), "remove").unwrap();

        let output = match link_skills(&root, &[dest_a.clone(), dest_b.clone()]) {
            Ok(output) => output,
            Err(error)
                if error.kind() == io::ErrorKind::PermissionDenied
                    && error.to_string().contains("could not link") =>
            {
                let _ = fs::remove_dir_all(root);
                return;
            }
            Err(error) => panic!("link operation failed: {error}"),
        };
        assert_eq!(output.len(), 4);
        assert_eq!(
            fs::canonicalize(dest_a.join("alpha")).unwrap(),
            fs::canonicalize(root.join("harnesses/shared/alpha")).unwrap()
        );
        assert_eq!(
            fs::canonicalize(dest_a.join("beta")).unwrap(),
            fs::canonicalize(root.join("harnesses/shared/in-progress/beta")).unwrap()
        );
        assert!(!dest_a.join("alpha/old.txt").exists());
        assert!(!dest_a.join("old").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_destination_symlink_resolving_into_repository() {
        let root = temp_root();
        if !supports_symlinks(&root) {
            let _ = fs::remove_dir_all(root);
            return;
        }
        skill(&root, "shared/alpha");
        let target = root.join("inside");
        fs::create_dir_all(&target).unwrap();
        let link = root.join("destination-link");
        create_directory_symlink(&target, &link).unwrap();
        let error = link_skills(&root, std::slice::from_ref(&link)).unwrap_err();
        assert!(error.to_string().contains("symlink into this repo"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resolves_default_destinations() {
        assert_eq!(
            default_destinations(Path::new("H")),
            [
                PathBuf::from("H/.claude/skills"),
                PathBuf::from("H/.agents/skills")
            ]
        );
    }

    #[test]
    fn discovers_skills_and_respects_source_exclusions() {
        let root = temp_root();
        for relative in [
            "harnesses/a/SKILL.md",
            "harnesses/in-progress/b/SKILL.md",
            "harnesses/deprecated/c/SKILL.md",
            "harnesses/misc/d/SKILL.md",
            "harnesses/node_modules/e/SKILL.md",
        ] {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let mut skills = Vec::new();
        collect_skills(&root.join("harnesses"), &mut skills).unwrap();
        let names: Vec<_> = skills.into_iter().map(|(name, _)| name).collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"a".to_owned()));
        assert!(names.contains(&"b".to_owned()));
        let _ = fs::remove_dir_all(root);
    }
}
