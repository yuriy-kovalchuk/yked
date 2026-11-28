use std::process::Command;

fn yked(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_yked"))
        .args(args)
        .output()
        .expect("yked binary runs")
}

#[test]
fn version_flag_prints_name_and_version() {
    for flag in ["--version", "-V"] {
        let output = yked(&[flag]);
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.starts_with("yked "), "got {stdout:?}");
    }
}

#[test]
fn unknown_argument_prints_usage_and_fails() {
    let output = yked(&["--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("usage: yked")
    );
}

#[test]
fn a_path_that_cannot_be_opened_is_reported() {
    let output = yked(&["Cargo.toml/inside-a-file"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("yked: Cargo.toml/inside-a-file:"),
        "{stderr}"
    );
}
