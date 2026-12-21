//! Local configuration never contacts a remote. Every network operation
//! requires a reviewed destination or an explicitly granted backup target.
use super::*;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const CHECK_TIMEOUT: Duration = Duration::from_secs(60);
const CANCELLED: &str = "Destination check cancelled. No snapshots were sent.";
const TIMED_OUT: &str =
    "Destination check timed out. Check the connection and any pending Git sign-in, then retry.";
const INVALID_ADDRESS: &str = "Use a repository URL without credentials, query parameters or fragments. Sign in through system Git or an SSH key.";
const CHANGED: &str = "The project, branch, snapshot or destination changed. Refresh Snapshots and review the destination again.";

fn validate_name(name: &str) -> Result<(), CoreError> {
    if name.is_empty()
        || name.starts_with('-')
        || name == "."
        || name == ".."
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(CoreError::Validation(
            "Use a remote name such as origin or backup.".into(),
        ));
    }
    Ok(())
}

fn valid_address(value: &str) -> bool {
    if value.is_empty() || value.chars().any(char::is_control) {
        return false;
    }
    if Path::new(value).is_absolute() {
        return true;
    }
    if value.contains(['?', '#', '\\']) {
        return false;
    }
    if let Some(scp) = value.strip_prefix("git@") {
        return scp.split_once(':').is_some_and(|(host, path)| {
            !host.is_empty() && !host.contains(['@', '/', ' ']) && !path.is_empty()
        });
    }
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    let Ok(url) = url::Url::parse(value) else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    if url.password().is_some() || authority.contains(char::is_whitespace) {
        return false;
    }
    match scheme {
        "file" => rest.starts_with('/') && url.to_file_path().is_ok(),
        "https" | "http" | "git" | "ssh" => {
            url.host_str().is_some()
                && !authority.is_empty()
                && (!authority.contains('@')
                    || (scheme == "ssh" && authority.matches('@').count() == 1))
                && !url.path().trim_matches('/').is_empty()
        }
        _ => false,
    }
}

// Git servers and helpers can echo URLs, account names and tokens. Never
// forward their raw stderr across the command boundary.
const OFFLINE: &str = "Git could not complete the request. Check the repository address, connection and access, then check the destination before retrying.";

pub(super) fn retryable(error: &CoreError) -> bool {
    matches!(error, CoreError::Git(message) if matches!(message.as_str(), OFFLINE | TIMED_OUT | git_backup::UNCONFIRMED))
}

fn transfer_error(stderr: &[u8]) -> CoreError {
    let detail = String::from_utf8_lossy(stderr).to_lowercase();
    let message = if detail.contains("cancel") {
        "Git sign-in was cancelled. Retry when you’re ready to sign in."
    } else if detail.contains("host key verification failed") {
        "SSH could not verify the host. Verify the repository host key in system Git before retrying."
    } else if detail.contains("certificate") {
        "Git could not verify the server certificate. Check the repository address and system trust settings."
    } else if detail.contains("quota")
        || detail.contains("too large")
        || detail.contains("size limit")
        || detail.contains("no space left")
        || detail.contains("413")
    {
        "The destination reported a storage or file size limit. Resolve it before retrying."
    } else if detail.contains("authentication")
        || detail.contains("permission denied")
        || detail.contains("username")
        || detail.contains("password")
        || detail.contains("credential")
        || detail.contains("publickey")
        || detail.contains("403")
        || detail.contains("401")
    {
        "Git could not authenticate. Check repository access and sign in through your system Git credential manager or SSH agent."
    } else if detail.contains("non-fast-forward")
        || detail.contains("fetch first")
        || detail.contains("stale info")
    {
        "The destination has different history. Review the remote branch before trying again."
    } else if detail.contains("rejected") {
        "The server rejected this push. Check branch permissions and repository limits."
    } else {
        OFFLINE
    };
    CoreError::Git(message.into())
}

// Keep only the requested tip. A large remote can advertise many other
// references. Drain both pipes while Git and its transport helpers run.
pub(super) enum AdvertisedBranch {
    Empty,
    Absent,
    Tip(String),
}

