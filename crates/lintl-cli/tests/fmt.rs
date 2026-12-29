//! The `lintl fmt` CLI contract (architecture §8.6): stdout by default,
//! `--write` in place, `--check` a CI gate, parse errors refused untouched.

use std::fs;
use std::path::PathBuf;

const UNFORMATTED: &str =
    "<?php\nreturn <div class=\"card\"><h2>{$title}</h2><p>Hello</p></div>;\n";
const FORMATTED: &str =
    "<?php\nreturn <div class=\"card\">\n    <h2>{$title}</h2>\n    <p>Hello</p>\n  </div>;\n";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lintl-fmt-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("creates scratch dir");
    dir
}

fn run_cli(argv: &[&str]) -> (i32, String, String) {
    let invocation: Vec<String> = argv.iter().copied().map(String::from).collect();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = lintl_cli::run(&invocation, &mut stdout, &mut stderr).expect("arguments parse");
    (
        code,
        String::from_utf8(stdout).expect("stdout is utf8"),
        String::from_utf8(stderr).expect("stderr is utf8"),
    )
}

fn write_source(dir: &std::path::Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, content).expect("writes source");
    path
}

#[test]
fn fmt_prints_the_formatted_source_to_stdout() {
    let dir = scratch("stdout");
    let source = write_source(&dir, "Page.lintl.php", UNFORMATTED);
    let (code, stdout, stderr) = run_cli(&["fmt", source.to_str().expect("utf8 path")]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, FORMATTED);
    assert_eq!(stderr, "");
    assert_eq!(
        fs::read_to_string(&source).unwrap(),
        UNFORMATTED,
        "no write"
    );
}

#[test]
fn fmt_write_rewrites_the_file_in_place() {
    let dir = scratch("write");
    let source = write_source(&dir, "Page.lintl.php", UNFORMATTED);
    let (code, stdout, stderr) = run_cli(&["fmt", source.to_str().expect("utf8 path"), "--write"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "");
    assert_eq!(fs::read_to_string(&source).unwrap(), FORMATTED);
    let (code, stdout, _) = run_cli(&["fmt", source.to_str().unwrap(), "--check"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, "");
}

#[test]
fn fmt_check_fails_and_lists_unformatted_files() {
    let dir = scratch("check");
    let dirty = write_source(&dir, "Dirty.lintl.php", UNFORMATTED);
    let clean = write_source(&dir, "Clean.lintl.php", FORMATTED);
    let (code, stdout, stderr) = run_cli(&[
        "fmt",
        dirty.to_str().unwrap(),
        clean.to_str().unwrap(),
        "--check",
    ]);
    assert_eq!(code, 1, "stderr: {stderr}");
    assert_eq!(stdout.trim(), dirty.display().to_string());
    assert_eq!(fs::read_to_string(&dirty).unwrap(), UNFORMATTED, "no write");
}

#[test]
fn fmt_refuses_parse_errors_untouched() {
    let dir = scratch("parse-error");
    let broken = "<?php\nreturn <div><span></div>;\n";
    let source = write_source(&dir, "Broken.lintl.php", broken);
    let (code, stdout, stderr) = run_cli(&["fmt", source.to_str().unwrap(), "--write"]);
    assert_eq!(code, 1);
    assert_eq!(stdout, "");
    assert!(stderr.contains("LNL0102"), "stderr: {stderr}");
    assert_eq!(fs::read_to_string(&source).unwrap(), broken);
}

#[test]
fn fmt_usage_errors() {
    for argv in [
        vec!["fmt"],
        vec!["fmt", "a.lintl.php", "--write", "--check"],
        vec!["fmt", "no-such-path.lintl.php"],
    ] {
        let invocation: Vec<String> = argv.iter().map(|s| (*s).to_string()).collect();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        assert!(
            lintl_cli::run(&invocation, &mut stdout, &mut stderr).is_err(),
            "{argv:?} must be a usage error"
        );
    }
}
