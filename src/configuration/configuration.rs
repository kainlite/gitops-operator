use crate::files::{
    current_image_tag, image_matches, needs_patching, patch_deployment, split_image,
};
use crate::git::{clone_repo, commit_changes, get_latest_commit};
use crate::github::GitHubBuildChecker;
use crate::notifications::HttpNotificationSender;
use crate::registry::{RegistryCheckerFactory, registry_host};
use crate::secrets::K8sSecretProvider;
use crate::traits::{
    BuildStatus, BuildStatusChecker, ImageChecker, ImageCheckerFactory, NotificationSender,
    SecretProvider,
};
use axum::Json;
use axum::extract::State as AxumState;
use futures::future;
use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::core::v1::Container;
use kube::ResourceExt;
use kube::runtime::reflector;
use std::collections::BTreeMap;
use std::fs::remove_dir_all;
use std::path::{Component, Path};
use std::sync::{Arc, LazyLock};
use tokio::sync::Mutex;
use tracing::{Instrument, error, info, warn};

type Cache = reflector::Store<Deployment>;

/// Passes share on-disk clones, so only one may run at a time.
static RECONCILE_LOCK: LazyLock<Arc<Mutex<()>>> = LazyLock::new(Default::default);

/// Run blocking git work off the async runtime. In-cluster the CPU limit leaves
/// a single worker thread, so blocking it would stall the `/health` probe.
async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, git2::Error> + Send + 'static,
) -> anyhow::Result<T> {
    Ok(tokio::task::spawn_blocking(work).await??)
}

/// What the operator did (or could not do) for a deployment in a reconcile pass.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The manifest was updated to a new image SHA and pushed.
    Patched,
    /// The manifest already pointed at the latest SHA; nothing to do.
    UpToDate,
    /// The deployment is disabled and was not processed.
    Skipped,
    /// Reconciliation failed before completing.
    Failed,
}

/// Overall outcome of reconciling a single deployment.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Success,
    Failure,
    Skipped,
}

/// Structured, per-deployment result returned by the `/reconcile` endpoint.
/// Each entry makes it clear which deployment it refers to, what happened,
/// and the SHA transition, instead of a bare free-text message.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct ReconcileResult {
    pub deployment: String,
    pub namespace: String,
    pub action: Action,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_sha: Option<String>,
    pub status: Status,
    pub message: String,
}

impl ReconcileResult {
    fn for_entry(entry: &Entry, action: Action, status: Status, message: String) -> Self {
        Self {
            deployment: entry.name.clone(),
            namespace: entry.namespace.clone(),
            action,
            from_sha: None,
            to_sha: None,
            status,
            message,
        }
    }

    fn failure(entry: &Entry, message: impl Into<String>) -> Self {
        Self::for_entry(entry, Action::Failed, Status::Failure, message.into())
    }

    fn skipped(entry: &Entry, message: impl Into<String>) -> Self {
        Self::for_entry(entry, Action::Skipped, Status::Skipped, message.into())
    }

    fn success(
        entry: &Entry,
        action: Action,
        from_sha: Option<String>,
        to_sha: Option<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            from_sha,
            to_sha,
            ..Self::for_entry(entry, action, Status::Success, message.into())
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Config {
    pub enabled: bool,
    pub namespace: String,
    pub app_repository: String,
    pub manifest_repository: String,
    pub image_name: String,
    pub deployment_path: String,
    pub observe_branch: String,
    pub tag_type: String,
    pub ssh_key_name: String,
    pub ssh_key_namespace: String,
    pub notifications_secret_name: Option<String>,
    pub notifications_secret_namespace: Option<String>,
    pub registry_url: Option<String>,
    pub registry_secret_name: Option<String>,
    pub registry_secret_namespace: Option<String>,
    pub github_token_secret_name: Option<String>,
    pub github_token_secret_namespace: Option<String>,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub container: String,
    pub name: String,
    pub namespace: String,
    pub annotations: BTreeMap<String, String>,
    pub version: String,
    pub config: Config,
}

/// Build the full container image reference from the registry URL and image name.
/// For Docker Hub (index.docker.io), the image name is used as-is (e.g. "user/repo").
/// For other registries, the registry host is prepended (e.g. "ghcr.io/user/repo").
pub fn build_container_image(registry_url: &str, image_name: &str) -> String {
    // Docker Hub URLs don't need a prefix in container image references
    if registry_url.contains("docker.io") {
        return image_name.to_string();
    }

    let host = registry_host(registry_url);

    if host.is_empty() {
        return image_name.to_string();
    }

    // Don't double-prepend if the image name already includes the registry host.
    // Users may set `image_name` as either `kainlite/tr` or `ghcr.io/kainlite/tr`;
    // both should resolve to the same fully-qualified reference.
    if image_name.starts_with(&format!("{}/", host)) {
        return image_name.to_string();
    }

    format!("{}/{}", host, image_name)
}

/// Repository path to query in the registry API: `image_name` without the
/// registry host, which users may include (e.g. `ghcr.io/kainlite/tr`).
pub fn registry_repository<'a>(registry_url: &str, image_name: &'a str) -> &'a str {
    image_name
        .strip_prefix(registry_host(registry_url))
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(image_name)
}