fn stop_git(child: &mut Child) {
    #[cfg(unix)]
    {
        use rustix::process::{kill_process_group, Pid, Signal};
        let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .output();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_advertisement(
    command: Command,
    branch: &str,
    cancelled: &AtomicBool,
    timeout: Duration,
) -> Result<AdvertisedBranch, CoreError> {
    let wanted = format!("refs/heads/{branch}");
    run_monitored_git(
        command,
        cancelled,
        timeout,
        CANCELLED,
        TIMED_OUT,
        move |stdout| {
            let mut result = AdvertisedBranch::Empty;
            for line in BufReader::new(stdout).split(b'\n') {
                let line = line?;
                if matches!(result, AdvertisedBranch::Empty) {
                    result = AdvertisedBranch::Absent;
                }
                if let Some((hash, name)) = String::from_utf8_lossy(&line).split_once('\t') {
                    if name == wanted {
                        result = AdvertisedBranch::Tip(hash.to_owned());
                    }
                }
            }
            Ok(result)
        },
    )
}

pub(super) fn run_monitored_git<T: Send + 'static>(
    mut command: Command,
    cancelled: &AtomicBool,
    timeout: Duration,
    cancel_message: &str,
    timeout_message: &str,
    read: impl FnOnce(std::process::ChildStdout) -> std::io::Result<T> + Send + 'static,
) -> Result<T, CoreError> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(CoreError::Git(cancel_message.into()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let response = std::thread::spawn(move || read(stdout));
    let errors = std::thread::spawn(move || -> std::io::Result<Vec<u8>> {
        let mut input = stderr;
        let mut bytes = Vec::new();
        input.by_ref().take(65536).read_to_end(&mut bytes)?;
        std::io::copy(&mut input, &mut std::io::sink())?;
        Ok(bytes)
    });
    let started = Instant::now();
    loop {
        let stopped = cancelled.load(Ordering::Relaxed);
        if stopped || started.elapsed() >= timeout {
            stop_git(&mut child);
            return Err(CoreError::Git(
                if stopped {
                    cancel_message
                } else {
                    timeout_message
                }
                .into(),
            ));
        }
        // Do not reap Git until the helpers close their inherited pipes.
        // This keeps the process group ID reserved while cancellation is possible.
        if response.is_finished() && errors.is_finished() {
            if let Some(status) = child.try_wait()? {
                let failed =
                    |_| CoreError::Git("Could not read the Git response. Retry the check.".into());
                let detail = errors.join().map_err(failed)??;
                if !status.success() {
                    return Err(transfer_error(&detail));
                }
                return Ok(response.join().map_err(failed)??);
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

impl ProjectStore {
    fn require_snapshot_repository(&self) -> Result<(), CoreError> {
        if !self.git_repository_is_project_root_cached(false)? {
            return Err(CoreError::Git(
                "The project has no snapshot repository.".into(),
            ));
        }
        Ok(())
    }

    fn git_remote(&self, name: &str) -> Result<GitRemote, CoreError> {
        let mut remote = GitRemote {
            name: name.into(),
            fetch_url: String::new(),
            push_url: String::new(),
            separate_push_url: false,
            blocked_reason: None,
        };
        if validate_name(name).is_err() {
            remote.blocked_reason =
                Some("Rename this remote in Git before using it in Daena.".into());
            return Ok(remote);
        }
        // Git expands insteadOf/pushInsteadOf here. Never split URLs on spaces
        // or silently choose one of several push destinations.
        let read = |args: &[&str]| -> Result<String, CoreError> {
            let output = self.run_git(args)?;
            let value = std::str::from_utf8(&output.stdout).unwrap_or_default();
            let url = value.strip_suffix('\n').unwrap_or(value);
            if !output.status.success() || url.contains('\n') {
                return Err(CoreError::Git(
                    "Configure one fetch URL and one push URL for this remote in Git.".into(),
                ));
            }
            if !valid_address(url) {
                return Err(CoreError::Validation(INVALID_ADDRESS.into()));
            }
            Ok(url.to_owned())
        };
        remote.separate_push_url = self
            .run_git(&["config", "--get", &format!("remote.{name}.pushurl")])?
            .status
            .success();
        for (push, args) in [
            (false, &["remote", "get-url", "--all", "--", name][..]),
            (
                true,
                &["remote", "get-url", "--push", "--all", "--", name][..],
            ),
        ] {
            match read(args) {
                Ok(url) if push => remote.push_url = url,
                Ok(url) => remote.fetch_url = url,
                Err(error) => remote.blocked_reason = Some(error.to_string()),
            }
        }
        Ok(remote)
    }

    pub fn git_remote_list(&self) -> Result<Vec<GitRemote>, CoreError> {
        if !self.git_repository_is_project_root_cached(false)? {
            return Ok(Vec::new());
        }
        let output = self.run_git(&["remote"])?;
        if !output.status.success() {
            return Err(CoreError::Git(
                "Could not list Git destinations. Check the repository configuration.".into(),
            ));
        }
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|name| self.git_remote(name))
            .collect()
    }

    fn set_destination(
        &self,
        action: &str,
        name: &str,
        url: &str,
    ) -> Result<Vec<GitRemote>, CoreError> {
        self.require_snapshot_repository()?;
        let name = name.trim();
        let url = url.trim();
        validate_name(name)?;
        if !valid_address(url) {
            return Err(CoreError::Validation(INVALID_ADDRESS.into()));
        }
        let output = self.run_git(&["remote", action, "--", name, url])?;
        if !output.status.success() {
            return Err(CoreError::Git("Could not save this destination. Check the remote name and local Git configuration.".into()));
        }
        self.git_remote_list()
    }

    pub fn git_remote_add(&self, name: &str, url: &str) -> Result<Vec<GitRemote>, CoreError> {
        self.set_destination("add", name, url)
    }

    pub fn git_remote_set_url(&self, name: &str, url: &str) -> Result<Vec<GitRemote>, CoreError> {
        self.set_destination("set-url", name, url)
    }

    pub fn git_remote_remove(&self, name: &str) -> Result<Vec<GitRemote>, CoreError> {
        self.require_snapshot_repository()?;
        validate_name(name)?;
        let output = self.run_git(&["remote", "remove", "--", name])?;
        if !output.status.success() {
            return Err(CoreError::Git(
                "Could not remove this destination. Refresh the remote list.".into(),
            ));
        }
        self.git_remote_list()
    }

    pub(super) fn verify_destination(
        &self,
        reviewed: &GitDestination,
        recovery: bool,
    ) -> Result<(), CoreError> {
        self.require_snapshot_repository()?;
        let branch = self.run_git(&["branch", "--show-current"])?;
        if self.project_root()? != Path::new(&reviewed.project_root)
            || !branch.status.success()
            || reviewed.branch.is_empty()
            || String::from_utf8_lossy(&branch.stdout).trim() != reviewed.branch
            || self.git_rev_parse("HEAD")? != reviewed.head
            || reviewed.remote.blocked_reason.is_some()
            || self.git_remote(&reviewed.remote.name)? != reviewed.remote
            || recovery != reviewed.recovery.is_some()
        {
            return Err(CoreError::Conflict(CHANGED.into()));
        }
        if let Some(upstream) = &reviewed.recovery {
            if upstream.remote != reviewed.remote.name
                || self.git_upstream()?.as_ref() != Some(upstream)
            {
                return Err(CoreError::Conflict(CHANGED.into()));
            }
        }
        Ok(())
    }

    pub(super) fn transfer_command(&self, args: &[&str]) -> Result<Command, CoreError> {
        let mut command = git_command(args);
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .current_dir(self.project_root()?);
        Ok(command)
    }

    pub(super) fn git_transfer(&self, args: &[&str]) -> Result<(), CoreError> {
        let output = self.transfer_command(args)?.output()?;
        if !output.status.success() {
            return Err(transfer_error(&output.stderr));
        }
        Ok(())
    }

    pub fn git_check_destination(
        &self,
        destination: &GitDestination,
    ) -> Result<GitDestinationState, CoreError> {
        self.git_check_destination_cancellable(destination, &AtomicBool::new(false))
    }

    pub fn git_check_destination_cancellable(
        &self,
        destination: &GitDestination,
        cancelled: &AtomicBool,
    ) -> Result<GitDestinationState, CoreError> {
        let advertised = self.advertised_branch(destination, cancelled)?;
        self.classify_branch(destination, &advertised)
    }

    pub(super) fn advertised_branch(
        &self,
        destination: &GitDestination,
        cancelled: &AtomicBool,
    ) -> Result<AdvertisedBranch, CoreError> {
        self.verify_destination(destination, false)?;
        let url = &destination.remote.push_url;
        // ls-remote normally contacts the fetch side. Use the actual push
        // address and refuse a second rewrite of the already resolved URL.
        let resolved = self.run_git(&["ls-remote", "--get-url", "--", url])?;
        if !resolved.status.success() || String::from_utf8_lossy(&resolved.stdout).trim_end() != url
        {
            return Err(CoreError::Conflict(CHANGED.into()));
        }
        let command = self.transfer_command(&["ls-remote", "--refs", "--", url])?;
        let advertised =
            read_advertisement(command, &destination.branch, cancelled, CHECK_TIMEOUT)?;
        self.verify_destination(destination, false)?;
        if cancelled.load(Ordering::Relaxed) {
            return Err(CoreError::Git(CANCELLED.into()));
        }
        Ok(advertised)
    }

    pub(super) fn classify_branch(
        &self,
        destination: &GitDestination,
        advertised: &AdvertisedBranch,
    ) -> Result<GitDestinationState, CoreError> {
        let tip = match advertised {
            AdvertisedBranch::Empty => return Ok(GitDestinationState::Empty),
            AdvertisedBranch::Absent => return Ok(GitDestinationState::NewBranch),
            AdvertisedBranch::Tip(hash) => hash.as_str(),
        };
        git_snapshot::full_oid(tip)?;
        if let Some(head) = destination.head.as_deref() {
            if head == tip {
                return Ok(GitDestinationState::SameTip);
            }
            if self
                .run_git(&[
                    "--no-replace-objects",
                    "merge-base",
                    "--is-ancestor",
                    tip,
                    head,
                ])?
                .status
                .success()
            {
                return Ok(GitDestinationState::BehindLocal);
            }
        }
        Ok(GitDestinationState::DifferentHistory)
    }

    pub fn git_push(
        &self,
        destination: &GitDestination,
        force_with_lease: bool,
    ) -> Result<GitStatus, CoreError> {
        self.verify_destination(destination, force_with_lease)?;
        if destination.head.is_none() {
            return Err(CoreError::Git("Create a snapshot before pushing.".into()));
        }
        let remote = &destination.remote.name;
        let mut args = vec!["push", "--no-follow-tags", "--recurse-submodules=no"];
        let lease;
        let branch = if let Some(upstream) = &destination.recovery {
            let expected = upstream
                .remote_hash
                .as_deref()
                .ok_or_else(|| CoreError::Conflict(CHANGED.into()))?;
            lease = format!(
                "--force-with-lease=refs/heads/{}:{expected}",
                upstream.branch
            );
            args.push(&lease);
            &upstream.branch
        } else {
            if self.git_upstream()?.is_none() {
                args.push("--set-upstream");
            }
            &destination.branch
        };
        let refspec = format!("refs/heads/{}:refs/heads/{branch}", destination.branch);
        args.extend(["--", remote, &refspec]);
        self.git_transfer(&args)?;
        self.git_status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn git_remote_slow_check_stops_on_timeout_or_cancellation() {
        for cancel in [false, true] {
            let flag = AtomicBool::new(false);
            let mut command = Command::new("sh");
            // The helper holds both pipes open just as an SSH transport does.
            command.args(["-c", "sleep 15 & wait"]);
            let start = Instant::now();
            let failure = std::thread::scope(|scope| {
                let timeout = if cancel {
                    scope.spawn(|| {
                        std::thread::sleep(Duration::from_millis(100));
                        flag.store(true, Ordering::Relaxed);
                    });
                    CHECK_TIMEOUT
                } else {
                    Duration::from_millis(120)
                };
                read_advertisement(command, "main", &flag, timeout)
                    .err()
                    .unwrap()
            });
            assert_eq!(
                failure.to_string(),
                if cancel { CANCELLED } else { TIMED_OUT }
            );
            assert!(start.elapsed() < Duration::from_secs(5));
        }
    }

    #[test]
    fn git_remote_cancelled_before_dispatch_never_starts_git() {
        let flag = AtomicBool::new(true);
        let failure = read_advertisement(
            Command::new("missing-git-command"),
            "main",
            &flag,
            CHECK_TIMEOUT,
        )
        .err()
        .unwrap();
        assert_eq!(failure.to_string(), CANCELLED);
    }

    #[test]
    fn git_remote_login_errors_are_actionable_without_echoing_server_text() {
        let cancelled =
            transfer_error(b"cancelled by user at https://private-secret@host/").to_string();
        assert!(cancelled.contains("cancelled"));
        assert!(!cancelled.contains("private-secret"));
        let denied =
            transfer_error(b"Authentication failed for https://private-secret@host/").to_string();
        assert!(denied.contains("SSH agent"));
        assert!(!denied.contains("private-secret"));
    }
}
