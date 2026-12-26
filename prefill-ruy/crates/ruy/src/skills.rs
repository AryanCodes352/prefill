use std::fs;
use std::path::{Path, PathBuf};

/// Metadata for one discovered `SKILL.md` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillMeta {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

/// Discovered skills from workspace and user skill directories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillRegistry {
    skills: Vec<SkillMeta>,
}

impl SkillRegistry {
    /// Scans `.ruy/skills`, `.agents/skills`, `~/.config/ruy/skills`, and `~/.agents/skills`.
    pub fn discover(workspace_root: &Path) -> Self {
        let mut roots = vec![
            workspace_root.join(".ruy/skills"),
            workspace_root.join(".agents/skills"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            roots.push(home.join(".config/ruy/skills"));
            roots.push(home.join(".agents/skills"));
        }
        Self::discover_from_roots(&roots)
    }

    pub fn discover_from_roots(roots: &[PathBuf]) -> Self {
        let mut skills = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for root in roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for dir in dirs {
                let skill_file = dir.join("SKILL.md");
                if !skill_file.is_file() {
                    continue;
                }
                let Ok(raw) = fs::read_to_string(&skill_file) else {
                    continue;
                };
                let fallback = dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("skill")
                    .to_string();
                let (name, description) = parse_frontmatter(&raw, &fallback);
                if seen.insert(name.to_ascii_lowercase()) {
                    skills.push(SkillMeta {
                        name,
                        description,
                        path: skill_file,
                    });
                }
            }
        }
        Self { skills }
    }

    pub fn list(&self) -> &[SkillMeta] {
        &self.skills
    }

    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<&SkillMeta> {
        let q = name.trim().to_ascii_lowercase();
        self.skills
            .iter()
            .find(|s| s.name.to_ascii_lowercase() == q)
    }

    /// Reads the full markdown body of a skill by name.
    pub fn load_body(&self, name: &str) -> Result<String, String> {
        let meta = self
            .find(name)
            .ok_or_else(|| format!("unknown skill '{name}'"))?;
        fs::read_to_string(&meta.path)
            .map_err(|err| format!("failed to read skill '{}': {err}", meta.path.display()))
    }

    /// Renders a compact one-line-per-skill index for the system prompt.
    pub fn prompt_index(&self) -> String {
        if self.skills.is_empty() {
            return String::new();
        }
        let mut out =
            String::from("\n\nAvailable skills (use read_file on the path when a task matches):\n");
        for s in self.skills.iter().take(24) {
            out.push_str(&format!(
                "- {} ({}): {}\n",
                s.name,
                s.path.display(),
                s.description
            ));
        }
        out
    }
}

fn parse_frontmatter(raw: &str, fallback_name: &str) -> (String, String) {
    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix("---")
        && let Some(end) = rest.find("\n---")
    {
        for line in rest[..end].lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
                if key == "name" && !val.is_empty() {
                    name = val;
                } else if key == "description" && !val.is_empty() {
                    description = val;
                }
            }
        }
    }
    if description.is_empty() {
        description = raw
            .lines()
            .find(|l| !l.trim().is_empty() && !l.trim().starts_with("---"))
            .unwrap_or("Skill instructions")
            .trim()
            .trim_start_matches('#')
            .trim()
            .chars()
            .take(120)
            .collect();
    }
    (name, description)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tempfile::tempdir;

    use super::SkillRegistry;

    #[test]
    fn discovers_skills_parses_frontmatter_and_dedupes() {
        let dir = tempdir().unwrap();
        let ws_skills = dir.path().join("ws_skills");
        let user_skills = dir.path().join("user_skills");
        fs::create_dir_all(ws_skills.join("tdd")).unwrap();
        fs::create_dir_all(user_skills.join("tdd")).unwrap();
        fs::create_dir_all(user_skills.join("deploy")).unwrap();

        fs::write(
            ws_skills.join("tdd/SKILL.md"),
            "---\nname: tdd\ndescription: Red-green-refactor loop\n---\n# TDD\nWrite tests first.",
        )
        .unwrap();
        fs::write(
            user_skills.join("tdd/SKILL.md"),
            "---\nname: tdd\ndescription: Lower priority duplicate\n---\nDup",
        )
        .unwrap();
        fs::write(
            user_skills.join("deploy/SKILL.md"),
            "# Deploy Guide\nRun deploy.sh",
        )
        .unwrap();

        let reg = SkillRegistry::discover_from_roots(&[ws_skills, user_skills]);
        assert_eq!(reg.list().len(), 2);
        assert_eq!(
            reg.find("tdd").unwrap().description,
            "Red-green-refactor loop"
        );
        assert!(reg.load_body("tdd").unwrap().contains("Write tests first."));
        assert!(reg.prompt_index().contains("- tdd ("));
    }
}
