use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_egg-timer"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn help_lists_the_commands_and_flags() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    for entry in [
        "start",
        "soft|medium|hard",
        "presets",
        "--plain",
        "--no-bell",
    ] {
        assert!(text.contains(entry), "{text}");
    }
}

#[test]
fn version_is_shared_by_both_binary_names() {
    let output = run(&["--version"]);
    let alias = Command::new(env!("CARGO_BIN_EXE_egg-exactly"))
        .arg("-V")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(alias.status.success());
    assert_eq!(output.stdout, alias.stdout);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        concat!("egg-timer ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn presets_print_all_phase_durations() {
    let output = run(&["presets"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for entry in [
        "soft   06:00 (360 s)",
        "medium 08:00 (480 s)",
        "hard   11:00 (660 s)",
        "02:00 (120 s)",
    ] {
        assert!(text.contains(entry), "{text}");
    }
}

#[test]
fn invalid_arguments_report_usage_and_fail() {
    for args in [&["start", "raw"][..], &["start"][..], &["--silent"][..]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("--help"));
    }
}
