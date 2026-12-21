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
    let theme = home.join("opencode/themes/evernight.json");
    let cli = home.join("opencode/cli.json");
    assert!(run(&["install", "--opencode", "--activate", "--yes"]));
    assert_eq!(
        fs::read_to_string(&theme).unwrap(),
        include_str!("../opencode/themes/evernight.json")
    );
    assert!(fs::read_to_string(&cli).unwrap().contains("evernight"));
    assert!(run(&["uninstall", "--opencode", "--yes"]));
    assert!(!theme.exists() && !cli.exists());
    let state = cli.with_file_name("cli.json.evernight");
    let install = ["install", "--opencode", "--activate", "--yes"];
    let remove = ["uninstall", "--opencode", "--yes"];
    fs::write(&cli, "invalid").unwrap();
    assert!(!run(&install));
    assert!(!theme.exists() && !state.exists());
    let old = r#"{"theme":{"name":"old","mode":"system"},"mouse":true}"#;
    fs::write(&cli, old).unwrap();
    assert!(run(&["install", "--opencode", "--activate", "--dry-run"]));
    assert_eq!(fs::read_to_string(&cli).unwrap(), old);
    assert!(!theme.exists() && !state.exists());
    assert!(run(&install));
    assert!(run(&install));
    fs::write(&theme, "edited").unwrap();
    assert!(!run(&remove));
    assert!(fs::read_to_string(&cli).unwrap().contains("evernight"));
    fs::write(&theme, include_str!("../opencode/themes/evernight.json")).unwrap();
    fs::write(
        &cli,
        r#"{"theme":{"name":"evernight","mode":"dark"},"mouse":false}"#,
    )
    .unwrap();
    assert!(run(&remove));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(&cli).unwrap()).unwrap(),
        serde_json::json!({"theme":{"name":"old","mode":"dark"},"mouse":false})
    );
    assert!(run(&install));
    let changed = r#"{"theme":{"name":"new"}}"#;
    fs::write(&cli, changed).unwrap();
    assert!(run(&remove));
    assert_eq!(fs::read_to_string(&cli).unwrap(), changed);
    assert!(!state.exists());
}
