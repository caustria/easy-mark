use std::collections::hash_map::DefaultHasher;
use std::ffi::{OsStr, OsString};
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output};

use crate::models::{
    GitFileStatus, GitFileVersions, GitOperationResult, GitRepositoryStatus, GitStatusCode,
    GitStatusResponse,
};

pub trait GitProvider {
    fn status(&self, root_id: &str, workspace_root: &Path) -> GitStatusResponse;
    fn stage(
        &self,
        root_id: &str,
        workspace_root: &Path,
        relative_paths: &[String],
    ) -> Result<GitOperationResult, String>;
    fn unstage(
        &self,
        root_id: &str,
        workspace_root: &Path,
        relative_paths: &[String],
    ) -> Result<GitOperationResult, String>;
    fn commit(
        &self,
        root_id: &str,
        workspace_root: &Path,
        message: &str,
        amend: bool,
    ) -> Result<GitOperationResult, String>;
    fn discard(
        &self,
        root_id: &str,
        workspace_root: &Path,
        relative_paths: &[String],
    ) -> Result<GitOperationResult, String>;
    fn init(&self, root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String>;
    fn checkout_branch(
        &self,
        root_id: &str,
        workspace_root: &Path,
        branch: &str,
        create: bool,
    ) -> Result<GitOperationResult, String>;
    fn fetch(&self, root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String>;
    fn pull(&self, root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String>;
    fn push(&self, root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String>;
    fn diff(
        &self,
        root_id: &str,
        workspace_root: &Path,
        relative_path: &str,
    ) -> Result<String, String>;
    fn file_versions(
        &self,
        root_id: &str,
        workspace_root: &Path,
        relative_path: &str,
        head_relative_path: Option<&str>,
    ) -> Result<GitFileVersions, String>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GitCliProvider;

#[derive(Debug)]
struct Repository {
    root: PathBuf,
    workspace_prefix: String,
}

impl GitProvider for GitCliProvider {
    fn status(&self, root_id: &str, workspace_root: &Path) -> GitStatusResponse {
        if !git_available(workspace_root) {
            return GitStatusResponse {
                git_available: false,
                repository: None,
                error: None,
            };
        }

        let repository = match discover_repository(workspace_root) {
            Ok(Some(repository)) => repository,
            Ok(None) => {
                return GitStatusResponse {
                    git_available: true,
                    repository: None,
                    error: None,
                }
            }
            Err(error) => {
                return GitStatusResponse {
                    git_available: true,
                    repository: None,
                    error: Some(error),
                }
            }
        };

        match read_status(root_id, &repository) {
            Ok(status) => GitStatusResponse {
                git_available: true,
                repository: Some(status),
                error: None,
            },
            Err(error) => GitStatusResponse {
                git_available: true,
                repository: None,
                error: Some(error),
            },
        }
    }

    fn stage(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        relative_paths: &[String],
    ) -> Result<GitOperationResult, String> {
        let repository = require_repository(workspace_root)?;
        let paths = scoped_paths(&repository, relative_paths)?;
        let mut args = vec![
            OsString::from("add"),
            OsString::from("-A"),
            OsString::from("--"),
        ];
        args.extend(paths.iter().cloned());
        run_checked(&repository.root, args)?;
        Ok(operation_result(
            if relative_paths.is_empty() {
                "Staged all workspace changes"
            } else {
                "Staged selected changes"
            },
            relative_paths,
        ))
    }

    fn unstage(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        relative_paths: &[String],
    ) -> Result<GitOperationResult, String> {
        let repository = require_repository(workspace_root)?;
        let paths = scoped_paths(&repository, relative_paths)?;
        let has_head = repository_has_head(&repository);
        let mut args = if has_head {
            vec![
                OsString::from("restore"),
                OsString::from("--staged"),
                OsString::from("--"),
            ]
        } else {
            vec![
                OsString::from("rm"),
                OsString::from("--cached"),
                OsString::from("-r"),
                OsString::from("--ignore-unmatch"),
                OsString::from("--"),
            ]
        };
        args.extend(paths.iter().cloned());
        run_checked(&repository.root, args)?;
        Ok(operation_result(
            if relative_paths.is_empty() {
                "Unstaged all workspace changes"
            } else {
                "Unstaged selected changes"
            },
            relative_paths,
        ))
    }

    fn commit(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        message: &str,
        amend: bool,
    ) -> Result<GitOperationResult, String> {
        let message = message.trim();
        if message.is_empty() {
            return Err("Commit message cannot be empty".into());
        }
        let repository = require_repository(workspace_root)?;
        if !amend {
            let output = run(
                &repository.root,
                [
                    OsStr::new("diff"),
                    OsStr::new("--cached"),
                    OsStr::new("--quiet"),
                ],
            )?;
            if output.status.success() {
                return Err("There are no staged changes to commit".into());
            }
            if output.status.code() != Some(1) {
                return Err(command_error("Could not inspect the Git index", &output));
            }
        } else if !repository_has_head(&repository) {
            return Err("Cannot amend before the first commit".into());
        }

        let mut args = vec![OsString::from("commit")];
        if amend {
            args.push(OsString::from("--amend"));
        }
        args.extend([OsString::from("-m"), OsString::from(message)]);
        run_checked(&repository.root, args)?;
        Ok(GitOperationResult {
            message: if amend {
                "Amended the current commit"
            } else {
                "Created commit"
            }
            .into(),
            changed_paths: Vec::new(),
        })
    }

    fn discard(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        relative_paths: &[String],
    ) -> Result<GitOperationResult, String> {
        if relative_paths.is_empty() {
            return Err("Select at least one tracked path to discard".into());
        }
        let repository = require_repository(workspace_root)?;
        let paths = scoped_paths(&repository, relative_paths)?;
        let mut args = vec![
            OsString::from("restore"),
            OsString::from("--worktree"),
            OsString::from("--"),
        ];
        args.extend(paths.iter().cloned());
        run_checked(&repository.root, args)?;
        Ok(operation_result(
            "Restored selected worktree files",
            relative_paths,
        ))
    }

    fn init(&self, _root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String> {
        if !git_available(workspace_root) {
            return Err("Git is not installed or is not available on PATH".into());
        }
        if discover_repository(workspace_root)?.is_some() {
            return Err("This workspace is already inside a Git repository".into());
        }
        run_checked(workspace_root, [OsStr::new("init")])?;
        Ok(GitOperationResult {
            message: "Initialized a Git repository".into(),
            changed_paths: vec![".git".into()],
        })
    }

    fn checkout_branch(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        branch: &str,
        create: bool,
    ) -> Result<GitOperationResult, String> {
        let branch = branch.trim();
        if branch.is_empty() {
            return Err("Branch name cannot be empty".into());
        }
        let repository = require_repository(workspace_root)?;
        let validation = run(
            &repository.root,
            [
                OsStr::new("check-ref-format"),
                OsStr::new("--branch"),
                OsStr::new(branch),
            ],
        )?;
        if !validation.status.success() {
            return Err("Branch name is not valid".into());
        }
        let dirty = run(
            &repository.root,
            [
                OsStr::new("status"),
                OsStr::new("--porcelain"),
                OsStr::new("-z"),
                OsStr::new("--untracked-files=all"),
            ],
        )?;
        if !dirty.status.success() {
            return Err(command_error(
                "Could not verify the repository before switching branches",
                &dirty,
            ));
        }
        if !dirty.stdout.is_empty() {
            return Err(
                "Commit, stash, or discard all repository changes before switching branches".into(),
            );
        }
        let mut args = vec![OsString::from("switch")];
        if create {
            args.push(OsString::from("-c"));
        } else {
            args.push(OsString::from("--no-guess"));
        }
        args.push(OsString::from(branch));
        run_checked(&repository.root, args)?;
        Ok(GitOperationResult {
            message: if create {
                format!("Created and switched to branch {branch}")
            } else {
                format!("Switched to branch {branch}")
            },
            changed_paths: Vec::new(),
        })
    }

    fn fetch(&self, _root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String> {
        let repository = require_repository(workspace_root)?;
        run_checked(
            &repository.root,
            [
                OsStr::new("fetch"),
                OsStr::new("--all"),
                OsStr::new("--prune"),
            ],
        )?;
        Ok(operation_result("Fetched remote updates", &[]))
    }

    fn pull(&self, _root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String> {
        let repository = require_repository(workspace_root)?;
        require_clean_worktree(&repository)?;
        run_checked(
            &repository.root,
            [OsStr::new("pull"), OsStr::new("--ff-only")],
        )?;
        Ok(operation_result("Pulled remote updates", &[]))
    }

    fn push(&self, _root_id: &str, workspace_root: &Path) -> Result<GitOperationResult, String> {
        let repository = require_repository(workspace_root)?;
        let upstream = run(
            &repository.root,
            [
                OsStr::new("rev-parse"),
                OsStr::new("--abbrev-ref"),
                OsStr::new("--symbolic-full-name"),
                OsStr::new("@{upstream}"),
            ],
        )?;
        if upstream.status.success() {
            run_checked(&repository.root, [OsStr::new("push")])?;
        } else {
            let branch = current_branch(&repository)?;
            let remotes = run_checked(&repository.root, [OsStr::new("remote")])?;
            if !String::from_utf8_lossy(&remotes.stdout)
                .lines()
                .any(|remote| remote == "origin")
            {
                return Err(
                    "No upstream is configured and the repository has no 'origin' remote".into(),
                );
            }
            run_checked(
                &repository.root,
                [
                    OsStr::new("push"),
                    OsStr::new("--set-upstream"),
                    OsStr::new("origin"),
                    OsStr::new(&branch),
                ],
            )?;
        }
        Ok(operation_result("Pushed commits to the remote", &[]))
    }

    fn diff(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        relative_path: &str,
    ) -> Result<String, String> {
        let repository = require_repository(workspace_root)?;
        let paths = scoped_paths(&repository, &[relative_path.to_string()])?;
        let path = paths
            .first()
            .ok_or_else(|| "A file path is required".to_string())?;
        let mut args = vec![
            OsString::from("diff"),
            OsString::from("--no-ext-diff"),
            OsString::from("--no-color"),
            OsString::from("--find-renames"),
        ];
        if repository_has_head(&repository) {
            args.push(OsString::from("HEAD"));
        }
        args.extend([OsString::from("--"), path.clone()]);
        let output = run(&repository.root, args.iter().map(OsString::as_os_str))?;
        if !output.status.success() {
            return Err(command_error("Could not read Git diff", &output));
        }
        let mut diff = String::from_utf8_lossy(&output.stdout).into_owned();
        if diff.is_empty() {
            let absolute = repository.root.join(path);
            if absolute.is_file() && is_untracked(&repository, path)? {
                let text = std::fs::read_to_string(&absolute)
                    .map_err(|error| format!("Could not read untracked file: {error}"))?;
                diff = render_untracked_diff(relative_path, &text);
            }
        }
        Ok(diff)
    }

    fn file_versions(
        &self,
        _root_id: &str,
        workspace_root: &Path,
        relative_path: &str,
        head_relative_path: Option<&str>,
    ) -> Result<GitFileVersions, String> {
        validate_relative_path(relative_path)?;
        if let Some(path) = head_relative_path {
            validate_relative_path(path)?;
        }
        let repository = require_repository(workspace_root)?;
        let current = scoped_paths(&repository, &[relative_path.to_string()])?
            .into_iter()
            .next()
            .ok_or_else(|| "A file path is required".to_string())?;
        let head_path = scoped_paths(
            &repository,
            &[head_relative_path.unwrap_or(relative_path).to_string()],
        )?
        .into_iter()
        .next()
        .ok_or_else(|| "A HEAD file path is required".to_string())?;

        let head = if repository_has_head(&repository) {
            read_git_blob(
                &repository,
                &format!("HEAD:{}", head_path.to_string_lossy()),
            )?
        } else {
            None
        };
        let index = read_git_blob(&repository, &format!(":{}", current.to_string_lossy()))?;
        let worktree = read_workspace_text(workspace_root, relative_path)?;
        Ok(GitFileVersions {
            relative_path: relative_path.to_string(),
            head,
            index,
            worktree,
        })
    }
}

fn current_branch(repository: &Repository) -> Result<String, String> {
    let output = run_checked(
        &repository.root,
        [OsStr::new("branch"), OsStr::new("--show-current")],
    )?;
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if branch.is_empty() {
        Err("Push requires a checked-out branch; detached HEAD is not supported".into())
    } else {
        Ok(branch)
    }
}

fn require_clean_worktree(repository: &Repository) -> Result<(), String> {
    let output = run_checked(
        &repository.root,
        [
            OsStr::new("status"),
            OsStr::new("--porcelain"),
            OsStr::new("--untracked-files=no"),
        ],
    )?;
    if output.stdout.is_empty() {
        Ok(())
    } else {
        Err("Commit, stash, or discard tracked changes before pulling".into())
    }
}

fn git_available(working_directory: &Path) -> bool {
    run(working_directory, [OsStr::new("--version")])
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn discover_repository(workspace_root: &Path) -> Result<Option<Repository>, String> {
    let output = run(
        workspace_root,
        [
            OsStr::new("rev-parse"),
            OsStr::new("--path-format=absolute"),
            OsStr::new("--show-toplevel"),
        ],
    )?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("not a git repository") {
            return Ok(None);
        }
        return Err(command_error("Could not discover Git repository", &output));
    }
    let root = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let root = root
        .canonicalize()
        .map_err(|error| format!("Could not canonicalize Git repository root: {error}"))?;
    let workspace = workspace_root
        .canonicalize()
        .map_err(|error| format!("Could not canonicalize workspace root: {error}"))?;
    let prefix = workspace
        .strip_prefix(&root)
        .map_err(|_| "Git repository does not contain the workspace root".to_string())?;
    Ok(Some(Repository {
        root,
        workspace_prefix: slash_path(prefix),
    }))
}

fn require_repository(workspace_root: &Path) -> Result<Repository, String> {
    if !git_available(workspace_root) {
        return Err("Git is not installed or is not available on PATH".into());
    }
    discover_repository(workspace_root)?.ok_or_else(|| "Workspace is not a Git repository".into())
}

fn read_status(root_id: &str, repository: &Repository) -> Result<GitRepositoryStatus, String> {
    let pathspec = if repository.workspace_prefix.is_empty() {
        ".".to_string()
    } else {
        repository.workspace_prefix.clone()
    };
    let output = run(
        &repository.root,
        [
            OsStr::new("status"),
            OsStr::new("--porcelain=v2"),
            OsStr::new("-z"),
            OsStr::new("--branch"),
            OsStr::new("--untracked-files=all"),
            OsStr::new("--ignored=matching"),
            OsStr::new("--"),
            OsStr::new(&pathspec),
        ],
    )?;
    if !output.status.success() {
        return Err(command_error("Could not read Git status", &output));
    }
    parse_status(root_id, repository, &output.stdout)
}

fn parse_status(
    root_id: &str,
    repository: &Repository,
    output: &[u8],
) -> Result<GitRepositoryStatus, String> {
    let mut branch = None;
    let mut head = None;
    let mut files = Vec::new();
    let records: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
    let mut index = 0;
    while index < records.len() {
        let record = String::from_utf8_lossy(records[index]);
        index += 1;
        if record.is_empty() {
            continue;
        }
        if let Some(value) = record.strip_prefix("# branch.head ") {
            branch = (value != "(detached)").then(|| value.to_string());
            continue;
        }
        if let Some(value) = record.strip_prefix("# branch.oid ") {
            head = (value != "(initial)").then(|| value.to_string());
            continue;
        }
        if let Some(path) = record.strip_prefix("? ") {
            push_status(
                &mut files,
                repository,
                path,
                None,
                GitStatusCode::Unmodified,
                GitStatusCode::Untracked,
            );
            continue;
        }
        if let Some(path) = record.strip_prefix("! ") {
            push_status(
                &mut files,
                repository,
                path,
                None,
                GitStatusCode::Unmodified,
                GitStatusCode::Ignored,
            );
            continue;
        }

        let kind = record.as_bytes()[0] as char;
        if !matches!(kind, '1' | '2' | 'u') {
            continue;
        }
        let xy = record.splitn(3, ' ').nth(1).unwrap_or("..");
        let (index_status, worktree_status) = if kind == 'u' {
            (GitStatusCode::Conflicted, GitStatusCode::Conflicted)
        } else {
            (
                map_status(xy.chars().next().unwrap_or('.')),
                map_status(xy.chars().nth(1).unwrap_or('.')),
            )
        };
        let field_count = match kind {
            '1' => 9,
            '2' => 10,
            'u' => 11,
            _ => 0,
        };
        let path_field = record
            .splitn(field_count, ' ')
            .nth(field_count.saturating_sub(1))
            .unwrap_or_default();
        let original = if kind == '2' && index < records.len() {
            let value = String::from_utf8_lossy(records[index]).into_owned();
            index += 1;
            Some(value)
        } else {
            None
        };
        push_status(
            &mut files,
            repository,
            path_field,
            original.as_deref(),
            index_status,
            worktree_status,
        );
    }
    files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(GitRepositoryStatus {
        id: repository_id(&repository.root),
        root_id: root_id.to_string(),
        repository_root: repository.root.display().to_string(),
        branch,
        head,
        files,
    })
}

fn push_status(
    files: &mut Vec<GitFileStatus>,
    repository: &Repository,
    path: &str,
    original: Option<&str>,
    index_status: GitStatusCode,
    worktree_status: GitStatusCode,
) {
    let Some(relative_path) = workspace_relative(repository, path) else {
        return;
    };
    files.push(GitFileStatus {
        relative_path,
        original_relative_path: original.and_then(|path| workspace_relative(repository, path)),
        index_status,
        worktree_status,
    });
}

fn map_status(code: char) -> GitStatusCode {
    match code {
        'A' => GitStatusCode::Added,
        'M' | 'T' => GitStatusCode::Modified,
        'D' => GitStatusCode::Deleted,
        'R' => GitStatusCode::Renamed,
        'C' => GitStatusCode::Copied,
        'U' => GitStatusCode::Conflicted,
        '?' => GitStatusCode::Untracked,
        '!' => GitStatusCode::Ignored,
        _ => GitStatusCode::Unmodified,
    }
}

fn workspace_relative(repository: &Repository, repository_path: &str) -> Option<String> {
    let normalized = repository_path.replace('\\', "/");
    if repository.workspace_prefix.is_empty() {
        return Some(normalized);
    }
    normalized
        .strip_prefix(&format!("{}/", repository.workspace_prefix))
        .map(str::to_string)
        .or_else(|| (normalized == repository.workspace_prefix).then(String::new))
}

fn scoped_paths(
    repository: &Repository,
    relative_paths: &[String],
) -> Result<Vec<OsString>, String> {
    if relative_paths.is_empty() {
        return Ok(vec![OsString::from(
            if repository.workspace_prefix.is_empty() {
                "."
            } else {
                &repository.workspace_prefix
            },
        )]);
    }
    relative_paths
        .iter()
        .map(|path| {
            validate_relative_path(path)?;
            Ok(OsString::from(if repository.workspace_prefix.is_empty() {
                path.clone()
            } else {
                format!(
                    "{}/{}",
                    repository.workspace_prefix,
                    path.replace('\\', "/")
                )
            }))
        })
        .collect()
}

fn validate_relative_path(path: &str) -> Result<(), String> {
    if path.is_empty() || Path::new(path).is_absolute() {
        return Err("Git paths must be non-empty workspace-relative paths".into());
    }
    if Path::new(path)
        .components()
        .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
    {
        return Err("Git path traversal is not allowed".into());
    }
    Ok(())
}

fn repository_has_head(repository: &Repository) -> bool {
    run(
        &repository.root,
        [
            OsStr::new("rev-parse"),
            OsStr::new("--verify"),
            OsStr::new("HEAD"),
        ],
    )
    .map(|output| output.status.success())
    .unwrap_or(false)
}

fn is_untracked(repository: &Repository, path: &OsStr) -> Result<bool, String> {
    let output = run(
        &repository.root,
        [
            OsStr::new("ls-files"),
            OsStr::new("--others"),
            OsStr::new("--exclude-standard"),
            OsStr::new("--"),
            path,
        ],
    )?;
    if !output.status.success() {
        return Err(command_error("Could not inspect untracked file", &output));
    }
    Ok(!output.stdout.is_empty())
}

fn render_untracked_diff(path: &str, text: &str) -> String {
    let lines = text.lines().count();
    let mut diff = format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{lines} @@\n"
    );
    for line in text.lines() {
        diff.push('+');
        diff.push_str(line);
        diff.push('\n');
    }
    diff
}

fn read_git_blob(repository: &Repository, object: &str) -> Result<Option<String>, String> {
    let exists = run(
        &repository.root,
        [OsStr::new("cat-file"), OsStr::new("-e"), OsStr::new(object)],
    )?;
    if !exists.status.success() {
        return Ok(None);
    }
    let output = run(
        &repository.root,
        [
            OsStr::new("show"),
            OsStr::new("--no-textconv"),
            OsStr::new(object),
        ],
    )?;
    if !output.status.success() {
        return Err(command_error("Could not read Git file content", &output));
    }
    decode_comparison_text(&output.stdout).map(Some)
}

fn read_workspace_text(
    workspace_root: &Path,
    relative_path: &str,
) -> Result<Option<String>, String> {
    validate_relative_path(relative_path)?;
    let candidate = workspace_root.join(relative_path);
    if !candidate.exists() {
        return Ok(None);
    }
    let canonical = candidate
        .canonicalize()
        .map_err(|error| format!("Could not access comparison file: {error}"))?;
    let root = workspace_root
        .canonicalize()
        .map_err(|error| format!("Could not access workspace root: {error}"))?;
    if !canonical.starts_with(&root) {
        return Err("Comparison path escapes the workspace root".into());
    }
    if !canonical.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(&canonical)
        .map_err(|error| format!("Could not read {}: {error}", canonical.display()))?;
    decode_comparison_text(&bytes).map(Some)
}

fn decode_comparison_text(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() as u64 > crate::documents::MAX_DOCUMENT_BYTES {
        return Err("Git comparison file exceeds the 16 MiB text limit".into());
    }
    if crate::documents::looks_binary(bytes) {
        return Err("Binary files cannot be shown in the text diff editor".into());
    }
    Ok(crate::documents::decode(bytes).text)
}

fn operation_result(message: &str, relative_paths: &[String]) -> GitOperationResult {
    GitOperationResult {
        message: message.into(),
        changed_paths: relative_paths.to_vec(),
    }
}

fn run<I, S>(working_directory: &Path, args: I) -> Result<Output, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    Command::new("git")
        .args(args)
        .current_dir(working_directory)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "Never")
        .output()
        .map_err(|error| format!("Could not start Git: {error}"))
}

fn run_checked<I, S>(working_directory: &Path, args: I) -> Result<Output, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let output = run(working_directory, args)?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(command_error("Git command failed", &output))
    }
}

fn command_error(context: &str, output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if !stderr.is_empty() { stderr } else { stdout };
    if detail.is_empty() {
        format!("{context} (exit code {:?})", output.status.code())
    } else {
        format!("{context}: {detail}")
    }
}

fn slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn repository_id(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    let key = path.to_string_lossy();
    if cfg!(windows) {
        key.to_lowercase().hash(&mut hasher);
    } else {
        key.hash(&mut hasher);
    }
    format!("repository-{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::{GitCliProvider, GitProvider};
    use crate::models::GitStatusCode;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "easy-mark-git-{label}-{}-{nonce}",
            std::process::id()
        ))
    }

    fn git(path: &std::path::Path, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn repository(label: &str) -> PathBuf {
        let path = fixture(label);
        fs::create_dir_all(&path).unwrap();
        git(&path, &["init", "-b", "main"]);
        git(&path, &["config", "user.name", "Easy Mark Tests"]);
        git(&path, &["config", "user.email", "tests@example.invalid"]);
        path
    }

    #[test]
    fn reports_not_a_repository_without_error() {
        let path = fixture("plain");
        fs::create_dir_all(&path).unwrap();
        let response = GitCliProvider.status("root-test", &path);
        assert!(response.git_available);
        assert!(response.repository.is_none());
        assert!(response.error.is_none());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn discovers_parent_repository_and_maps_status_to_workspace_paths() {
        let repo = repository("nested");
        let workspace = repo.join("docs");
        fs::create_dir_all(&workspace).unwrap();
        fs::write(workspace.join("note.md"), "one\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "initial"]);
        fs::write(workspace.join("note.md"), "two\n").unwrap();
        fs::write(workspace.join("new.md"), "new\n").unwrap();
        fs::write(workspace.join("space name.md"), "space\n").unwrap();

        let response = GitCliProvider.status("root-test", &workspace);
        let status = response.repository.unwrap();
        assert_eq!(status.files.len(), 3);
        assert!(status.files.iter().any(|file| {
            file.relative_path == "note.md"
                && matches!(file.worktree_status, GitStatusCode::Modified)
        }));
        assert!(status.files.iter().any(|file| {
            file.relative_path == "new.md"
                && matches!(file.worktree_status, GitStatusCode::Untracked)
        }));
        assert!(status
            .files
            .iter()
            .any(|file| file.relative_path == "space name.md"));
        fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn stages_unstages_and_commits_in_a_temporary_repository() {
        let repo = repository("mutations");
        fs::write(repo.join("note.md"), "first\n").unwrap();
        let provider = GitCliProvider;
        provider
            .stage("root-test", &repo, &["note.md".into()])
            .unwrap();
        let staged = provider.status("root-test", &repo).repository.unwrap();
        assert!(matches!(staged.files[0].index_status, GitStatusCode::Added));
        provider
            .unstage("root-test", &repo, &["note.md".into()])
            .unwrap();
        let unstaged = provider.status("root-test", &repo).repository.unwrap();
        assert!(matches!(
            unstaged.files[0].worktree_status,
            GitStatusCode::Untracked
        ));
        provider
            .stage("root-test", &repo, &["note.md".into()])
            .unwrap();
        provider
            .commit("root-test", &repo, "initial", false)
            .unwrap();
        let clean = provider.status("root-test", &repo).repository.unwrap();
        assert!(clean.files.is_empty());
        fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn validates_commit_and_path_inputs() {
        let repo = repository("validation");
        let provider = GitCliProvider;
        assert!(provider.commit("root-test", &repo, "   ", false).is_err());
        assert!(provider
            .stage("root-test", &repo, &["../escape".into()])
            .is_err());
        fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn branch_switch_requires_a_clean_repository() {
        let repo = repository("branches");
        fs::write(repo.join("note.md"), "initial\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "initial"]);
        let provider = GitCliProvider;
        provider
            .checkout_branch("root-test", &repo, "feature/docs", true)
            .unwrap();
        fs::write(repo.join("note.md"), "dirty\n").unwrap();
        assert!(provider
            .checkout_branch("root-test", &repo, "main", false)
            .is_err());
        fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn returns_head_index_and_worktree_versions() {
        let repo = repository("versions");
        fs::write(repo.join("note.md"), "head\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "initial"]);
        fs::write(repo.join("note.md"), "index\n").unwrap();
        git(&repo, &["add", "note.md"]);
        fs::write(repo.join("note.md"), "worktree\n").unwrap();

        let versions = GitCliProvider
            .file_versions("root-test", &repo, "note.md", None)
            .unwrap();
        assert_eq!(versions.head.as_deref(), Some("head\n"));
        assert_eq!(versions.index.as_deref(), Some("index\n"));
        assert_eq!(versions.worktree.as_deref(), Some("worktree\n"));
        fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn untracked_file_has_no_head_or_index_version() {
        let repo = repository("untracked-version");
        fs::write(repo.join("new.md"), "new\n").unwrap();
        let versions = GitCliProvider
            .file_versions("root-test", &repo, "new.md", None)
            .unwrap();
        assert!(versions.head.is_none());
        assert!(versions.index.is_none());
        assert_eq!(versions.worktree.as_deref(), Some("new\n"));
        fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn fetches_pulls_and_pushes_against_a_local_remote() {
        let repo = repository("remote-primary");
        let remote = fixture("remote-bare");
        fs::create_dir_all(&remote).unwrap();
        git(&remote, &["init", "--bare"]);
        fs::write(repo.join("note.md"), "initial\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "initial"]);
        git(
            &repo,
            &["remote", "add", "origin", &remote.display().to_string()],
        );

        let provider = GitCliProvider;
        provider.push("root-test", &repo).unwrap();
        git(&remote, &["symbolic-ref", "HEAD", "refs/heads/main"]);

        let peer = fixture("remote-peer");
        let clone_output = Command::new("git")
            .args([
                "clone",
                &remote.display().to_string(),
                &peer.display().to_string(),
            ])
            .output()
            .unwrap();
        assert!(clone_output.status.success());
        git(&peer, &["config", "user.name", "Easy Mark Tests"]);
        git(&peer, &["config", "user.email", "tests@example.invalid"]);
        fs::write(peer.join("note.md"), "remote update\n").unwrap();
        git(&peer, &["add", "."]);
        git(&peer, &["commit", "-m", "remote update"]);
        git(&peer, &["push"]);

        provider.fetch("root-test", &repo).unwrap();
        provider.pull("root-test", &repo).unwrap();
        assert_eq!(
            fs::read_to_string(repo.join("note.md"))
                .unwrap()
                .replace("\r\n", "\n"),
            "remote update\n"
        );

        fs::write(repo.join("local.md"), "local\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "local update"]);
        provider.push("root-test", &repo).unwrap();

        fs::remove_dir_all(repo).unwrap();
        fs::remove_dir_all(peer).unwrap();
        fs::remove_dir_all(remote).unwrap();
    }
}
