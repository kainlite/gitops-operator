#[cfg(test)]
mod integration_tests {
    use anyhow::Result;
    use async_trait::async_trait;
    use gitops_operator::configuration::{Action, DeploymentProcessor, Entry, Status};
    use gitops_operator::git::{clone_repo, get_latest_commit};
    use gitops_operator::traits::{
        ImageChecker, ImageCheckerFactory, NotificationSender, SecretProvider,
    };
    use k8s_openapi::api::apps::v1::Deployment;
    use k8s_openapi::api::core::v1::Container;
    use k8s_openapi::api::core::v1::PodSpec;
    use k8s_openapi::api::core::v1::PodTemplateSpec;
    use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
    use serial_test::serial;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::sync::Arc;
    use tempfile::TempDir;

    // Mock implementations for testing

    /// Mock secret provider that returns predefined values
    struct MockSecretProvider {
        ssh_key: String,
    }

    impl MockSecretProvider {
        fn new(ssh_key: &str) -> Self {
            Self {
                ssh_key: ssh_key.to_string(),
            }
        }
    }

    #[async_trait]
    impl SecretProvider for MockSecretProvider {
        async fn get_ssh_key(&self, _name: &str, _namespace: &str) -> Result<String> {
            Ok(self.ssh_key.clone())
        }

        async fn get_notification_endpoint(&self, _name: &str, _namespace: &str) -> Result<String> {
            Ok(String::new()) // No notifications in tests
        }

        async fn get_github_token(&self, _name: &str, _namespace: &str) -> Result<String> {
            Ok("ghp_test_token".to_string())
        }

        async fn get_registry_auth(
            &self,
            _secret_name: &str,
            _namespace: &str,
            _registry_url: &str,
        ) -> Result<String> {
            Ok("Basic dGVzdDp0ZXN0".to_string()) // test:test base64 encoded
        }
    }

    /// Mock image checker that always returns true (image exists)
    struct MockImageChecker;

    #[async_trait]
    impl ImageChecker for MockImageChecker {
        async fn check_image(&self, _image: &str, _tag: &str) -> Result<bool> {
            Ok(true) // Always claim image exists
        }
    }

    /// Mock image checker factory
    struct MockImageCheckerFactory;

    #[async_trait]
    impl ImageCheckerFactory for MockImageCheckerFactory {
        async fn create(
            &self,
            _registry_url: &str,
            _auth_token: Option<String>,
        ) -> Result<Box<dyn ImageChecker>> {
            Ok(Box::new(MockImageChecker))
        }
    }

    /// Mock notification sender that does nothing
    struct MockNotificationSender;

    #[async_trait]
    impl NotificationSender for MockNotificationSender {
        async fn send(&self, _message: &str, _endpoint: &str) -> Result<()> {
            Ok(()) // Do nothing
        }
    }

    /// Create a mock DeploymentProcessor for testing
    fn create_mock_processor(ssh_key: &str) -> DeploymentProcessor {
        DeploymentProcessor::new(
            Arc::new(MockSecretProvider::new(ssh_key)),
            Arc::new(MockImageCheckerFactory),
            Arc::new(MockNotificationSender),
        )
    }

    // Helper struct to manage test repositories
    #[derive(Debug)]
    struct TestRepos {
        app_bare: TempDir,
        manifest_bare: TempDir,
    }

    impl TestRepos {
        fn new() -> Self {
            // Create app repository
            let app_repo = TempDir::new().unwrap();
            Self::init_git_repo(&app_repo, "app");
            let app_bare = Self::create_bare_clone(&app_repo);

            // Create manifest repository
            let manifest_repo = TempDir::new().unwrap();
            Self::init_git_repo(&manifest_repo, "manifest");
            let manifest_bare = Self::create_bare_clone(&manifest_repo);

            TestRepos {
                app_bare,
                manifest_bare,
            }
        }

        fn init_git_repo(dir: &TempDir, repo_type: &str) {
            // Initialize git repo
            Command::new("git")
                .args(["init"])
                .current_dir(dir.path())
                .output()
                .unwrap();

            // Configure git
            Command::new("git")
                .args(["config", "user.name", "test"])
                .current_dir(dir.path())
                .output()
                .unwrap();
            Command::new("git")
                .args(["config", "user.email", "test@example.com"])
                .current_dir(dir.path())
                .output()
                .unwrap();

            // Create initial content
            fs::write(
                dir.path().join("README.md"),
                format!("# Test {} Repository", repo_type),
            )
            .unwrap();

            // If manifest repo, create deployment file
            if repo_type == "manifest" {
                fs::create_dir_all(dir.path().join("deployments")).unwrap();
                fs::write(
                    dir.path().join("deployments/app.yaml"),
                    r#"apiVersion: apps/v1
kind: Deployment
metadata:
  name: test-app
  namespace: default
spec:
  template:
    spec:
      containers:
      - name: test-app
        image: test-app:cdea6a753ce3867ab4938088f538338d1e025d7d
"#,
                )
                .unwrap();
            }

            // Initial commit
            Command::new("git")
                .args(["add", "."])
                .current_dir(dir.path())
                .output()
                .unwrap();
            Command::new("git")
                .args([
                    "commit",
                    "-m",
                    "Initial commit",
                    "-n",
                    "--author",
                    "test <test@local>",
                ])
                .current_dir(dir.path())
                .output()
                .unwrap();
            Command::new("git")
                .args(["checkout", "-b", "master"])
                .current_dir(dir.path())
                .output()
                .unwrap();
        }

