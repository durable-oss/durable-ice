//! Loading stylesheets from files, where `include` has a sandbox to read.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use durable_ice_style::{Color, State, StyleError, Stylesheet};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn include_reads_a_sibling_file() {
    let dir = scratch("include_sibling");
    fs::write(dir.join("accent.trongo"), r#""teal-500""#).unwrap();
    fs::write(
        dir.join("sheet.trongo"),
        r#"{:button {:uno (str "bg-" (include "accent.trongo"))}}"#,
    )
    .unwrap();

    let sheet = Stylesheet::from_trongo_file(dir.join("sheet.trongo")).unwrap();
    assert_eq!(
        sheet.resolve("button", None, State::Idle).background,
        Some(Color::parse("teal-500").unwrap())
    );
}

#[test]
fn include_cannot_leave_the_directory() {
    let dir = scratch("include_escape");
    let inner = dir.join("inner");
    fs::create_dir_all(&inner).unwrap();
    fs::write(dir.join("secret.trongo"), r#"{}"#).unwrap();
    fs::write(
        inner.join("sheet.trongo"),
        r#"(include "../secret.trongo")"#,
    )
    .unwrap();

    let err = Stylesheet::from_trongo_file(inner.join("sheet.trongo")).unwrap_err();
    assert!(matches!(err, StyleError::Trongo(_)), "{err:?}");
}

#[test]
fn source_without_a_file_has_no_filesystem() {
    let err = Stylesheet::from_trongo(r#"(include "anything.trongo")"#).unwrap_err();
    assert!(matches!(err, StyleError::Trongo(_)), "{err:?}");
}

#[test]
fn a_missing_file_is_an_error() {
    let err = Stylesheet::from_trongo_file("/nonexistent/sheet.trongo").unwrap_err();
    assert!(err.to_string().contains("nonexistent"), "{err}");
}

#[test]
fn evaluation_errors_are_reported() {
    assert!(Stylesheet::from_trongo("(").is_err());
    assert!(Stylesheet::from_trongo("[1 2 3]").is_err());
}
