use std::fs;
use std::path::{Path, PathBuf};

use crate::output::{validate_svg, write_svg};

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const SVG_ROOT_OPEN: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"";
const ROOT_ATTRS: &str = "width=\"450\" height=\"195\" viewBox=\"0 0 450 195\"";
const VALID_SVG: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="450" height="195" viewBox="0 0 450 195">
<rect width="450" height="195" fill="#ffffff"/>
</svg>
"##;

fn svg_root(attributes: &str, body: &str) -> String {
    format!("{XML_DECL}{SVG_ROOT_OPEN} {attributes}>{body}</svg>\n")
}

fn entry_names(directory: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    names
}

fn assert_no_temporary_files(directory: &Path) {
    let mut leftovers = Vec::new();
    for name in entry_names(directory) {
        if name.starts_with(".statforge-") && name.ends_with(".tmp") {
            leftovers.push(name);
        }
    }
    assert!(
        leftovers.is_empty(),
        "temporary files left behind: {leftovers:?}"
    );
}

#[cfg(unix)]
fn file_inode(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;

    fs::metadata(path).unwrap().ino()
}

#[cfg(unix)]
fn try_create_file_symlink(original: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(original, link).expect("create test symlink");
    true
}

#[cfg(windows)]
fn try_create_file_symlink(original: &Path, link: &Path) -> bool {
    std::os::windows::fs::symlink_file(original, link).is_ok()
}

#[test]
fn writes_svg_to_new_file_without_temporary_leftovers() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("stats.svg");

    assert!(write_svg(&output, VALID_SVG, false).is_ok());

    assert_eq!(fs::read(&output).unwrap().as_slice(), VALID_SVG.as_bytes());
    assert_eq!(entry_names(dir.path()), vec!["stats.svg".to_owned()]);
    assert_no_temporary_files(dir.path());
}

#[test]
fn accepts_svg_extension_case_insensitively() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("Stats.SVG");

    assert!(write_svg(&output, VALID_SVG, false).is_ok());

    assert_eq!(fs::read(&output).unwrap().as_slice(), VALID_SVG.as_bytes());
    assert_no_temporary_files(dir.path());
}

#[test]
fn rejects_dash_and_non_svg_output_paths() {
    let dir = tempfile::tempdir().unwrap();
    let rejected = [
        PathBuf::from("-"),
        dir.path().join("card.txt"),
        dir.path().join("card"),
        dir.path().join("card.svg.tmp"),
    ];

    for path in &rejected {
        assert!(write_svg(path, VALID_SVG, false).is_err());
    }

    assert!(entry_names(dir.path()).is_empty());
    assert_no_temporary_files(dir.path());
}

#[test]
fn refuses_to_overwrite_existing_file_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("stats.svg");
    fs::write(&output, b"previous").unwrap();

    assert!(write_svg(&output, VALID_SVG, false).is_err());

    assert_eq!(
        fs::read(&output).unwrap().as_slice(),
        b"previous".as_slice()
    );
    assert_eq!(entry_names(dir.path()), vec!["stats.svg".to_owned()]);
    assert_no_temporary_files(dir.path());
}

#[test]
fn force_atomically_replaces_existing_file_and_cleans_temp_files() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("stats.svg");
    fs::write(&output, b"previous").unwrap();

    #[cfg(unix)]
    let previous_inode = file_inode(&output);

    assert!(write_svg(&output, VALID_SVG, true).is_ok());

    assert_eq!(fs::read(&output).unwrap().as_slice(), VALID_SVG.as_bytes());

    #[cfg(unix)]
    assert_ne!(
        file_inode(&output),
        previous_inode,
        "forced replacement must rename"
    );

    assert_eq!(entry_names(dir.path()), vec!["stats.svg".to_owned()]);
    assert_no_temporary_files(dir.path());
}

#[test]
fn refuses_directory_target_even_with_force() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("stats.svg");
    fs::create_dir(&output).unwrap();
    fs::write(output.join("sentinel"), b"keep").unwrap();

    assert!(write_svg(&output, VALID_SVG, true).is_err());

    assert!(output.is_dir());
    assert_eq!(
        fs::read(output.join("sentinel")).unwrap().as_slice(),
        b"keep".as_slice()
    );
    assert_no_temporary_files(dir.path());
}

#[cfg(any(unix, windows))]
#[test]
fn refuses_symbolic_link_target_even_with_force() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original.svg");
    let output = dir.path().join("stats.svg");
    fs::write(&original, b"previous").unwrap();

    if !try_create_file_symlink(&original, &output) {
        return;
    }

    assert!(write_svg(&output, VALID_SVG, true).is_err());

    assert_eq!(
        fs::read(&original).unwrap().as_slice(),
        b"previous".as_slice()
    );
    let link_metadata = fs::symlink_metadata(&output).unwrap();
    assert!(link_metadata.file_type().is_symlink());
    assert_no_temporary_files(dir.path());
}

