#[cfg(test)]
mod tests {
    use git2::Repository;
    use gitops_operator::git::{
        clone_or_update_repo, create_signature, get_latest_commit, stage_and_push_changes,
    };
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::time::Duration;
    use tempfile::TempDir;

    // Test helpers
    struct TestRepo {
        pub dir: TempDir,
        pub repo: Repository,
    }

    impl TestRepo {
        fn new() -> Self {
            let dir = TempDir::new().unwrap();

            // Initialize git repo
            Self::git_command(&["init"], &dir);

            // Configure git
            Self::git_command(&["config", "user.name", "test"], &dir);
            Self::git_command(&["config", "user.email", "test@example.com"], &dir);

            // Create initial commit on master branch
            fs::write(dir.path().join("README.md"), "# Test Repository").unwrap();
            Self::git_command(&["add", "."], &dir);
            Self::git_command(
                &[
                    "commit",
                    "-m",
                    "Initial commit",
                    "-n",
                    "--author",
                    "test <test@local>",
                ],
                &dir,
            );

            // Ensure we're on master branch (some git versions might use 'main' by default)
            Self::git_command(&["checkout", "-b", "master"], &dir);
            Self::git_command(&["push", "origin", "master"], &dir);

            std::thread::sleep(Duration::from_millis(1));

            let repo = Repository::open(dir.path()).unwrap();

            Self { dir, repo }
        }

        fn git_command(args: &[&str], dir: &TempDir) {
            Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap_or_else(|_| panic!("Failed to run git command: {:?}", args));
        }

        fn create_bare_clone(&self) -> TempDir {
            let bare_dir = TempDir::new().unwrap();

            // Initialize bare repository
            Self::git_command(&["init", "--bare"], &bare_dir);

            // Add remote and push
            Self::git_command(
                &["remote", "add", "origin", bare_dir.path().to_str().unwrap()],
                &self.dir,
            );
            Self::git_command(&["push", "origin", "master"], &self.dir);

            bare_dir
        }

        fn add_and_commit_file(&self, filename: &str, content: &str, message: &str) {
            fs::write(self.dir.path().join(filename), content).unwrap();
            Self::git_command(&["add", filename], &self.dir);
            Self::git_command(
                &[
                    "commit",
                    "-m",
                    message,
                    "-n",
                    "--author",
                    "test <test@local>",
                ],
                &self.dir,
            );
        }
    }

    #[test]
    fn test_create_signature() {
        let signature = create_signature().unwrap();
        assert_eq!(signature.name().unwrap(), "GitOps Operator");
        assert_eq!(signature.email().unwrap(), "kainlite+gitops@gmail.com");
    }

    #[test]
    fn test_stage_and_push_skips_when_no_changes() {
        // Regression: when patch_deployment produces no diff (e.g. image_name
        // mismatch), the operator was creating empty commits and pushing them.
        // This test asserts no new commit is created when the working tree
        // matches HEAD.
        let test_repo = TestRepo::new();
        let _bare = test_repo.create_bare_clone();

        let head_before = test_repo
            .repo
            .head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .id();

        let _ = stage_and_push_changes(
            &test_repo.repo,
            "should not create empty commit",
            "master",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        );

        let head_after = test_repo
            .repo
            .head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .id();

        assert_eq!(
            head_before, head_after,
            "stage_and_push_changes must not create an empty commit"
        );
    }

    #[test]
    fn test_stage_and_push_changes() {
        let test_repo = TestRepo::new();
        let _bare = test_repo.create_bare_clone();

        // Verify we're on master branch before starting
        let head = test_repo.repo.head().unwrap();
        assert_eq!(
            head.shorthand().unwrap(),
            "master",
            "Should be on master branch"
        );

        // Drop a new file in the working tree so there's something to commit.
        // We do NOT use `git commit` here - that's stage_and_push_changes' job.
        fs::write(
            test_repo.dir.path().join("new-file.txt"),
            "content to be staged",
        )
        .unwrap();

        let _ = stage_and_push_changes(
            &test_repo.repo,
            "Test commit",
            "master",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        );

        std::thread::sleep(Duration::from_millis(1));

        // Verify a new commit was created with the expected message
        let head = test_repo.repo.head().unwrap();
        let commit = head.peel_to_commit().unwrap();
        assert_eq!(commit.message().unwrap(), "Test commit");
    }