/// Processor for handling deployment reconciliation with injectable dependencies
pub struct DeploymentProcessor {
    secret_provider: Arc<dyn SecretProvider>,
    image_checker_factory: Arc<dyn ImageCheckerFactory>,
    notification_sender: Arc<dyn NotificationSender>,
}

impl DeploymentProcessor {
    /// Create a new processor with custom dependencies (for testing)
    pub fn new(
        secret_provider: Arc<dyn SecretProvider>,
        image_checker_factory: Arc<dyn ImageCheckerFactory>,
        notification_sender: Arc<dyn NotificationSender>,
    ) -> Self {
        Self {
            secret_provider,
            image_checker_factory,
            notification_sender,
        }
    }

    /// Create a processor with production implementations
    pub fn production() -> Self {
        Self {
            secret_provider: Arc::new(K8sSecretProvider::new()),
            image_checker_factory: Arc::new(RegistryCheckerFactory::new()),
            notification_sender: Arc::new(HttpNotificationSender::new()),
        }
    }

    /// Send a notification, logging (but not failing on) any delivery error.
    async fn notify(&self, endpoint: &Option<String>, message: &str) {
        if let Some(ep) = endpoint {
            match self.notification_sender.send(message, ep).await {
                Ok(_) => info!("Notification sent successfully"),
                Err(e) => warn!("Failed to send notification: {:?}", e),
            }
        }
    }