        fn create_bare_clone(source_dir: &TempDir) -> TempDir {
            let bare_dir = TempDir::new().unwrap();

            // Initialize bare repository
            Command::new("git")
                .args(["init", "--bare"])
                .current_dir(bare_dir.path())
                .output()
                .unwrap();

            // Add remote and push
            Command::new("git")
                .args(["remote", "add", "origin", bare_dir.path().to_str().unwrap()])
                .current_dir(source_dir.path())
                .output()
                .unwrap();

            Command::new("git")
                .args(["push", "origin", "master"])
                .current_dir(source_dir.path())
                .output()
                .unwrap();

            bare_dir
        }

        fn get_app_url(&self) -> String {
            format!("file://{}", self.app_bare.path().to_str().unwrap())
        }

        fn get_manifest_url(&self) -> String {
            format!("file://{}", self.manifest_bare.path().to_str().unwrap())
        }
    }

    fn create_test_deployment_with_repos(app_url: &str, manifest_url: &str) -> Deployment {
        let mut annotations = BTreeMap::new();
        annotations.insert("gitops.operator.enabled".to_string(), "true".to_string());
        annotations.insert(
            "gitops.operator.app_repository".to_string(),
            app_url.to_string(),
        );
        annotations.insert(
            "gitops.operator.manifest_repository".to_string(),
            manifest_url.to_string(),
        );
        annotations.insert(
            "gitops.operator.image_name".to_string(),
            "test-app".to_string(),
        );
        annotations.insert(
            "gitops.operator.deployment_path".to_string(),
            "deployments/app.yaml".to_string(),
        );
        annotations.insert(
            "gitops.operator.ssh_key_name".to_string(),
            "ssh-key".to_string(),
        );
        annotations.insert(
            "gitops.operator.ssh_key_namespace".to_string(),
            "gitops-operator".to_string(),
        );

        Deployment {
            metadata: ObjectMeta {
                name: Some("test-app".to_string()),
                namespace: Some("default".to_string()),
                annotations: Some(annotations),
                ..ObjectMeta::default()
            },
            spec: k8s_openapi::api::apps::v1::DeploymentSpec {
                template: PodTemplateSpec {
                    spec: Some(PodSpec {
                        containers: vec![Container {
                            image: Some("test-app:1.0.0".to_string()),
                            name: "test-container".to_string(),
                            ..Container::default()
                        }],
                        ..PodSpec::default()
                    }),
                    ..PodTemplateSpec::default()
                },
                ..k8s_openapi::api::apps::v1::DeploymentSpec::default()
            },
            ..Deployment::default()
        }
    }

    fn create_test_deployment() -> Deployment {
        create_test_deployment_with_repos("file:///tmp/app", "file:///tmp/manifest")
    }

    #[tokio::test]
    #[serial]
    async fn test_full_reconcile_workflow() {
        // Setup test repositories
        let repos = TestRepos::new();

        // Use a dummy SSH key for testing
        let ssh_key = "dummy-ssh-key-for-file-protocol";

        // Create test deployment with actual repo URLs
        let deployment =
            create_test_deployment_with_repos(&repos.get_app_url(), &repos.get_manifest_url());

        // Create Entry from deployment
        let entry = Entry::new(&deployment).expect("Failed to create entry from deployment");

        // Verify entry configuration
        assert!(entry.config.enabled);
        assert_eq!(entry.config.namespace, "default");

        // Clone repositories for verification
        let app_link_path = entry.checkout_path("app");
        let manifest_link_path = entry.checkout_path("manifest");

        // Clean up possible lingering directories
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();

        // Clone both repositories to verify setup
        clone_repo(&repos.get_app_url(), &app_link_path, "master", ssh_key).unwrap();
        clone_repo(
            &repos.get_manifest_url(),
            &manifest_link_path,
            "master",
            ssh_key,
        )
        .unwrap();

        // Get latest commit
        let latest_commit = get_latest_commit(Path::new(&app_link_path), "master", "long")
            .expect("Failed to get latest commit");
        dbg!(&latest_commit);

        // Verify we got a valid commit hash
        assert_eq!(latest_commit.len(), 40, "Should get full commit hash");

        // Clean up cloned repos before processing (processor will clone fresh)
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();

        // Create mock processor and process deployment
        let processor = create_mock_processor(ssh_key);
        let result = entry.process_deployment_with(&processor).await;

        // Verify final result
        assert_eq!(result.deployment, "test-app");
        assert_eq!(result.namespace, "default");
        match result.status {
            Status::Success => {
                assert!(
                    matches!(result.action, Action::Patched | Action::UpToDate),
                    "Unexpected action: {:?}",
                    result.action
                );
                assert!(
                    result.to_sha.is_some(),
                    "Successful reconcile should report a to_sha"
                );
            }
            other => panic!(
                "Processing did not succeed: {:?}: {}",
                other, result.message
            ),
        }

        // Clean up
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();
    }

