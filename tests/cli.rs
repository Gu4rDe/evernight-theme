use std::{fs, process::Command};

#[test]
fn full_cycle() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_evernight"))
            .args(args)
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home)
            .env("SHELL", "/bin/bash")
            .env_remove("BASHRC")
            .output()
            .unwrap()
            .status
            .success()
    };
    let config = home.join("ghostty/config");
    fs::create_dir(home.join("ghostty")).unwrap();
    fs::write(&config, "old").unwrap();
    assert!(run(&["install", "--ghostty", "--dry-run"]));
    assert_eq!(fs::read_to_string(&config).unwrap(), "old");
    assert!(run(&["install", "--ghostty", "--yes"]));
    assert_eq!(
        fs::read_to_string(&config).unwrap(),
        include_str!("../ghostty/config")
    );
    fs::write(&config, "local changes").unwrap();
    assert!(!run(&["uninstall", "--ghostty", "--yes"]));
    assert_eq!(fs::read_to_string(&config).unwrap(), "local changes");
    fs::write(&config, include_str!("../ghostty/config")).unwrap();
    assert!(run(&["uninstall", "--ghostty", "--yes"]));
    assert_eq!(fs::read_to_string(&config).unwrap(), "old");
}