    /// Process a deployment entry
    #[tracing::instrument(name = "deployment_processor_process", skip(self, entry), fields())]
    pub async fn process(&self, entry: &Entry) -> ReconcileResult {
        info!("Processing: {}/{}", &entry.namespace, &entry.name);

        // Get notification endpoint
        let endpoint = self.get_notifications_endpoint(entry).await;

        // Get SSH key
        let ssh_key_secret = match self
            .secret_provider
            .get_ssh_key(&entry.config.ssh_key_name, &entry.config.ssh_key_namespace)
            .await
        {
            Ok(key) => key,
            Err(e) => {
                error!("Failed to get SSH key: {:?}", e);
                return ReconcileResult::failure(entry, format!("Failed to get SSH key: {:#}", e));
            }
        };

        let registry_url = entry
            .config
            .registry_url
            .as_deref()
            .unwrap_or("https://index.docker.io/v1/");

        // Build full container image reference (e.g. ghcr.io/user/repo)
        // For Docker Hub the image_name is used as-is, for other registries
        // the registry host is prepended
        let container_image = build_container_image(registry_url, &entry.config.image_name);

        // Get registry credentials
        let registry_credentials = self
            .secret_provider
            .get_registry_auth(
                entry
                    .config
                    .registry_secret_name
                    .as_deref()
                    .unwrap_or("regcred"),
                entry
                    .config
                    .registry_secret_namespace
                    .as_deref()
                    .unwrap_or("gitops-operator"),
                registry_url,
            )
            .await;

        info!("Creating registry checker for: {}", registry_url);
        let image_checker: Option<Box<dyn ImageChecker>> = match registry_credentials {
            Ok(credentials) => {
                match self
                    .image_checker_factory
                    .create(registry_url, Some(credentials))
                    .await
                {
                    Ok(checker) => Some(checker),
                    Err(e) => {
                        error!("Failed to create image checker: {:?}", e);
                        None
                    }
                }
            }
            Err(e) => {
                error!("Failed to get registry credentials: {:?}", e);
                None
            }
        };

        // Start process
        info!("Performing reconciliation for: {}", &entry.name);
        let app_repo_path = entry.checkout_path("app");
        let manifest_repo_path = entry.checkout_path("manifest");

        info!("Cloning repositories for: {}", &entry.name);
        let sync = |url: &str, path: &str| {
            let (url, path) = (url.to_string(), path.to_string());
            let branch = entry.config.observe_branch.clone();
            let ssh_key = ssh_key_secret.clone();
            run_blocking(move || clone_repo(&url, &path, &branch, &ssh_key))
        };
        let (app_sync, manifest_sync) = tokio::join!(
            sync(&entry.config.app_repository, &app_repo_path),
            sync(&entry.config.manifest_repository, &manifest_repo_path),
        );
        for (repository, result) in [
            (&entry.config.app_repository, app_sync),
            (&entry.config.manifest_repository, manifest_sync),
        ] {
            if let Err(e) = result {
                let message = format!("Failed to sync repository {}: {:#}", repository, e);
                error!("{}", message);
                return ReconcileResult::failure(entry, message);
            }
        }

        info!("Getting latest commit for: {}", &entry.name);
        let new_sha = match get_latest_commit(
            Path::new(&app_repo_path),
            &entry.config.observe_branch,
            &entry.config.tag_type,
        ) {
            Ok(sha) => sha,
            Err(e) => {
                error!("Failed to get latest SHA: {:?}", e);
                return ReconcileResult::failure(
                    entry,
                    format!("Failed to get latest SHA: {:#}", e),
                );
            }
        };

        let relative_path = entry.config.deployment_path.trim_start_matches('/');
        if Path::new(relative_path)
            .components()
            .any(|c| c == Component::ParentDir)
        {
            let message = format!(
                "deployment_path '{}' must stay inside the manifests repository",
                entry.config.deployment_path
            );
            error!("{}", message);
            return ReconcileResult::failure(entry, message);
        }
        let deployment_path = format!("{}/{}", manifest_repo_path, relative_path);

        match needs_patching(&deployment_path, &container_image, &new_sha) {
            Ok(true) => {}
            Ok(false) => {
                let message = format!("Deployment {} is up to date at {}", entry.name, new_sha);
                info!("{}", message);
                return ReconcileResult::success(
                    entry,
                    Action::UpToDate,
                    None,
                    Some(new_sha),
                    message,
                );
            }
            Err(e) => {
                let message = format!("Failed to inspect deployment {}: {:#}", entry.name, e);
                self.notify(&endpoint, &message).await;
                error!("{}", message);
                return ReconcileResult::failure(entry, message);
            }
        }

        info!("Checking image: {}", &container_image);
        if let Some(ref checker) = image_checker {
            let image_found = self
                .wait_for_image(entry, checker.as_ref(), &new_sha, registry_url, &endpoint)
                .await;
            if !image_found {
                let message = format!(
                    ":x: image {}:{} not found in registry after waiting for build",
                    container_image, new_sha
                );
                self.notify(&endpoint, &message).await;
                error!("{}", message);
                return ReconcileResult::failure(entry, message);
            }
        }

        // Capture the SHA currently deployed before we overwrite it, so the
        // result can report the from -> to transition.
        let from_sha = current_image_tag(&deployment_path, &container_image)
            .ok()
            .flatten();

        if let Err(e) = patch_deployment(&deployment_path, &container_image, &new_sha) {
            let _ = remove_dir_all(&manifest_repo_path);
            let message = format!(
                "Failed to patch deployment {} to version {}: {:#}",
                entry.name, new_sha, e
            );
            self.notify(&endpoint, &message).await;
            error!("{}", message);
            return ReconcileResult::failure(entry, message);
        }
        info!("File patched successfully for: {}", &entry.name);

        let pushed = {
            let path = manifest_repo_path.clone();
            let branch = entry.config.observe_branch.clone();
            run_blocking(move || commit_changes(&path, &branch, &ssh_key_secret)).await
        };
        if let Err(e) = pushed {
            let _ = remove_dir_all(&manifest_repo_path);
            let message = format!(
                "Failed to commit changes for {} (version {}): {:#}",
                entry.name, new_sha, e
            );
            self.notify(&endpoint, &message).await;
            error!("{}", message);
            return ReconcileResult::failure(entry, message);
        }
        info!("Changes committed successfully");

        let message = format!(
            "Deployment {} patched successfully to version {}",
            entry.name, new_sha
        );
        self.notify(&endpoint, &message).await;
        info!("{}", message);

        ReconcileResult::success(entry, Action::Patched, from_sha, Some(new_sha), message)
    }

