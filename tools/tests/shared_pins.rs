//! `netrunner-dev shared-pins` on copies of the two manifests that `scripts/check` gives it.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const OTHER_REVISION: &str = "3121c60b39744f8cd92e46ce3d634d7674897ebb";

fn shared_pins(root: &Path, manifests: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netrunner-dev"))
        .arg("shared-pins")
        .args(manifests)
        .current_dir(root)
        .output()
        .unwrap()
}

/// `text` with the one declaration of `package` moved to [`OTHER_REVISION`].
fn with_moved_pin(text: &str, package: &str, revision: &str) -> String {
    let declaration = text
        .lines()
        .find(|line| line.starts_with(&format!("{package} = ")))
        .unwrap();
    assert!(declaration.contains(revision), "{declaration}");
    text.replacen(
        declaration,
        &declaration.replace(revision, OTHER_REVISION),
        1,
    )
}

#[test]
fn shared_pins_refuses_a_pin_that_moved_alone_and_names_both_revisions() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let manifests = ["Cargo.toml", "tools/Cargo.toml"];
    fs::create_dir(root.join("tools")).unwrap();
    for manifest in manifests {
        fs::copy(repository.join(manifest), root.join(manifest)).unwrap();
    }
    let tools = fs::read_to_string(root.join("tools/Cargo.toml")).unwrap();
    let revision = &tools.split_once("rev = \"").unwrap().1[..40];

    let aligned = shared_pins(root, &manifests);
    let summary = String::from_utf8(aligned.stdout).unwrap();
    assert_eq!(aligned.status.code(), Some(0), "{summary}");
    assert!(summary.contains(revision), "{summary}");

    for (manifest, package) in [
        ("tools/Cargo.toml", "unfolded-dev-tools"),
        ("Cargo.toml", "wgpu-hal"),
        ("Cargo.toml", "unfolded-random"),
    ] {
        let original = fs::read_to_string(root.join(manifest)).unwrap();
        let split = with_moved_pin(&original, package, revision);
        fs::write(root.join(manifest), split).unwrap();
        let refused = shared_pins(root, &manifests);
        let report = String::from_utf8(refused.stderr).unwrap();
        assert_eq!(refused.status.code(), Some(1), "{package}: {report}");
        assert!(report.contains(revision), "{package}: {report}");
        assert!(report.contains(OTHER_REVISION), "{package}: {report}");
        fs::write(root.join(manifest), original).unwrap();
    }
}

#[test]
fn shared_pins_without_a_manifest_is_a_usage_error() {
    let none = shared_pins(Path::new("."), &[]);
    assert_eq!(none.status.code(), Some(2));
}