#[cfg(unix)]
#[test]
fn refuses_special_file_target() {
    use std::os::unix::fs::FileTypeExt;
    use std::os::unix::net::UnixListener;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("stats.svg");
    let listener = UnixListener::bind(&output).unwrap();

    let before = fs::symlink_metadata(&output).unwrap();
    assert!(before.file_type().is_socket());
    assert!(write_svg(&output, VALID_SVG, true).is_err());
    let after = fs::symlink_metadata(&output).unwrap();
    assert!(after.file_type().is_socket());
    assert_no_temporary_files(dir.path());

    drop(listener);
}

#[test]
fn missing_parent_directory_fails_without_artifacts() {
    let dir = tempfile::tempdir().unwrap();
    let missing_parent = dir.path().join("missing");
    let output = missing_parent.join("stats.svg");

    assert!(write_svg(&output, VALID_SVG, false).is_err());

    assert!(!missing_parent.exists());
    assert!(entry_names(dir.path()).is_empty());
    assert_no_temporary_files(dir.path());
}

#[test]
fn invalid_svg_leaves_no_output_and_preserves_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let invalid =
        format!("{XML_DECL}{SVG_ROOT_OPEN} {ROOT_ATTRS}><script>alert(1)</script></svg>\n");

    let new_output = dir.path().join("new.svg");
    assert!(write_svg(&new_output, invalid.as_str(), false).is_err());
    assert!(!new_output.exists());

    let existing = dir.path().join("existing.svg");
    fs::write(&existing, b"previous").unwrap();
    assert!(write_svg(&existing, invalid.as_str(), true).is_err());
    assert_eq!(
        fs::read(&existing).unwrap().as_slice(),
        b"previous".as_slice()
    );
    assert_eq!(entry_names(dir.path()), vec!["existing.svg".to_owned()]);
    assert_no_temporary_files(dir.path());
}

#[test]
fn validate_svg_accepts_valid_document_and_local_references() {
    assert!(validate_svg(VALID_SVG).is_ok());

    let document = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="450" height="195" viewBox="0 0 450 195">
<defs>
<linearGradient id="card-bg">
<stop offset="0" stop-color="#ffffff"/>
</linearGradient>
</defs>
<style>.label{fill:#222222;font-family:system-ui,sans-serif;}</style>
<rect width="450" height="195" fill="url(#card-bg)"/>
<text class="label">Hello</text>
</svg>
"##;

    assert!(validate_svg(document).is_ok());
}

#[test]
fn validate_svg_rejects_malformed_or_unsafe_documents() {
    let missing_declaration = VALID_SVG.split_once('\n').unwrap().1.to_owned();
    let invalid_documents = [
        ("empty", String::new()),
        ("utf8 bom", format!("\u{feff}{VALID_SVG}")),
        ("missing declaration", missing_declaration),
        ("malformed xml", svg_root(ROOT_ATTRS, "<g>")),
        ("wrong root", format!("{XML_DECL}<not-svg/>\n")),
        (
            "wrong namespace",
            format!("{XML_DECL}<svg xmlns=\"x\" {ROOT_ATTRS}/>\n"),
        ),
        (
            "missing viewBox",
            svg_root("width=\"450\" height=\"195\"", ""),
        ),
        (
            "width low",
            svg_root("width=\"99\" height=\"195\" viewBox=\"0 0 450 195\"", ""),
        ),
        (
            "height high",
            svg_root("width=\"450\" height=\"1201\" viewBox=\"0 0 450 195\"", ""),
        ),
        (
            "invalid viewBox",
            svg_root("width=\"450\" height=\"195\" viewBox=\"0 0 450\"", ""),
        ),
        ("script element", svg_root(ROOT_ATTRS, "<script/>")),
        ("image element", svg_root(ROOT_ATTRS, "<image/>")),
        (
            "foreignObject element",
            svg_root(ROOT_ATTRS, "<foreignObject/>"),
        ),
        ("external href", svg_root(ROOT_ATTRS, "<a href=\"x\">x</a>")),
        (
            "external fill",
            svg_root(ROOT_ATTRS, "<rect fill=\"url(http://x)\"/>"),
        ),
        (
            "unsafe style",
            svg_root(ROOT_ATTRS, "<style>@import url(x);</style>"),
        ),
        (
            "event attribute",
            svg_root(ROOT_ATTRS, "<rect onclick=\"x\"/>"),
        ),
        ("doctype", format!("{XML_DECL}<!DOCTYPE svg>\n")),
        ("processing instruction", format!("{XML_DECL}<?pi data?>\n")),
        (
            "control character",
            svg_root(ROOT_ATTRS, "<text>bad\u{0001}text</text>"),
        ),
    ];

    for (label, document) in invalid_documents {
        assert!(
            validate_svg(document.as_str()).is_err(),
            "validator accepted {label}"
        );
    }
}