    #[tokio::test]
    #[serial]
    async fn test_full_reconcile_workflow_already_up_to_date() {
        // Setup test repositories
        let repos = TestRepos::new();

        // Use a dummy SSH key for testing
        let ssh_key = "dummy-ssh-key-for-file-protocol";

        // Create test deployment with actual repo URLs
        let deployment =
            create_test_deployment_with_repos(&repos.get_app_url(), &repos.get_manifest_url());

        // Create Entry from deployment
        let entry = Entry::new(&deployment).expect("Failed to create entry from deployment");

        // Verify entry configuration
        assert!(entry.config.enabled);
        assert_eq!(entry.config.namespace, "default");

        // Clone repositories for verification
        let app_link_path = entry.checkout_path("app");
        let manifest_link_path = entry.checkout_path("manifest");

        // Clean up possible lingering directories
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();

        // Clone both repositories
        clone_repo(&repos.get_app_url(), &app_link_path, "master", ssh_key).unwrap();
        clone_repo(
            &repos.get_manifest_url(),
            &manifest_link_path,
            "master",
            ssh_key,
        )
        .unwrap();

        // Get latest commit
        let latest_commit = get_latest_commit(Path::new(&app_link_path), "master", "long")
            .expect("Failed to get latest commit");

        // Verify we got a valid commit hash
        assert_eq!(latest_commit.len(), 40, "Should get full commit hash");

        // Clean up before processing
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();

        // Create mock processor
        let processor = create_mock_processor(ssh_key);

        // Process deployment first time
        let _first = entry.process_deployment_with(&processor).await;

        // Process deployment again - should be up to date now
        let result = entry.process_deployment_with(&processor).await;

        // Verify final result: second pass must observe an up-to-date manifest.
        match result.status {
            Status::Success => {
                assert_eq!(
                    result.action,
                    Action::UpToDate,
                    "Second reconcile should be up to date, got: {}",
                    result.message
                );
            }
            other => panic!(
                "Processing failed unexpectedly: {:?}: {}",
                other, result.message
            ),
        }

        // Clean up
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();
    }

    #[tokio::test]
    #[serial]
    async fn test_reconcile_reports_failure_on_image_name_mismatch() {
        // Regression: a failed patch (image_name referencing no container in the
        // manifest) used to fall through and be reported as Success. It must now
        // surface as an explicit failure.
        let repos = TestRepos::new();
        let ssh_key = "dummy-ssh-key-for-file-protocol";

        let mut deployment =
            create_test_deployment_with_repos(&repos.get_app_url(), &repos.get_manifest_url());
        deployment.metadata.annotations.as_mut().unwrap().insert(
            "gitops.operator.image_name".to_string(),
            "no-such-image".to_string(),
        );

        let entry = Entry::new(&deployment).expect("Failed to create entry");

        let app_link_path = entry.checkout_path("app");
        let manifest_link_path = entry.checkout_path("manifest");
        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();

        let processor = create_mock_processor(ssh_key);
        let result = entry.process_deployment_with(&processor).await;

        assert_eq!(result.status, Status::Failure, "got: {}", result.message);
        assert_eq!(result.action, Action::Failed);
        assert!(
            result.message.contains("no-such-image"),
            "Failure message should explain the mismatch, got: {}",
            result.message
        );

        fs::remove_dir_all(&app_link_path).ok();
        fs::remove_dir_all(&manifest_link_path).ok();
    }

