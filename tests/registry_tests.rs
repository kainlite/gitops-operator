#[cfg(test)]
mod tests {
    use gitops_operator::registry::*;

    use serde_json::json;
    use tracing_subscriber::{EnvFilter, fmt};
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path, query_param},
    };

    #[test]
    fn test_extract_auth_from_dockerconfig_exact_url_match() {
        // Docker Hub stores credentials under the full URL key
        let config = r#"{"auths":{"https://index.docker.io/v1/":{"auth":"ZG9ja2VyOnNlY3JldA=="}}}"#;
        let auth = extract_auth_from_dockerconfig(config, "https://index.docker.io/v1/").unwrap();
        assert_eq!(auth, "Basic ZG9ja2VyOnNlY3JldA==");
    }

    #[test]
    fn test_extract_auth_from_dockerconfig_falls_back_to_bare_host() {
        // GHCR (and most non-Docker-Hub registries) store creds under the bare hostname
        let config = r#"{"auths":{"ghcr.io":{"auth":"a2FpbmxpdGU6dG9rZW4="}}}"#;
        let auth = extract_auth_from_dockerconfig(config, "https://ghcr.io").unwrap();
        assert_eq!(auth, "Basic a2FpbmxpdGU6dG9rZW4=");
    }

    #[test]
    fn test_extract_auth_from_dockerconfig_handles_trailing_slash() {
        let config = r#"{"auths":{"ghcr.io":{"auth":"a2FpbmxpdGU6dG9rZW4="}}}"#;
        let auth = extract_auth_from_dockerconfig(config, "https://ghcr.io/").unwrap();
        assert_eq!(auth, "Basic a2FpbmxpdGU6dG9rZW4=");
    }

    #[test]
    fn test_extract_auth_from_dockerconfig_no_match_errors() {
        let config = r#"{"auths":{"other.registry.io":{"auth":"abc"}}}"#;
        let result = extract_auth_from_dockerconfig(config, "https://ghcr.io");
        assert!(result.is_err());
    }

    // Initialize logging for tests
    fn init_logging() {
        let _ = fmt()
            .with_env_filter(
                EnvFilter::from_default_env()
                    .add_directive("registry_tests=debug".parse().unwrap())
                    .add_directive("warn".parse().unwrap()),
            )
            .try_init();
    }

    async fn setup_auth_mock(mock_server: &MockServer) {
        Mock::given(method("GET"))
            .and(path("/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "token": "mock-token",
                "expires_in": 300
            })))
            .mount(mock_server)
            .await;
    }

    #[tokio::test]
    async fn test_check_image_success() {
        init_logging();
        let mock_server = MockServer::start().await;
        tracing::info!("Mock server started at: {}", mock_server.uri());

        // Setup auth challenge response
        Mock::given(method("HEAD"))
            .and(path("/v2/test/image/manifests/latest"))
            .respond_with(ResponseTemplate::new(200)
                .insert_header(
                    "www-authenticate",
                    format!(
                        r#"Bearer realm="{}/token",service="registry.test.com",scope="repository:test/image:pull""#,
                        mock_server.uri()
                    ),
                ))
            .mount(&mock_server)
            .await;

        // Setup auth token response
        setup_auth_mock(&mock_server).await;

        // Setup successful manifest check
        Mock::given(method("HEAD"))
            .and(path("/v2/test/image/manifests/latest"))
            .and(header("authorization", "Bearer mock-token"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&mock_server)
            .await;

        let registry_url = format!("{}/v2", mock_server.uri());
        tracing::debug!("Using registry URL: {}", registry_url);

        let checker = RegistryChecker::new(registry_url, Some("Basic dXNlcjpwYXNz".to_string()))
            .await
            .unwrap();

        let result = checker.check_image("test/image", "latest").await;
        tracing::debug!("Check image result: {:?}", result);
        assert!(!result.unwrap());
    }

    #[tokio::test]
    async fn test_check_image_not_found() {
        init_logging();
        let mock_server = MockServer::start().await;
        tracing::info!("Mock server started at: {}", mock_server.uri());

        // Setup auth challenge response
        Mock::given(method("HEAD"))
            .and(path("/v2/test/image/manifests/nonexistent"))
            .respond_with(ResponseTemplate::new(401)
                .insert_header(
                    "www-authenticate",
                    format!(
                        r#"Bearer realm="{}/token",service="registry.test.com",scope="repository:test/image:pull""#,
                        mock_server.uri()
                    ),
                ))
            .mount(&mock_server)
            .await;

        // Setup auth token response
        setup_auth_mock(&mock_server).await;

        dbg!(&mock_server);
        // Setup 404 response for non-existent image
        Mock::given(method("HEAD"))
            .and(path("/v2/test/image/manifests/nonexistent"))
            .and(header("authorization", "Bearer mock-token"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&mock_server)
            .await;

        let registry_url = format!("{}/v2", mock_server.uri());
        tracing::debug!("Using registry URL: {}", registry_url);
        dbg!(&registry_url);

        let checker = RegistryChecker::new(registry_url, Some("Basic dXNlcjpwYXNz".to_string()))
            .await
            .unwrap();
        dbg!(&checker);

        let result = checker.check_image("test/image", "nonexistent").await;
        dbg!(&result);
        tracing::debug!("Check image result: {:?}", result);
        assert!(!result.unwrap());
    }

    #[tokio::test]
    async fn test_invalid_auth_token() {
        init_logging();
        let mock_server = MockServer::start().await;
        tracing::info!("Mock server started at: {}", mock_server.uri());

        // Setup failed auth response
        Mock::given(method("HEAD"))
            .and(path("/v2/test/image/manifests/latest"))
            .respond_with(
                ResponseTemplate::new(401)
                    .insert_header("www-authenticate", "Basic realm=\"Registry\""),
            )
            .mount(&mock_server)
            .await;

        let registry_url = format!("{}/v2", mock_server.uri());
        tracing::debug!("Using registry URL: {}", registry_url);

        let checker = RegistryChecker::new(registry_url, Some("Basic invalid_token".to_string()))
            .await
            .unwrap();

        let result = checker.check_image("test/image", "latest").await;
        tracing::debug!("Check image result: {:?}", result);

        assert!(!result.unwrap());
    }

    #[test]
    fn test_auth_challenge_from_header() {
        // Test successful parsing
        let header = r#"Bearer realm="https://auth.docker.io/token",service="registry.docker.io",scope="repository:test/image:pull""#;
        let challenge = AuthChallenge::from_header(header);
        assert!(challenge.is_some());

        let challenge = challenge.unwrap();
        assert_eq!(challenge.realm, "https://auth.docker.io/token");
        assert_eq!(challenge.service, "registry.docker.io");
        assert_eq!(challenge.scope, "repository:test/image:pull");

        // Test missing Bearer prefix
        let header = r#"realm="https://auth.docker.io/token",service="registry.docker.io",scope="repository:test/image:pull""#;
        let challenge = AuthChallenge::from_header(header);
        assert!(challenge.is_none());

        // Test missing required field
        let header =
            r#"Bearer realm="https://auth.docker.io/token",scope="repository:test/image:pull""#;
        let challenge = AuthChallenge::from_header(header);
        assert!(challenge.is_none());

        // Test malformed header
        let header = r#"Bearer malformed_content"#;
        let challenge = AuthChallenge::from_header(header);
        assert!(challenge.is_none());
    }

    #[tokio::test]
    async fn test_get_bearer_token_no_auth() {
        init_logging();
        let mock_server = MockServer::start().await;

        let challenge = AuthChallenge {
            realm: mock_server.uri() + "/token",
            service: "registry.test.com".to_string(),
            scope: "repository:test/image:pull".to_string(),
        };

        Mock::given(method("GET"))
            .and(path("/token"))
            .and(query_param("service", "registry.test.com"))
            .and(query_param("scope", "repository:test/image:pull"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "token": "new-token",
                "expires_in": 300
            })))
            .mount(&mock_server)
            .await;

        let checker = RegistryChecker::new(mock_server.uri(), None).await.unwrap();
        let token = checker.get_bearer_token(&challenge).await;
        assert!(token.is_ok());
        assert_eq!(token.unwrap(), "new-token");
    }

    #[tokio::test]
    async fn test_get_bearer_token_with_basic_auth() {
        init_logging();
        let mock_server = MockServer::start().await;

        let challenge = AuthChallenge {
            realm: mock_server.uri() + "/token",
            service: "registry.test.com".to_string(),
            scope: "repository:test/image:pull".to_string(),
        };

        Mock::given(method("GET"))
            .and(path("/token"))
            .and(query_param("service", "registry.test.com"))
            .and(query_param("scope", "repository:test/image:pull"))
            .and(header("authorization", "Basic dXNlcjpwYXNz"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "token": "new-token-with-auth",
                "expires_in": 300
            })))
            .mount(&mock_server)
            .await;

        let checker =
            RegistryChecker::new(mock_server.uri(), Some("Basic dXNlcjpwYXNz".to_string()))
                .await
                .unwrap();
        let token = checker.get_bearer_token(&challenge).await;
        assert!(token.is_ok());
        assert_eq!(token.unwrap(), "new-token-with-auth");
    }

    #[tokio::test]
    async fn test_check_image_ghcr_registry() {
        init_logging();
        let mock_server = MockServer::start().await;

        // GHCR returns 401 with a Bearer challenge pointing to ghcr.io/token
        Mock::given(method("HEAD"))
            .and(path("/v2/kainlite/gitops-operator/manifests/abc123"))
            .respond_with(
                ResponseTemplate::new(401).insert_header(
                    "www-authenticate",
                    format!(
                        r#"Bearer realm="{}/token",service="ghcr.io",scope="repository:kainlite/gitops-operator:pull""#,
                        mock_server.uri()
                    ),
                ),
            )
            .mount(&mock_server)
            .await;

        // Token endpoint returns a valid token
        Mock::given(method("GET"))
            .and(path("/token"))
            .and(query_param("service", "ghcr.io"))
            .and(query_param(
                "scope",
                "repository:kainlite/gitops-operator:pull",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "token": "ghcr-bearer-token",
                "expires_in": 300
            })))
            .mount(&mock_server)
            .await;

        // Second request with bearer token succeeds
        Mock::given(method("HEAD"))
            .and(path("/v2/kainlite/gitops-operator/manifests/abc123"))
            .and(header("authorization", "Bearer ghcr-bearer-token"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&mock_server)
            .await;

        let checker =
            RegistryChecker::new(mock_server.uri(), Some("Basic dXNlcjpwYXNz".to_string()))
                .await
                .unwrap();

        let result = checker
            .check_image("kainlite/gitops-operator", "abc123")
            .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_check_image_ghcr_not_found() {
        init_logging();
        let mock_server = MockServer::start().await;

        // GHCR returns 401 with a Bearer challenge
        Mock::given(method("HEAD"))
            .and(path(
                "/v2/kainlite/gitops-operator/manifests/nonexistent-sha",
            ))
            .respond_with(
                ResponseTemplate::new(401).insert_header(
                    "www-authenticate",
                    format!(
                        r#"Bearer realm="{}/token",service="ghcr.io",scope="repository:kainlite/gitops-operator:pull""#,
                        mock_server.uri()
                    ),
                ),
            )
            .mount(&mock_server)
            .await;

        // Token endpoint returns a valid token
        Mock::given(method("GET"))
            .and(path("/token"))
            .and(query_param("service", "ghcr.io"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "token": "ghcr-bearer-token",
                "expires_in": 300
            })))
            .mount(&mock_server)
            .await;

        // Second request with bearer token returns 404
        Mock::given(method("HEAD"))
            .and(path(
                "/v2/kainlite/gitops-operator/manifests/nonexistent-sha",
            ))
            .and(header("authorization", "Bearer ghcr-bearer-token"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&mock_server)
            .await;

        let checker =
            RegistryChecker::new(mock_server.uri(), Some("Basic dXNlcjpwYXNz".to_string()))
                .await
                .unwrap();

        let result = checker
            .check_image("kainlite/gitops-operator", "nonexistent-sha")
            .await;
        assert!(result.is_ok());
        assert!(!result.unwrap());
    }

    #[tokio::test]
    async fn test_get_bearer_token_failed_auth() {
        init_logging();
        let mock_server = MockServer::start().await;

        let challenge = AuthChallenge {
            realm: mock_server.uri() + "/token",
            service: "registry.test.com".to_string(),
            scope: "repository:test/image:pull".to_string(),
        };

        Mock::given(method("GET"))
            .and(path("/token"))
            .and(query_param("service", "registry.test.com"))
            .and(query_param("scope", "repository:test/image:pull"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&mock_server)
            .await;

        let checker = RegistryChecker::new(mock_server.uri(), None).await.unwrap();
        let token = checker.get_bearer_token(&challenge).await;
        assert!(token.is_err());
    }

    /// GHCR answers 404 for a published multi-arch image unless the request
    /// accepts OCI indexes, which made every image look missing.
    #[tokio::test]
    async fn test_check_image_accepts_multi_arch_manifests() {
        let mock_server = MockServer::start().await;
        Mock::given(method("HEAD"))
            .and(path("/v2/org/app/manifests/abc123"))
            .respond_with(|request: &wiremock::Request| {
                let accepts_index = request.headers.get_all("accept").iter().any(|v| {
                    v.to_str()
                        .unwrap()
                        .contains("application/vnd.oci.image.index.v1+json")
                });
                ResponseTemplate::new(if accepts_index { 200 } else { 404 })
            })
            .mount(&mock_server)
            .await;

        let checker = RegistryChecker::new(mock_server.uri(), None).await.unwrap();
        assert!(checker.check_image("org/app", "abc123").await.unwrap());
    }

    #[tokio::test]
    async fn test_get_bearer_token_accepts_access_token_only() {
        let mock_server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "t"})))
            .mount(&mock_server)
            .await;

        let challenge = AuthChallenge {
            realm: mock_server.uri() + "/token",
            service: "s".to_string(),
            scope: "repository:org/app:pull".to_string(),
        };
        let checker = RegistryChecker::new(mock_server.uri(), None).await.unwrap();
        assert_eq!(checker.get_bearer_token(&challenge).await.unwrap(), "t");
    }

    #[test]
    fn test_registry_host() {
        assert_eq!(registry_host("https://ghcr.io"), "ghcr.io");
        assert_eq!(
            registry_host("https://index.docker.io/v1/"),
            "index.docker.io"
        );
        assert_eq!(registry_host("http://localhost:5000/"), "localhost:5000");
    }
}
