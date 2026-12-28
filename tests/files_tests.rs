#[cfg(test)]
mod tests {
    use gitops_operator::files::{
        current_image_tag, image_matches, needs_patching, patch_deployment, split_image,
    };
    use std::fs;
    use tempfile::TempDir;

    fn create_test_deployment(image: &str) -> String {
        format!(
            r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: test-app
  namespace: default
  annotations:
    gitops.operator.enabled: "true"
    gitops.operator.app_repository: "https://github.com/org/app"
    gitops.operator.manifest_repository: "https://github.com/org/manifests"
    gitops.operator.image_name: "test-image"
    gitops.operator.deployment_path: "deployments/app.yaml"
spec:
  template:
    spec:
      containers:
      - name: test-container
        image: {}"#,
            image
        )
    }

    #[test]
    fn test_needs_patching_true() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        // Create deployment with old SHA
        let yaml_content = create_test_deployment("test-image:old-sha");
        fs::write(&file_path, yaml_content).unwrap();

        let result = needs_patching(file_path.to_str().unwrap(), "test-image", "new-sha").unwrap();

        assert!(result, "Should need patching when SHA is different");
    }

    #[test]
    fn test_needs_patching_false() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        // Create deployment with new SHA
        let yaml_content = create_test_deployment("test-image:new-sha");
        fs::write(&file_path, yaml_content).unwrap();

        let result = needs_patching(file_path.to_str().unwrap(), "test-image", "new-sha").unwrap();

        assert!(!result, "Should not need patching when SHA is the same");
    }

    #[test]
    fn test_patch_deployment_success() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        // Create deployment with old SHA (any SHA would do)
        let yaml_content = create_test_deployment("test-image:old-sha");
        fs::write(&file_path, yaml_content).unwrap();

        let result = patch_deployment(file_path.to_str().unwrap(), "test-image", "new-sha");

        assert!(result.is_ok(), "Patch should succeed");

        // Verify the file was updated correctly
        let updated_content = fs::read_to_string(&file_path).unwrap();
        assert!(
            updated_content.contains("test-image:new-sha"),
            "Image should be updated with new SHA"
        );
    }

    #[test]
    fn test_patch_deployment_already_updated() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        // Create deployment with new SHA
        let yaml_content = create_test_deployment("test-image:new-sha");
        fs::write(&file_path, yaml_content).unwrap();

        let result = patch_deployment(file_path.to_str().unwrap(), "test-image", "new-sha");

        assert!(
            result.is_err(),
            "Patch should fail when image is already updated"
        );
    }

    #[test]
    fn test_patch_deployment_invalid_yaml() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        // Create invalid YAML
        fs::write(&file_path, "invalid: - yaml: content").unwrap();

        let result = patch_deployment(file_path.to_str().unwrap(), "test-image", "new-sha");

        assert!(result.is_err(), "Patch should fail with invalid YAML");
    }

    #[test]
    fn test_patch_deployment_missing_file() {
        let result = patch_deployment("nonexistent/path/deployment.yaml", "test-image", "new-sha");

        assert!(result.is_err(), "Patch should fail with missing file");
    }

    #[test]
    fn test_patch_deployment_no_matching_container() {
        // Regression: when image_name matches no container, patch_deployment
        // used to write the file unchanged and the reconcile reported success.
        // It must now error so the result reflects a real failure.
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        let yaml_content = create_test_deployment("test-image:old-sha");
        fs::write(&file_path, yaml_content).unwrap();

        let result = patch_deployment(file_path.to_str().unwrap(), "some-other-image", "new-sha");

        assert!(
            result.is_err(),
            "Patch should fail when no container references the image"
        );

        // The file must be left untouched.
        let content = fs::read_to_string(&file_path).unwrap();
        assert!(
            content.contains("test-image:old-sha"),
            "File should be unchanged when nothing matched"
        );
    }

    #[test]
    fn test_current_image_tag_found() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        let yaml_content = create_test_deployment("test-image:abc1234");
        fs::write(&file_path, yaml_content).unwrap();

        let tag = current_image_tag(file_path.to_str().unwrap(), "test-image").unwrap();
        assert_eq!(tag, Some("abc1234".to_string()));
    }

    #[test]
    fn test_current_image_tag_no_match() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        let yaml_content = create_test_deployment("test-image:abc1234");
        fs::write(&file_path, yaml_content).unwrap();

        assert!(current_image_tag(file_path.to_str().unwrap(), "nonexistent").is_err());
    }

    #[test]
    fn test_patch_deployment_multi_container_patches_only_target() {
        // Issue #8: in a multi-container pod, only the container whose image
        // matches image_name should be patched; sidecars must be left alone.
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("deployment.yaml");

        let yaml = r#"apiVersion: apps/v1
kind: Deployment
metadata:
  name: multi
  namespace: default
spec:
  template:
    spec:
      containers:
      - name: sidecar
        image: fluentd:v1.16
      - name: app
        image: ghcr.io/org/app:old-sha
"#;
        fs::write(&file_path, yaml).unwrap();

        let result = patch_deployment(file_path.to_str().unwrap(), "ghcr.io/org/app", "new-sha");
        assert!(
            result.is_ok(),
            "patch should succeed for the matching container"
        );

        let updated = fs::read_to_string(&file_path).unwrap();
        assert!(
            updated.contains("ghcr.io/org/app:new-sha"),
            "target container should be updated"
        );
        assert!(
            updated.contains("fluentd:v1.16"),
            "sidecar container must be left unchanged"
        );
    }

    fn write_manifest(content: &str) -> (TempDir, String) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("deployment.yaml");
        fs::write(&path, content).unwrap();
        let path = path.to_str().unwrap().to_string();
        (dir, path)
    }

    /// The manifests of the deployments the operator manages in production must
    /// change in the image tag and nowhere else.
    #[test]
    fn test_patch_production_manifests_only_changes_the_tag() {
        let new_sha = "0123456789abcdef0123456789abcdef01234567";
        for (manifest, image_name, old_image) in [
            (
                include_str!("fixtures/gitops-operator-deployment.yaml"),
                "ghcr.io/kainlite/gitops-operator",
                "ghcr.io/kainlite/gitops-operator:ed55fd2cd4563beae6c9d65d0780b06d7aca5b17",
            ),
            // Without registry_secret_url the operator only knows the bare name.
            (
                include_str!("fixtures/gitops-operator-deployment.yaml"),
                "kainlite/gitops-operator",
                "ghcr.io/kainlite/gitops-operator:ed55fd2cd4563beae6c9d65d0780b06d7aca5b17",
            ),
            (
                include_str!("fixtures/tr-deployment.yaml"),
                "ghcr.io/kainlite/tr",
                "ghcr.io/kainlite/tr:4d7635680f38be7c2c056bbee859e3b432dc59ef",
            ),
        ] {
            let (_dir, path) = write_manifest(manifest);
            assert!(needs_patching(&path, image_name, new_sha).unwrap());
            patch_deployment(&path, image_name, new_sha).unwrap();

            let new_image = format!("{}:{new_sha}", split_image(old_image).0);
            assert!(manifest.contains(old_image));
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                manifest.replace(old_image, &new_image)
            );
            assert!(!needs_patching(&path, image_name, new_sha).unwrap());
        }
    }

    #[test]
    fn test_patch_keeps_fields_unknown_to_the_kubernetes_types() {
        let (_dir, path) = write_manifest(&create_test_deployment(
            "test-image:old\n        someFutureField: keep-me",
        ));
        patch_deployment(&path, "test-image", "new").unwrap();
        let updated = fs::read_to_string(&path).unwrap();
        assert!(updated.contains("test-image:new"), "{updated}");
        assert!(updated.contains("someFutureField: keep-me"), "{updated}");
    }

    #[test]
    fn test_patch_ignores_containers_with_a_similar_image_name() {
        let manifest = r#"apiVersion: apps/v1
kind: Deployment
spec:
  template:
    spec:
      containers:
      - name: worker
        image: ghcr.io/org/app-worker:new
      - name: app
        image: ghcr.io/org/app:old
"#;
        let (_dir, path) = write_manifest(manifest);
        // The worker already carrying the tag must not hide the outdated app.
        assert!(needs_patching(&path, "ghcr.io/org/app", "new").unwrap());
        patch_deployment(&path, "ghcr.io/org/app", "new").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            manifest.replace("org/app:old", "org/app:new")
        );
    }

    #[test]
    fn test_needs_patching_reports_unusable_manifests() {
        assert!(needs_patching("nonexistent.yaml", "test-image", "new").is_err());

        let (_dir, path) = write_manifest("kind: Service\n");
        assert!(needs_patching(&path, "test-image", "new").is_err());

        let (_dir, path) = write_manifest(&create_test_deployment("other:old"));
        assert!(needs_patching(&path, "test-image", "new").is_err());
    }

    #[test]
    fn test_split_image() {
        assert_eq!(split_image("app"), ("app", None));
        assert_eq!(split_image("org/app:v1"), ("org/app", Some("v1")));
        assert_eq!(split_image("host:5000/app"), ("host:5000/app", None));
        assert_eq!(
            split_image("host:5000/app:v1"),
            ("host:5000/app", Some("v1"))
        );
        assert_eq!(split_image("app:v1@sha256:abcd"), ("app", Some("v1")));
    }

    #[test]
    fn test_image_matches_whole_path_segments() {
        assert!(image_matches("ghcr.io/org/app:v1", "org/app"));
        assert!(image_matches("org/app", "org/app"));
        assert!(!image_matches("ghcr.io/org/app-worker:v1", "org/app"));
        assert!(!image_matches("ghcr.io/my-org/app:v1", "org/app"));
        assert!(!image_matches("org/app:v1", "ghcr.io/org/app"));
    }
}