    #[tokio::test]
    async fn test_entry_creation() {
        let deployment = create_test_deployment();
        let entry = Entry::new(&deployment).expect("Failed to create entry");

        assert_eq!(entry.name, "test-app");
        assert_eq!(entry.namespace, "default");
        assert!(entry.config.enabled);
        assert_eq!(entry.config.image_name, "test-app");
        assert_eq!(entry.config.deployment_path, "deployments/app.yaml");
    }

    struct RecordingChecker {
        found: bool,
        queries: Arc<std::sync::Mutex<Vec<String>>>,
    }

    #[async_trait]
    impl ImageChecker for RecordingChecker {
        async fn check_image(&self, image: &str, tag: &str) -> Result<bool> {
            self.queries.lock().unwrap().push(format!("{image}:{tag}"));
            Ok(self.found)
        }
    }

    #[async_trait]
    impl ImageCheckerFactory for RecordingChecker {
        async fn create(&self, _: &str, _: Option<String>) -> Result<Box<dyn ImageChecker>> {
            Ok(Box::new(RecordingChecker {
                found: self.found,
                queries: self.queries.clone(),
            }))
        }
    }

    /// Reconcile once with extra annotations against `repos`. Returns the result
    /// and the images looked up in the registry.
    async fn reconcile_with(
        repos: &TestRepos,
        annotations: &[(&str, &str)],
        image_found: bool,
    ) -> (gitops_operator::configuration::ReconcileResult, Vec<String>) {
        let mut deployment =
            create_test_deployment_with_repos(&repos.get_app_url(), &repos.get_manifest_url());
        for (key, value) in annotations {
            deployment
                .metadata
                .annotations
                .as_mut()
                .unwrap()
                .insert(format!("gitops.operator.{key}"), value.to_string());
        }
        let queries = Arc::new(std::sync::Mutex::new(vec![]));
        let processor = DeploymentProcessor::new(
            Arc::new(MockSecretProvider::new("unused-for-file-urls")),
            Arc::new(RecordingChecker {
                found: image_found,
                queries: queries.clone(),
            }),
            Arc::new(MockNotificationSender),
        );
        let entry = Entry::new(&deployment).unwrap();
        let result = processor.process(&entry).await;
        for kind in ["app", "manifest"] {
            fs::remove_dir_all(entry.checkout_path(kind)).ok();
        }
        let queries = queries.lock().unwrap().clone();
        (result, queries)
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    #[tokio::test]
    #[serial]
    async fn test_reconcile_pushes_only_the_new_tag() {
        let repos = TestRepos::new();
        let manifests = repos.manifest_bare.path();
        let before = git(manifests, &["show", "master:deployments/app.yaml"]);
        let app_sha = git(repos.app_bare.path(), &["rev-parse", "master"]);

        let (result, queries) = reconcile_with(&repos, &[], true).await;

        assert_eq!(result.action, Action::Patched, "{}", result.message);
        let old_sha = "cdea6a753ce3867ab4938088f538338d1e025d7d";
        assert_eq!(result.from_sha.as_deref(), Some(old_sha));
        assert_eq!(result.to_sha.as_deref(), Some(app_sha.trim()));
        assert_eq!(queries, [format!("test-app:{}", app_sha.trim())]);
        assert_eq!(
            git(manifests, &["show", "master:deployments/app.yaml"]),
            before.replace(old_sha, app_sha.trim())
        );
    }

    #[tokio::test]
    #[serial]
    async fn test_reconcile_does_not_patch_until_the_image_exists() {
        let repos = TestRepos::new();
        let manifests = repos.manifest_bare.path();
        let before = git(manifests, &["rev-parse", "master"]);

        let (result, _) = reconcile_with(&repos, &[], false).await;

        assert_eq!(result.status, Status::Failure);
        assert!(result.message.contains("not found in registry"));
        assert_eq!(git(manifests, &["rev-parse", "master"]), before);
    }

    #[tokio::test]
    #[serial]
    async fn test_reconcile_fails_on_wrong_deployment_path() {
        // Regression: an unreadable manifest used to be reported as up to date.
        let repos = TestRepos::new();
        for path in ["does/not/exist.yaml", "../../etc/passwd"] {
            let (result, _) = reconcile_with(&repos, &[("deployment_path", path)], true).await;
            assert_eq!(result.status, Status::Failure, "{path}: {}", result.message);
            assert!(result.message.contains(path), "{}", result.message);
        }
    }

    #[tokio::test]
    #[serial]
    async fn test_reconcile_fails_when_a_repository_cannot_be_synced() {
        let repos = TestRepos::new();
        let missing = "file:///nonexistent/repo";
        for key in ["app_repository", "manifest_repository"] {
            let (result, _) = reconcile_with(&repos, &[(key, missing)], true).await;
            assert_eq!(result.status, Status::Failure);
            assert!(result.message.contains(missing), "{}", result.message);
        }
    }
}
