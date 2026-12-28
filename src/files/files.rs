use anyhow::{Context, Error, anyhow, bail};
use serde_norway::Value;
use std::fs;

use tracing::info;

/// Split an image reference into repository and tag. A `:` before the last `/`
/// belongs to the registry port, and any digest is dropped.
pub fn split_image(image: &str) -> (&str, Option<&str>) {
    let image = image.split_once('@').map_or(image, |(name, _)| name);
    match image.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => (repository, Some(tag)),
        _ => (image, None),
    }
}

/// Whether `image` is `image_name`, with or without a leading registry host.
/// Only whole path segments match, so `org/app` does not match `org/app-worker`.
pub fn image_matches(image: &str, image_name: &str) -> bool {
    let (repository, _) = split_image(image);
    repository
        .strip_suffix(image_name)
        .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('/'))
}

/// The manifest is edited as plain YAML instead of a typed `Deployment`, which
/// would silently drop any field unknown to the bundled Kubernetes API version.
fn read_manifest(file_path: &str) -> Result<Value, Error> {
    let content = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read deployment file {file_path}"))?;
    let manifest: Value = serde_norway::from_str(&content)
        .with_context(|| format!("Failed to parse {file_path} as a single YAML document"))?;

    if manifest.get("kind").and_then(Value::as_str) != Some("Deployment") {
        bail!("{file_path} is not a Kubernetes Deployment");
    }
    Ok(manifest)
}

/// The `image` fields of every container that runs `image_name`.
fn tracked_images<'a>(
    manifest: &'a mut Value,
    file_path: &str,
    image_name: &str,
) -> Result<Vec<&'a mut Value>, Error> {
    let images: Vec<_> = ["spec", "template", "spec", "containers"]
        .iter()
        .try_fold(manifest, |value, key| value.get_mut(key))
        .and_then(Value::as_sequence_mut)
        .into_iter()
        .flatten()
        .filter_map(|container| container.get_mut("image"))
        .filter(|image| image.as_str().is_some_and(|i| image_matches(i, image_name)))
        .collect();

    if images.is_empty() {
        return Err(anyhow!(
            "No container in {file_path} references image '{image_name}'; check gitops.operator.image_name"
        ));
    }
    Ok(images)
}

fn has_tag(image: &Value, tag: &str) -> bool {
    image
        .as_str()
        .is_some_and(|image| split_image(image).1 == Some(tag))
}

/// Whether any container running `image_name` is not yet at `new_sha`.
pub fn needs_patching(file_path: &str, image_name: &str, new_sha: &str) -> Result<bool, Error> {
    info!("Comparing deployment file: {}", file_path);
    let mut manifest = read_manifest(file_path)?;
    let images = tracked_images(&mut manifest, file_path, image_name)?;
    Ok(images.iter().any(|image| !has_tag(image, new_sha)))
}

/// Return the image tag currently set on the first container running
/// `image_name`. Used to report the previous SHA (`from_sha`) when reconciling.
pub fn current_image_tag(file_path: &str, image_name: &str) -> Result<Option<String>, Error> {
    let mut manifest = read_manifest(file_path)?;
    let images = tracked_images(&mut manifest, file_path, image_name)?;
    Ok(images
        .first()
        .and_then(|image| image.as_str())
        .and_then(|image| split_image(image).1)
        .map(str::to_string))
}

/// Point every container running `image_name` at `new_sha`. Only the tag
/// changes: the registry and repository written in the manifest are kept.
#[tracing::instrument(name = "patch_deployment", skip(), fields())]
pub fn patch_deployment(file_path: &str, image_name: &str, new_sha: &str) -> Result<(), Error> {
    info!("Patching image tag in deployment file: {}", file_path);
    let mut manifest = read_manifest(file_path)?;

    let mut patched = false;
    for image in tracked_images(&mut manifest, file_path, image_name)? {
        if has_tag(image, new_sha) {
            continue;
        }
        let repository = split_image(image.as_str().unwrap_or_default()).0;
        *image = Value::String(format!("{repository}:{new_sha}"));
        patched = true;
    }
    if !patched {
        bail!("Image tag {new_sha} is already up to date");
    }

    let updated_yaml =
        serde_norway::to_string(&manifest).context("Failed to serialize updated deployment")?;

    fs::write(file_path, updated_yaml).context("Failed to write updated YAML back to file")
}