    #[test]
    fn test_stage_and_push_changes_non_master_branch() {
        // Regression: the push refspec and fast-forward ref were hardcoded to
        // master, so a configured observe_branch other than master was silently
        // ignored. This test commits on `develop` and asserts the bare remote
        // receives the commit on refs/heads/develop.
        let dir = TempDir::new().unwrap();
        let run = |args: &[&str]| {
            Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap_or_else(|_| panic!("git {:?} failed", args));
        };

        run(&["init"]);
        run(&["checkout", "-b", "develop"]);
        run(&["config", "user.name", "test"]);
        run(&["config", "user.email", "test@example.com"]);
        fs::write(dir.path().join("README.md"), "# Test").unwrap();
        run(&["add", "."]);
        run(&["commit", "-m", "init", "-n"]);

        // Bare remote
        let bare = TempDir::new().unwrap();
        Command::new("git")
            .args(["init", "--bare"])
            .current_dir(bare.path())
            .output()
            .unwrap();
        run(&["remote", "add", "origin", bare.path().to_str().unwrap()]);
        run(&["push", "origin", "develop"]);

        let repo = Repository::open(dir.path()).unwrap();

        // A new change in the working tree that needs to be committed and pushed.
        fs::write(dir.path().join("new.txt"), "content").unwrap();

        stage_and_push_changes(
            &repo,
            "commit on develop",
            "develop",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        )
        .expect("push to develop should succeed");

        // The bare remote must have the commit on refs/heads/develop.
        let bare_repo = Repository::open_bare(bare.path()).unwrap();
        let develop_ref = bare_repo
            .find_reference("refs/heads/develop")
            .expect("develop branch should exist on remote");
        let commit = develop_ref.peel_to_commit().unwrap();
        assert_eq!(commit.message().unwrap(), "commit on develop");
    }

    #[test]
    fn test_clone_or_update_repo_new() {
        // Setup source repository
        let source_repo = TestRepo::new();
        source_repo.add_and_commit_file("test.txt", "test content", "Add test file");

        // Create bare repository
        let bare_dir = source_repo.create_bare_clone();

        // Create target directory and clone
        let target_dir = TempDir::new().unwrap();
        let repo_url = format!("file://{}", bare_dir.path().to_str().unwrap());

        // Attempt clone
        fs::remove_dir_all(target_dir.path()).unwrap();
        let _ = clone_or_update_repo(
            &repo_url,
            target_dir.path().to_path_buf(),
            "master",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        );

        std::thread::sleep(Duration::from_millis(1));

        // Verify clone
        assert!(
            target_dir.path().join(".git").exists(),
            "Should create .git directory"
        );
        assert!(
            target_dir.path().join("test.txt").exists(),
            "Should clone repository content"
        );
        let content = fs::read_to_string(target_dir.path().join("test.txt")).unwrap();
        assert_eq!(
            content, "test content",
            "Cloned content should match source"
        );
        fs::remove_dir_all(target_dir.path()).unwrap();
    }

    #[test]
    fn test_clone_or_update_repo_existing() {
        // Setup source repository
        let source_repo = TestRepo::new();
        source_repo.add_and_commit_file("initial.txt", "initial content", "Initial file");

        // Create bare repository and target
        let bare_dir = source_repo.create_bare_clone();
        let target_dir = TempDir::new().unwrap();
        fs::remove_dir_all(target_dir.path()).unwrap();
        let repo_url = format!("file://{}", bare_dir.path().to_str().unwrap());

        // Initial clone
        clone_or_update_repo(
            &repo_url,
            target_dir.path().to_path_buf(),
            "master",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        )
        .unwrap();

        // Add new content to source and push
        source_repo.add_and_commit_file("new.txt", "new content", "Add new file");
        TestRepo::git_command(&["push", "origin", "master"], &source_repo.dir);

        // Update existing clone
        let _ = clone_or_update_repo(
            &repo_url,
            target_dir.path().to_path_buf(),
            "master",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        );

        // Verify update
        assert!(
            target_dir.path().join("new.txt").exists(),
            "Should update with new content"
        );
        let content = fs::read_to_string(target_dir.path().join("new.txt")).unwrap();
        assert_eq!(
            content, "new content",
            "Updated content should match source"
        );
        fs::remove_dir_all(target_dir.path()).unwrap();
    }