    async fn get_notifications_endpoint(&self, entry: &Entry) -> Option<String> {
        let secret_name = entry
            .config
            .notifications_secret_name
            .clone()
            .unwrap_or_default();
        if secret_name.is_empty() {
            return None;
        }

        let namespace = entry
            .config
            .notifications_secret_namespace
            .clone()
            .unwrap_or_else(|| "gitops-operator".to_string());

        match self
            .secret_provider
            .get_notification_endpoint(&secret_name, &namespace)
            .await
        {
            Ok(endpoint) if !endpoint.is_empty() => Some(endpoint),
            Ok(_) => None,
            Err(e) => {
                warn!("Failed to get notifications secret: {:?}", e);
                None
            }
        }
    }

    /// Optionally create a build status checker if GitHub token annotations are configured
    async fn get_build_checker(&self, entry: &Entry) -> Option<Box<dyn BuildStatusChecker>> {
        let secret_name = entry.config.github_token_secret_name.as_deref()?;
        let namespace = entry
            .config
            .github_token_secret_namespace
            .as_deref()
            .unwrap_or("gitops-operator");

        match self
            .secret_provider
            .get_github_token(secret_name, namespace)
            .await
        {
            Ok(token) => match GitHubBuildChecker::new(token) {
                Ok(checker) => {
                    info!("GitHub build status checker configured");
                    Some(Box::new(checker))
                }
                Err(e) => {
                    warn!("Failed to create GitHub build checker: {:?}", e);
                    None
                }
            },
            Err(e) => {
                warn!("Failed to get GitHub token: {:?}", e);
                None
            }
        }
    }

    /// A failed lookup counts as "not found" so an unverified image is never
    /// rolled out, but is logged because it usually means bad credentials.
    async fn image_exists(&self, checker: &dyn ImageChecker, repository: &str, tag: &str) -> bool {
        match checker.check_image(repository, tag).await {
            Ok(found) => found,
            Err(e) => {
                error!("Failed to check image {}:{}: {:#}", repository, tag, e);
                false
            }
        }
    }

    /// Wait for an image to appear in the registry, optionally checking GitHub build status.
    /// Returns true if the image was found, false otherwise.
    async fn wait_for_image(
        &self,
        entry: &Entry,
        checker: &dyn ImageChecker,
        sha: &str,
        registry_url: &str,
        endpoint: &Option<String>,
    ) -> bool {
        const MAX_RETRIES: u32 = 5;
        const INITIAL_DELAY_SECS: u64 = 10;
        const BACKOFF_MULTIPLIER: u64 = 2;
        const MAX_DELAY_SECS: u64 = 60;

        let repository = registry_repository(registry_url, &entry.config.image_name);

        // First check: is the image already available?
        if self.image_exists(checker, repository, sha).await {
            return true;
        }

        info!(
            "Image {}/{} with SHA {} not found, checking build status...",
            registry_url, &entry.config.image_name, sha
        );

        // Try to get a build status checker (only if GitHub annotations are configured)
        let build_checker = self.get_build_checker(entry).await;
        let build_checker = match build_checker {
            Some(bc) => bc,
            None => {
                // No build checker configured, just report image not found
                info!("No GitHub build checker configured, skipping retry logic");
                return false;
            }
        };

        // Parse GitHub repo from app_repository URL
        let github_repo = match crate::github::parse_github_repo(&entry.config.app_repository) {
            Some(repo) => repo,
            None => {
                warn!(
                    "Could not parse GitHub repo from app_repository: {}",
                    &entry.config.app_repository
                );
                return false;
            }
        };

        // Check build status and retry if building
        let mut delay_secs = INITIAL_DELAY_SECS;

        for attempt in 1..=MAX_RETRIES {
            let build_status = match build_checker.check_build_status(&github_repo, sha).await {
                Ok(status) => status,
                Err(e) => {
                    warn!("Failed to check build status: {:?}", e);
                    return false;
                }
            };

            match build_status {
                BuildStatus::Running | BuildStatus::Queued => {
                    // This arm only matches Running or Queued, so the fallback
                    // is Queued by construction (no panicking unreachable!).
                    let status_str = match build_status {
                        BuildStatus::Running => "running",
                        _ => "queued",
                    };

                    info!(
                        "Build is {} for SHA {}, waiting {}s before retry (attempt {}/{})",
                        status_str, sha, delay_secs, attempt, MAX_RETRIES
                    );

                    if let Some(ep) = endpoint {
                        let message = format!(
                            ":hourglass: Build {} for {}/{} (SHA: {}), retrying in {}s (attempt {}/{})",
                            status_str,
                            registry_url,
                            entry.config.image_name,
                            sha,
                            delay_secs,
                            attempt,
                            MAX_RETRIES
                        );
                        if let Err(e) = self.notification_sender.send(&message, ep).await {
                            warn!("Failed to send notification: {:?}", e);
                        }
                    }

                    tokio::time::sleep(tokio::time::Duration::from_secs(delay_secs)).await;

                    // Check registry again after waiting
                    if self.image_exists(checker, repository, sha).await {
                        info!("Image found after {} retries", attempt);
                        return true;
                    }

                    delay_secs = (delay_secs * BACKOFF_MULTIPLIER).min(MAX_DELAY_SECS);
                }
                BuildStatus::Failed => {
                    error!("Build failed for SHA {} in repo {}", sha, github_repo);
                    if let Some(ep) = endpoint {
                        let message = format!(
                            ":x: Build failed for {}/{} (SHA: {}), image will not be available",
                            registry_url, entry.config.image_name, sha
                        );
                        if let Err(e) = self.notification_sender.send(&message, ep).await {
                            warn!("Failed to send notification: {:?}", e);
                        }
                    }
                    return false;
                }
                BuildStatus::Completed => {
                    // Build completed but image not in registry: likely wrong image name
                    warn!(
                        "Build completed for SHA {} but image not found, possible image name mismatch",
                        sha
                    );
                    return false;
                }
                BuildStatus::NotFound => {
                    warn!("No CI build found for SHA {} in repo {}", sha, github_repo);
                    return false;
                }
            }
        }

        error!(
            "Image not found after {} retries for SHA {}",
            MAX_RETRIES, sha
        );
        false
    }
}

