use std::path::Path;
use tokio::process::Command;

/// Builds a shell `Command` for `command` in `workspace_root`.
/// When `sandboxed` is true, wraps execution in macOS `sandbox-exec` (Seatbelt)
/// or Linux `bwrap` (if installed) to confine writes to `workspace_root` and `/tmp`.
pub fn build_shell_command(workspace_root: &Path, command: &str, sandboxed: bool) -> Command {
    if sandboxed {
        #[cfg(target_os = "macos")]
        if Path::new("/usr/bin/sandbox-exec").is_file() {
            let profile = macos_seatbelt_profile(workspace_root);
            let mut cmd = Command::new("/usr/bin/sandbox-exec");
            cmd.arg("-p")
                .arg(profile)
                .arg("sh")
                .arg("-c")
                .arg(command)
                .current_dir(workspace_root);
            return cmd;
        }

        #[cfg(target_os = "linux")]
        if let Some(bwrap) = find_in_path("bwrap") {
            let ws = workspace_root.display().to_string();
            let mut cmd = Command::new(bwrap);
            cmd.args([
                "--ro-bind",
                "/",
                "/",
                "--bind",
                &ws,
                &ws,
                "--bind",
                "/tmp",
                "/tmp",
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "--die-with-parent",
                "sh",
                "-c",
                command,
            ])
            .current_dir(workspace_root);
            return cmd;
        }
    }

    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command).current_dir(workspace_root);
    cmd
}

/// Generates a minimal macOS Seatbelt profile allowing reads and confining file
/// writes to `workspace_root`, `/tmp`, `/private/tmp`, and `/dev/null`.
#[cfg(any(target_os = "macos", test))]
pub fn macos_seatbelt_profile(workspace_root: &Path) -> String {
    let escaped = escape_sbpl_string(&workspace_root.display().to_string());
    format!(
        "(version 1)\n\
         (allow default)\n\
         (deny file-write*)\n\
         (allow file-write* (subpath \"{escaped}\"))\n\
         (allow file-write* (subpath \"/tmp\") (subpath \"/private/tmp\") (subpath \"/var/folders\") (subpath \"/private/var/folders\"))\n\
         (allow file-write* (literal \"/dev/null\") (literal \"/dev/tty\"))\n"
    )
}

#[cfg(any(target_os = "macos", test))]
fn escape_sbpl_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(target_os = "linux")]
fn find_in_path(bin: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::macos_seatbelt_profile;

    #[test]
    fn seatbelt_profile_allows_workspace_and_denies_other_writes() {
        let profile = macos_seatbelt_profile(Path::new("/Users/dev/repo"));
        assert!(profile.contains("(deny file-write*)"));
        assert!(profile.contains("(subpath \"/Users/dev/repo\")"));
        assert!(profile.contains("(subpath \"/tmp\")"));
    }
}