    #[test]
    fn test_clone_or_update_repo_invalid_url() {
        let target_dir = TempDir::new().unwrap();
        let result = clone_or_update_repo(
            "file:///nonexistent/repo",
            target_dir.path().to_path_buf(),
            "master",
            "aHR0cHM6Ly93d3cueW91dHViZS5jb20vd2F0Y2g/dj1kUXc0dzlXZ1hjUQ==",
        );
        assert!(result.is_err(), "Should fail with invalid repository URL");
    }

    #[test]
    fn test_get_latest_commit() {
        let temp_dir = TempDir::new().unwrap();
        let repo_path = temp_dir.path();

        // Initialize a new git repository
        let repo = Repository::init(repo_path).unwrap();

        // Add user name and email
        repo.config()
            .unwrap()
            .set_str("user.name", "Test User")
            .unwrap();
        repo.config()
            .unwrap()
            .set_str("user.email", "test_username@test.com")
            .unwrap();

        // Add origin remote
        let origin_url = format!("file://{}", temp_dir.path().to_str().unwrap());
        let _origin = repo.remote("origin", &origin_url).unwrap();

        // Create empty master branch
        let file_path = repo_path.join("test.txt");
        fs::write(&file_path, "test").unwrap();

        let mut index = repo.index().unwrap();
        index.add_path(Path::new("test.txt")).unwrap();

        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let sig = repo.signature().unwrap();
        let commit_oid = repo
            .commit(Some("HEAD"), &sig, &sig, "Test commit", &tree, &[])
            .unwrap();

        // Set HEAD to point to master
        repo.set_head("refs/heads/master").unwrap();

        // Create the remote reference manually
        repo.reference(
            "refs/remotes/origin/master",
            commit_oid,
            true,
            "create remote master reference",
        )
        .unwrap();

        let short_commit_id = get_latest_commit(repo_path, "master", "short").unwrap();
        let long_commit_id = get_latest_commit(repo_path, "master", "long").unwrap();

        println!("Short commit ID: {}", short_commit_id);
        println!("Long commit ID: {}", long_commit_id);

        assert_eq!(
            short_commit_id.len(),
            7,
            "Short commit ID should be 7 characters long"
        );
        assert_eq!(
            long_commit_id.len(),
            40,
            "Long commit ID should be 40 characters long"
        );
    }

    const KEY: &str = "unused-for-file-urls";

    fn head_sha(dir: &Path) -> String {
        let repo = Repository::open(dir).unwrap();
        let commit = repo.head().unwrap().peel_to_commit().unwrap();
        commit.id().to_string()
    }

    /// Source repository, its bare remote, and a path for the operator's clone.
    fn remote_with_clone_path() -> (TestRepo, TempDir, TempDir, String) {
        let source = TestRepo::new();
        let bare = source.create_bare_clone();
        let cache = TempDir::new().unwrap();
        let url = format!("file://{}", bare.path().to_str().unwrap());
        (source, bare, cache, url)
    }

    #[test]
    fn test_sync_follows_force_pushed_branch() {
        let (source, _bare, cache, url) = remote_with_clone_path();
        let clone = cache.path().join("clone");
        source.add_and_commit_file("a.txt", "a", "will be rewritten");
        TestRepo::git_command(&["push", "origin", "master"], &source.dir);
        clone_or_update_repo(&url, clone.clone(), "master", KEY).unwrap();

        TestRepo::git_command(&["reset", "--hard", "HEAD~1"], &source.dir);
        source.add_and_commit_file("b.txt", "b", "rewritten");
        TestRepo::git_command(&["push", "--force", "origin", "master"], &source.dir);
        clone_or_update_repo(&url, clone.clone(), "master", KEY).unwrap();

        assert_eq!(head_sha(&clone), head_sha(source.dir.path()));
        assert!(clone.join("b.txt").exists());
        assert!(!clone.join("a.txt").exists());
    }