impl Config {
    /// Parse a deployment's `gitops.operator.*` annotations into a `Config`.
    ///
    /// Returns `None` when any *required* annotation is missing (the deployment
    /// is then skipped by the operator). Optional annotations fall back to their
    /// documented defaults.
    pub fn from_annotations(
        annotations: &BTreeMap<String, String>,
        namespace: &str,
    ) -> Option<Config> {
        let enabled = annotations
            .get("gitops.operator.enabled")?
            .trim()
            .parse()
            .unwrap_or(false);
        let app_repository = annotations
            .get("gitops.operator.app_repository")?
            .to_string();
        let manifest_repository = annotations
            .get("gitops.operator.manifest_repository")?
            .to_string();
        let image_name = annotations.get("gitops.operator.image_name")?.to_string();
        let deployment_path = annotations
            .get("gitops.operator.deployment_path")?
            .to_string();
        let ssh_key_name = annotations.get("gitops.operator.ssh_key_name")?.to_string();
        let ssh_key_namespace = annotations
            .get("gitops.operator.ssh_key_namespace")?
            .to_string();

        let observe_branch = annotations
            .get("gitops.operator.observe_branch")
            .map(String::as_str)
            .unwrap_or("master")
            .to_string();
        let tag_type = match annotations
            .get("gitops.operator.tag_type")
            .map(String::as_str)
        {
            Some("short") => "short",
            _ => "long",
        }
        .to_string();

        let optional = |key: &str| annotations.get(key).map(String::to_string);

        Some(Config {
            enabled,
            namespace: namespace.to_string(),
            app_repository,
            manifest_repository,
            image_name,
            deployment_path,
            observe_branch,
            tag_type,
            ssh_key_name,
            ssh_key_namespace,
            notifications_secret_name: optional("gitops.operator.notifications_secret_name"),
            notifications_secret_namespace: optional(
                "gitops.operator.notifications_secret_namespace",
            ),
            registry_url: optional("gitops.operator.registry_secret_url"),
            registry_secret_name: optional("gitops.operator.registry_secret_name"),
            registry_secret_namespace: optional("gitops.operator.registry_secret_namespace"),
            github_token_secret_name: optional("gitops.operator.github_token_secret_name"),
            github_token_secret_namespace: optional(
                "gitops.operator.github_token_secret_namespace",
            ),
        })
    }
}

