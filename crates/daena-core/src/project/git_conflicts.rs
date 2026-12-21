//! Explicit file choices for merges started in Git. The live project is
//! changed only through the separate, validated checkpoint review.
use super::*;
use crate::storage::normalized_project_path;
use std::fs;
use std::io::{Read, Write};

#[derive(Serialize)]
pub struct GitConflictReview {
    pub token: String,
    pub current: String,
    pub incoming: String,
    pub working: String,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum GitConflictChoice {
    Current,
    Incoming,
    Working,
}

fn unsupported() -> CoreError {
    CoreError::Git("Resolve this file in Git, then refresh. Daena compares regular project text files up to 512 KiB with both versions present during a merge.".into())
}

fn text(bytes: Vec<u8>) -> Result<String, CoreError> {
    if bytes.len() > GIT_SHOW_FILE_MAX_BYTES || bytes.contains(&0) {
        return Err(unsupported());
    }
    String::from_utf8(bytes).map_err(|_| unsupported())
}

fn stale() -> CoreError {
    CoreError::Conflict("The merge or file changed. Refresh and review it again.".into())
}

impl ProjectStore {
    fn git_bytes(&self, args: &[&str]) -> Result<Vec<u8>, CoreError> {
        let output = self.run_git(args)?;
        if !output.status.success() {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&output.stderr).trim().into(),
            ));
        }
        Ok(output.stdout)
    }

    pub(super) fn git_merge_token(&self) -> Result<Option<String>, CoreError> {
        let incoming = self.run_git(&["rev-parse", "--verify", "--quiet", "MERGE_HEAD"])?;
        if incoming.status.code() == Some(1) {
            return Ok(None);
        }
        if !incoming.status.success() {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&incoming.stderr).trim().into(),
            ));
        }
        let head = self.git_rev_parse("HEAD")?.ok_or_else(stale)?;
        let index = self.git_bytes(&["ls-files", "--stage", "-z"])?;
        Ok(Some(digest_bytes(&serde_json::to_vec(&(
            &self.database_epoch,
            head,
            incoming.stdout,
            digest_bytes(&index),
        ))?)))
    }

    fn conflict_blob(&self, oid: &str) -> Result<String, CoreError> {
        let size = self.git_bytes(&["cat-file", "-s", oid])?;
        if String::from_utf8_lossy(&size)
            .trim()
            .parse::<usize>()
            .map_err(|_| unsupported())?
            > GIT_SHOW_FILE_MAX_BYTES
        {
            return Err(unsupported());
        }
        text(self.git_bytes(&["cat-file", "blob", oid])?)
    }

    pub fn git_review_conflict(&self, path: &str) -> Result<GitConflictReview, CoreError> {
        if !Self::is_canonical_git_path(path)
            || path.starts_with("assets/")
            || !self.git_repository_is_project_root_cached(false)?
        {
            return Err(unsupported());
        }
        let root = self.project_root()?;
        let file = normalized_project_path(root, path)?;
        let merge = self.git_merge_token()?.ok_or_else(unsupported)?;
        let stages =
            self.git_bytes(&["--literal-pathspecs", "ls-files", "-u", "-z", "--", path])?;
        let mut sides = BTreeMap::new();
        for entry in std::str::from_utf8(&stages)
            .map_err(|_| unsupported())?
            .split_terminator('\0')
        {
            let (header, name) = entry.split_once('\t').ok_or_else(unsupported)?;
            let mut fields = header.split_whitespace();
            if name != path || fields.next() != Some("100644") {
                return Err(unsupported());
            }
            let oid = fields.next().ok_or_else(unsupported)?;
            sides.insert(fields.next().ok_or_else(unsupported)?, oid);
        }
        if !file.is_file() {
            return Err(unsupported());
        }
        let current = self.conflict_blob(sides.get("2").ok_or_else(unsupported)?)?;
        let incoming = self.conflict_blob(sides.get("3").ok_or_else(unsupported)?)?;
        let mut bytes = Vec::new();
        fs::File::open(file)?
            .take(GIT_SHOW_FILE_MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        let working = text(bytes)?;
        let token = digest_bytes(&serde_json::to_vec(&(merge, path, &working))?);
        Ok(GitConflictReview {
            token,
            current,
            incoming,
            working,
        })
    }

    pub fn git_resolve_conflict(
        &mut self,
        path: &str,
        token: &str,
        choice: GitConflictChoice,
    ) -> Result<(), CoreError> {
        self.with_export_paused(|store| {
            let review = store.git_review_conflict(path)?;
            if token != review.token {
                return Err(stale());
            }
            let chosen = match choice {
                GitConflictChoice::Current => &review.current,
                GitConflictChoice::Incoming => &review.incoming,
                GitConflictChoice::Working => &review.working,
            };
            // A row of equals signs alone can be a Markdown heading underline.
            if chosen.lines().any(|line| {
                ["<<<<<<<", ">>>>>>>", "|||||||"]
                    .iter()
                    .any(|marker| line.starts_with(marker))
            }) {
                return Err(CoreError::Conflict(
                    "Remove conflict markers before staging this file.".into(),
                ));
            }
            if path.ends_with(".json") {
                serde_json::from_str::<serde_json::Value>(chosen)?;
            }
            let root = store.project_root()?;
            let file = normalized_project_path(root, path)?;
            let archive =
                normalized_project_path(root, &format!(".daena/conflicts/git-{}", Uuid::new_v4()))?;
            fs::create_dir(&archive)?;
            for (name, contents) in [
                ("current", review.current.as_str()),
                ("incoming", review.incoming.as_str()),
                ("working", review.working.as_str()),
                ("path", path),
            ] {
                let mut copy = fs::File::create_new(archive.join(name))?;
                copy.write_all(contents.as_bytes())?;
                copy.sync_all()?;
            }
            crate::sync::sync_directory(&archive)?;
            crate::sync::sync_directory(archive.parent().unwrap())?;
            if store.git_review_conflict(path)?.token != token {
                return Err(stale());
            }
            if chosen != &review.working {
                let staged = archive.join("resolution");
                fs::write(&staged, chosen)?;
                crate::sync::replace_staged_file(&staged, &file)?;
                crate::sync::sync_directory(file.parent().unwrap())?;
            }
            // On a Git error the reviewed copies remain available and the
            // worktree contains the choice. Never reset the rest of the index.
            store.git_bytes(&["--literal-pathspecs", "add", "--", path])?;
            Ok(())
        })
    }

    pub fn git_finish_merge(&self, token: &str, message: &str) -> Result<GitStatus, CoreError> {
        if message.trim().is_empty() {
            return Err(CoreError::Validation("Enter a merge message.".into()));
        }
        let preview = self.git_preflight()?;
        if preview.merge_token.as_deref() != Some(token) || !preview.diagnostics.is_empty() {
            return Err(stale());
        }
        self.commit_index(message.trim())
    }
}
