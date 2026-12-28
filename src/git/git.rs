use crate::git::utils::create_signature;
use git2::{
    Cred, Error as GitError, FetchOptions, RemoteCallbacks, Repository, ResetType,
    build::RepoBuilder,
};

use std::path::{Path, PathBuf};

use tracing::{info, warn};

const CONNECT_TIMEOUT_MS: i32 = 30_000;
const SERVER_TIMEOUT_MS: i32 = 60_000;
const MAX_CREDENTIAL_ATTEMPTS: u32 = 3;

/// Bound every git network operation. libgit2 waits forever by default, so an
/// unresponsive remote would stall reconciliation until the pod is restarted.
///
/// Must be called once at startup, before any other git operation.
pub fn configure_timeouts() -> Result<(), GitError> {
    // SAFETY: these mutate libgit2 globals without synchronisation; callers run
    // this at startup, before any thread uses libgit2.
    unsafe {
        git2::opts::set_server_connect_timeout_in_milliseconds(CONNECT_TIMEOUT_MS)?;
        git2::opts::set_server_timeout_in_milliseconds(SERVER_TIMEOUT_MS)
    }
}

pub trait DefaultCallbacks<'a> {
    fn prepare_callbacks(&mut self, ssh_key: String) -> &Self;
}

impl<'a> DefaultCallbacks<'a> for RemoteCallbacks<'a> {
    fn prepare_callbacks(&mut self, ssh_key: String) -> &Self {
        // libgit2 re-invokes this callback with the same rejected key until the
        // server hangs up, which stalls the pass and hides the real error.
        let mut attempts = 0;
        self.credentials(move |_url, username_from_url, _allowed_types| {
            attempts += 1;
            if attempts > MAX_CREDENTIAL_ATTEMPTS {
                return Err(GitError::from_str("SSH key was rejected by the remote"));
            }
            Cred::ssh_key_from_memory(username_from_url.unwrap_or("git"), None, &ssh_key, None)
        });
        self
    }
}

fn fetch_options(ssh_key: &str) -> FetchOptions<'static> {
    let mut callbacks = RemoteCallbacks::new();
    callbacks.prepare_callbacks(ssh_key.to_string());

    let mut options = FetchOptions::new();
    options.remote_callbacks(callbacks);
    options.download_tags(git2::AutotagOption::All);
    options
}

/// Open a cached clone, but only if it still points at `url`. The annotation may
/// have been changed to another repository since the clone was made.
fn open_cached_repo(url: &str, repo_path: &Path) -> Option<Repository> {
    let repo = Repository::open(repo_path).ok()?;
    let same_origin = repo
        .find_remote("origin")
        .is_ok_and(|remote| remote.url_bytes() == url.as_bytes());
    same_origin.then_some(repo)
}

/// Clone `url` (or reuse the cached clone at `repo_path`) and make its working
/// tree an exact copy of `branch` on the remote.
pub fn clone_or_update_repo(
    url: &str,
    repo_path: PathBuf,
    branch: &str,
    ssh_key: &str,
) -> Result<Repository, GitError> {
    info!("Cloning or updating repository from: {}", &url);

    let repo = match open_cached_repo(url, &repo_path) {
        Some(repo) => repo,
        None => {
            if repo_path.exists() {
                warn!(
                    "Discarding unusable or outdated clone: {}",
                    &repo_path.display()
                );
                std::fs::remove_dir_all(&repo_path).map_err(|e| {
                    GitError::from_str(&format!("Failed to remove {}: {e}", repo_path.display()))
                })?;
            }
            RepoBuilder::new()
                .fetch_options(fetch_options(ssh_key))
                .clone(url, &repo_path)?
        }
    };

    sync_to_remote_branch(&repo, branch, ssh_key)?;
    Ok(repo)
}

/// Fetch `branch` and hard-reset to it. Local clones are only a cache, so the
/// remote always wins: this also covers force-pushed branches and clones whose
/// default branch is not the observed one.
fn sync_to_remote_branch(repo: &Repository, branch: &str, ssh_key: &str) -> Result<(), GitError> {
    info!("Fetching {} for: {}", branch, &repo.path().display());

    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    repo.find_remote("origin")?
        .fetch(&[refspec], Some(&mut fetch_options(ssh_key)), None)?;

    let commit = repo
        .find_reference(&format!("refs/remotes/origin/{branch}"))?
        .peel_to_commit()?;
    repo.reset(commit.as_object(), ResetType::Hard, None)
}