/// Pick the container the operator should track in a (possibly multi-container)
/// pod: the first container running `image_name` (the same match the patcher
/// uses), falling back to the first container. Returns
/// its image reference without the tag, and the tag (`latest` if untagged).
fn select_container(containers: &[Container], image_name: &str) -> Option<(String, String)> {
    let target = containers
        .iter()
        .find(|c| {
            c.image
                .as_deref()
                .is_some_and(|img| image_matches(img, image_name))
        })
        .or_else(|| containers.first())?;

    let (repository, tag) = split_image(target.image.as_deref()?);
    Some((repository.to_owned(), tag.unwrap_or("latest").to_owned()))
}

impl Entry {
    pub fn new(d: &Deployment) -> Option<Entry> {
        let name = d.name_any();
        let namespace = d.namespace()?;
        let annotations = d.metadata.annotations.as_ref()?;

        let config = Config::from_annotations(annotations, &namespace)?;

        // Select the tracked container by image_name so multi-container pods are
        // handled correctly, then derive its current image reference and tag.
        let tpl = d.spec.template.spec.as_ref()?;
        let (container, version) = select_container(&tpl.containers, &config.image_name)?;

        info!("Processing: {}/{}", &namespace, &name);

        Some(Entry {
            name,
            namespace,
            annotations: annotations.clone(),
            container,
            version,
            config,
        })
    }

    /// Local clone location. Kubernetes names cannot contain `_`, so entries
    /// from different namespaces never share a directory.
    pub fn checkout_path(&self, kind: &str) -> String {
        format!(
            "/tmp/{}_{}_{}_{}",
            kind,
            self.namespace,
            self.name,
            self.config.observe_branch.replace('/', "_")
        )
    }

    /// Process deployment using the production dependencies
    #[tracing::instrument(name = "process_deployment", skip(self), fields())]
    pub async fn process_deployment(self) -> ReconcileResult {
        let processor = DeploymentProcessor::production();
        processor.process(&self).await
    }

    /// Process deployment with a custom processor (for testing)
    pub async fn process_deployment_with(
        &self,
        processor: &DeploymentProcessor,
    ) -> ReconcileResult {
        processor.process(self).await
    }

    /// Run one reconcile pass at a time. The pass is detached from the request:
    /// waiting for a build outlives the probe timeout, and a dropped connection
    /// must not abandon it halfway.
    pub async fn reconcile(AxumState(store): AxumState<Cache>) -> Json<Vec<ReconcileResult>> {
        let guard = RECONCILE_LOCK.clone().lock_owned().await;
        let pass = async move {
            let _guard = guard;
            Self::reconcile_all(store).await
        };

        match tokio::spawn(pass.in_current_span()).await {
            Ok(results) => Json(results),
            Err(e) => std::panic::resume_unwind(e.into_panic()),
        }
    }

    async fn reconcile_all(store: Cache) -> Vec<ReconcileResult> {
        tracing::info!("Starting reconciliation");

        let data: Vec<_> = store.state().iter().filter_map(|d| Entry::new(d)).collect();

        let mut handles: Vec<_> = vec![];
        let mut skipped: Vec<ReconcileResult> = vec![];

        for entry in data {
            if !entry.config.enabled {
                warn!("Config is disabled for deployment: {}", &entry.name);
                skipped.push(ReconcileResult::skipped(
                    &entry,
                    format!(
                        "Deployment {} is disabled (gitops.operator.enabled=false)",
                        entry.name
                    ),
                ));
                continue;
            }

            handles.push(entry.process_deployment());
        }

        let mut results = future::join_all(handles).await;
        results.extend(skipped);
        results
    }
}

/// Render a human-readable, aligned table summarising the deployments the
/// operator currently tracks. Used by the `/status` endpoint.
pub fn status_report(entries: &[Entry]) -> String {
    let mut out = String::new();
    out.push_str("gitops-operator status\n");
    out.push_str(&format!("tracked deployments: {}\n\n", entries.len()));

    if entries.is_empty() {
        out.push_str("No deployments with gitops.operator annotations were found.\n");
        return out;
    }

    let header = format!(
        "{:<12} {:<24} {:<8} {:<8} {}\n",
        "NAMESPACE", "DEPLOYMENT", "ENABLED", "BRANCH", "IMAGE"
    );
    out.push_str(&header);

    for entry in entries {
        out.push_str(&format!(
            "{:<12} {:<24} {:<8} {:<8} {}:{}\n",
            entry.namespace,
            entry.name,
            entry.config.enabled,
            entry.config.observe_branch,
            entry.container,
            entry.version,
        ));
    }

    out
}
