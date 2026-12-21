//! A one-shot backup is confirmed only when the reviewed push endpoint
//! advertises the same immutable snapshot that passed local validation.
use super::*;
use git_destination::AdvertisedBranch;
use std::io::{self, BufRead, BufReader};
use std::sync::atomic::Ordering;

pub(super) const UNCONFIRMED: &str = "Backup unconfirmed. Your local snapshot is safe. Retry Back up now to check the destination before sending anything again.";
pub(super) const INCOMPLETE: &str = "The latest snapshot is incomplete. Review it in History and create a complete follow-up snapshot before backing up.";
const HISTORY: &str = "History contains files outside the portable project format. Review earlier commits in Git before backing up. Deleting a file in a later snapshot leaves the original in history.";

fn portable_path(path: &str) -> bool {
    if !ProjectStore::is_canonical_git_path(path)
        || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
    {
        return false;
    }
    if matches!(path, "project.json" | ".gitignore") {
        return true;
    }
    let parts = path.split('/').collect::<Vec<_>>();
    if parts
        .iter()
        .any(|part| part.is_empty() || part.starts_with('.'))
    {
        return false;
    }
    match parts.as_slice() {
        ["entities", id, "entity.json" | "document.md" | "relationships.json" | "assets.json"] => {
            Uuid::parse_str(id).is_ok()
        }
        ["entities", id, "fields", file] => Uuid::parse_str(id).is_ok() && file.ends_with(".json"),
        ["plugins", file] => file.ends_with(".json"),
        ["assets", "images" | "videos" | "maps" | "files", ..] => parts.len() >= 3,
        _ => false,
    }
}

// Parse NUL-delimited raw diffs, including deletions and both sides of merges.
// Keep draining the pipe after a rejection, without retaining the history.
fn portable_history(stdout: std::process::ChildStdout) -> io::Result<bool> {
    let mut entries = BufReader::new(stdout).split(0);
    let mut valid = true;
    while let Some(header) = entries.next() {
        let header = header?;
        let Some(path) = entries.next() else {
            return Ok(false);
        };
        let path = path?;
        valid &= (header.starts_with(b":000000 100644 ")
            || header.starts_with(b":100644 100644 ")
            || header.starts_with(b":100644 000000 "))
            && std::str::from_utf8(&path).is_ok_and(portable_path);
    }
    Ok(valid)
}

impl ProjectStore {
    fn check_backup_history(&self, head: &str, job: &SnapshotRead<'_>) -> Result<(), CoreError> {
        let shallow = self.run_git(&["rev-parse", "--is-shallow-repository"])?;
        if !shallow.status.success() || shallow.stdout != b"false\n" {
            return Err(CoreError::Git("Backup needs the complete local history. Finish downloading the repository in Git first.".into()));
        }
        // Stream object IDs only. Git prefixes omitted blobs with '~'.
        // Check even deleted versions before copying assets to scratch space.
        let sizes = self.transfer_command(&[
            "--no-replace-objects",
            "rev-list",
            "--objects",
            "--no-object-names",
            "--filter=blob:limit=104857601",
            "--filter-print-omitted",
            head,
            "--",
        ])?;
        if git_destination::run_monitored_git(
            sizes,
            job.cancelled,
            Duration::from_secs(120),
            "Backup cancelled before upload.",
            "Checking file sizes timed out. No snapshots were sent.",
            |stdout| {
                let mut large = false;
                for line in BufReader::new(stdout).split(b'\n') {
                    large |= line?.first() == Some(&b'~');
                }
                Ok(large)
            },
        )? {
            return Err(CoreError::Git("A file in this history exceeds the 100 MiB backup limit. Review earlier versions in Git before retrying.".into()));
        }
        let command = self.transfer_command(&[
            "--no-replace-objects",
            "log",
            "--format=",
            "--no-color",
            "--no-notes",
            "--no-show-signature",
            "--raw",
            "--root",
            "-m",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=none",
            "-z",
            head,
            "--",
        ])?;
        if !git_destination::run_monitored_git(
            command,
            job.cancelled,
            Duration::from_secs(120),
            "Backup cancelled before upload.",
            "Checking local history timed out. No snapshots were sent.",
            portable_history,
        )? {
            return Err(CoreError::Git(HISTORY.into()));
        }
        Ok(())
    }

    pub fn git_backup_now(
        &self,
        destination: &GitDestination,
        job: &SnapshotRead<'_>,
    ) -> Result<String, CoreError> {
        self.backup_with_guard(destination, job, |_| Ok(()))
    }

    pub(super) fn backup_with_guard(
        &self,
        destination: &GitDestination,
        job: &SnapshotRead<'_>,
        guard: impl Fn(Option<&git_destination::AdvertisedBranch>) -> Result<(), CoreError>,
    ) -> Result<String, CoreError> {
        self.verify_destination(destination, false)?;
        let head = destination
            .head
            .as_deref()
            .ok_or_else(|| CoreError::Git("Create a snapshot before backing up.".into()))?;
        git_snapshot::full_oid(head)?;
        self.check_backup_history(head, job)?;
        let issues = self
            .git_inspect_snapshot(Some(head), &[], job)
            .map_err(|error| {
                if matches!(error, CoreError::Git(_)) {
                    CoreError::Git(format!("{INCOMPLETE} {error}"))
                } else {
                    error
                }
            })?;
        if !issues.is_empty() {
            return Err(CoreError::Git(INCOMPLETE.into()));
        }

        // Always reconcile first, including after a lost acknowledgement.
        guard(None)?;
        let advertised = self.advertised_branch(destination, job.cancelled)?;
        guard(Some(&advertised))?;
        match self.classify_branch(destination, &advertised)? {
            GitDestinationState::SameTip => return Ok(head.to_owned()),
            GitDestinationState::Empty | GitDestinationState::BehindLocal => {}
            GitDestinationState::NewBranch | GitDestinationState::DifferentHistory => {
                return Err(CoreError::Conflict("The destination has other history. Review it in Git or choose an empty repository. No snapshots were sent.".into()));
            }
        }
        self.verify_destination(destination, false)?;
        // Pin the source even if an external writer advances the local branch
        // during sign-in. Never set an upstream, force an update or send tags.
        let refspec = format!("{head}:refs/heads/{}", destination.branch);
        let command = self.transfer_command(&[
            "--no-replace-objects",
            "push",
            "--no-follow-tags",
            "--recurse-submodules=no",
            "--",
            &destination.remote.name,
            &refspec,
        ])?;
        let sent = git_destination::run_monitored_git(
            command,
            job.cancelled,
            Duration::from_secs(300),
            UNCONFIRMED,
            UNCONFIRMED,
            |mut stdout| io::copy(&mut stdout, &mut io::sink()),
        );
        if job.cancelled.load(Ordering::Relaxed) {
            return Err(CoreError::Git(UNCONFIRMED.into()));
        }
        guard(None)?;
        // A transport error can arrive after the server published the ref.
        // Only an independent read can turn either outcome into confirmation.
        let verification = self.advertised_branch(destination, job.cancelled);
        match verification {
            Ok(AdvertisedBranch::Tip(hash)) if hash == head => Ok(hash),
            Ok(_) if sent.is_ok() => Err(CoreError::Conflict(
                "Backup unconfirmed. The destination changed after upload. Review its history before retrying.".into()
            )),
            Err(error) if sent.is_ok() && !git_destination::retryable(&error) => {
                Err(CoreError::Git(format!("Backup unconfirmed. {error}")))
            }
            _ => Err(sent.err().unwrap_or_else(|| CoreError::Git(UNCONFIRMED.into()))),
        }
    }
}