#[tracing::instrument(name = "stage_and_push_changes", skip(repo, ssh_key), fields())]
pub fn stage_and_push_changes(
    repo: &Repository,
    commit_message: &str,
    branch: &str,
    ssh_key: &str,
) -> Result<(), GitError> {
    info!(
        "Staging and pushing changes for: {}",
        &repo.path().display()
    );

    // Stage all changes (equivalent to git add .)
    let mut index = repo.index()?;
    if index.has_conflicts() {
        return Err(GitError::from_str("Index has unresolved merge conflicts"));
    }

    index.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)?;
    index.write()?;

    // Create a tree from the index
    let tree_id = index.write_tree()?;
    let tree = repo.find_tree(tree_id)?;

    // Get the current head commit
    let parent_commit = repo.head()?.peel_to_commit()?;

    // If the staged tree is identical to HEAD's tree, there's nothing to commit.
    // Skip rather than producing an empty commit that pollutes the manifests repo.
    if tree.id() == parent_commit.tree_id() {
        info!(
            "No changes detected against HEAD ({}); skipping commit and push",
            parent_commit.id()
        );
        return Ok(());
    }

    info!("Parent commit: {}", parent_commit.id());

    // Prepare signature (author and committer)
    let signature = create_signature()?;

    info!("Author: {}", signature.name().unwrap_or("<unknown>"));

    // Create the commit
    let commit_oid = repo.commit(
        Some("HEAD"),      // Update HEAD reference
        &signature,        // Author
        &signature,        // Committer
        commit_message,    // Commit message
        &tree,             // Tree to commit
        &[&parent_commit], // Parent commit
    )?;

    info!("New commit: {}", commit_oid);

    // Prepare push credentials
    let mut callbacks = RemoteCallbacks::new();
    callbacks.prepare_callbacks(ssh_key.to_string());
    // A ref refused by the server (protected branch, hook) is only reported
    // here; `push` itself still returns Ok.
    callbacks.push_update_reference(|reference, rejection| match rejection {
        Some(reason) => Err(GitError::from_str(&format!(
            "Remote rejected {reference}: {reason}"
        ))),
        None => Ok(()),
    });

    // Prepare push options
    let mut push_options = git2::PushOptions::new();
    push_options.remote_callbacks(callbacks);

    // Find the origin remote
    let mut remote = repo.find_remote("origin")?;

    info!("Pushing to remote: {}", remote.url().unwrap_or("<unknown>"));

    // Push the local HEAD to the configured branch on the remote.
    let refspec = format!("HEAD:refs/heads/{}", branch);

    info!("Pushing to remote branch: {}", &refspec);

    // Push changes
    remote.push(&[&refspec], Some(&mut push_options))
}

#[tracing::instrument(name = "clone_repo", skip(ssh_key), fields())]
pub fn clone_repo(
    url: &str,
    local_path: &str,
    branch: &str,
    ssh_key: &str,
) -> Result<(), GitError> {
    clone_or_update_repo(url, PathBuf::from(local_path), branch, ssh_key)?;
    info!("Repository successfully updated: {}", &local_path);
    Ok(())
}

#[tracing::instrument(name = "commit_changes", skip(ssh_key), fields())]
pub fn commit_changes(
    manifest_repo_path: &str,
    branch: &str,
    ssh_key: &str,
) -> Result<(), GitError> {
    let commit_message = "chore(refs): gitops-operator updating image tags";
    let manifest_repo = Repository::open(manifest_repo_path)?;

    stage_and_push_changes(&manifest_repo, commit_message, branch, ssh_key)
}

/// Commit SHA at the tip of the already fetched `origin/<branch>`.
#[tracing::instrument(name = "get_latest_commit", fields())]
pub fn get_latest_commit(
    repo_path: &Path,
    branch: &str,
    tag_type: &str,
) -> Result<String, GitError> {
    let repo = Repository::open(repo_path)?;
    let sha = repo
        .find_reference(&format!("refs/remotes/origin/{branch}"))?
        .peel_to_commit()?
        .id()
        .to_string();
    info!("Found commit: {} in branch {}", sha, branch);

    match tag_type {
        "short" => Ok(sha[..7].to_string()),
        "long" => Ok(sha),
        _ => Err(GitError::from_str(
            "Invalid tag_type. Must be 'short' or 'long'",
        )),
    }
}