    #[test]
    fn test_first_clone_checks_out_the_observed_branch() {
        let (source, _bare, cache, url) = remote_with_clone_path();
        let clone = cache.path().join("clone");
        TestRepo::git_command(&["checkout", "-b", "develop"], &source.dir);
        source.add_and_commit_file("develop.txt", "x", "only on develop");
        TestRepo::git_command(&["push", "origin", "develop"], &source.dir);

        clone_or_update_repo(&url, clone.clone(), "develop", KEY).unwrap();

        assert!(clone.join("develop.txt").exists());
        assert_eq!(
            get_latest_commit(&clone, "develop", "long").unwrap(),
            head_sha(source.dir.path())
        );
    }

    #[test]
    fn test_changed_repository_url_replaces_the_cached_clone() {
        let (_first, _bare1, cache, url1) = remote_with_clone_path();
        let (second, _bare2, _cache2, url2) = remote_with_clone_path();
        second.add_and_commit_file("second.txt", "2", "second repo");
        TestRepo::git_command(&["push", "origin", "master"], &second.dir);

        let clone = cache.path().join("clone");
        clone_or_update_repo(&url1, clone.clone(), "master", KEY).unwrap();
        clone_or_update_repo(&url2, clone.clone(), "master", KEY).unwrap();

        assert!(clone.join("second.txt").exists());
    }

    #[test]
    fn test_missing_branch_is_an_error() {
        let (_source, _bare, cache, url) = remote_with_clone_path();
        let clone = cache.path().join("clone");
        assert!(clone_or_update_repo(&url, clone, "no-such-branch", KEY).is_err());
    }

    #[test]
    fn test_push_rejected_by_the_server_is_an_error() {
        use std::io::{Read, Write};

        // Smart-HTTP remote that accepts the pack but refuses the ref, which is
        // how GitHub answers a push to a protected branch.
        let (source, _bare, _cache, _url) = remote_with_clone_path();
        let old = head_sha(source.dir.path());
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let pkt = |line: &str| format!("{:04x}{line}", line.len() + 4);
        let refs = format!(
            "{}0000{}0000",
            pkt("# service=git-receive-pack\n"),
            pkt(&format!("{old} refs/heads/master\0report-status\n"))
        );
        let report = format!(
            "{}{}0000",
            pkt("unpack ok\n"),
            pkt("ng refs/heads/master protected branch hook declined\n")
        );
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_millis(300)))
                    .unwrap();
                let mut request = Vec::new();
                let mut chunk = [0; 8192];
                while let Ok(read @ 1..) = stream.read(&mut chunk) {
                    request.extend_from_slice(&chunk[..read]);
                }
                let (kind, body) = if request.starts_with(b"GET") {
                    ("advertisement", &refs)
                } else {
                    ("result", &report)
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/x-git-receive-pack-{kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });

        let url = format!("http://{address}/repo.git");
        source.repo.remote_set_url("origin", &url).unwrap();
        fs::write(source.dir.path().join("change.txt"), "x").unwrap();

        let error = stage_and_push_changes(&source.repo, "refused", "master", KEY).unwrap_err();
        assert!(
            error.message().contains("protected branch hook declined"),
            "{error}"
        );
    }

    /// git2 has no transports by default, and every other test uses `file://`,
    /// so a build that cannot reach any real remote went unnoticed for months.
    #[test]
    fn test_ssh_and_https_transports_are_compiled_in() {
        let cache = TempDir::new().unwrap();
        for scheme in ["ssh://git@", "https://"] {
            let url = format!("{scheme}127.0.0.1:1/org/repo.git");
            let error = clone_or_update_repo(&url, cache.path().join("clone"), "master", KEY)
                .err()
                .expect("nothing listens on port 1");
            assert!(
                !error.message().contains("unsupported URL protocol"),
                "{url}: {error}"
            );
        }
    }
}
