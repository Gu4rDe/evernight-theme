use std::{fs, process::Command};

#[test]
fn update_only_managed_copies() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("test home");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_evn"))
            .args(args)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env("LANG", "C")
            .env("LC_ALL", "C")
            .output()
            .unwrap()
    };
    assert!(run(&["update", "-y"]).status.success());
    assert!(!home.exists());
    let theme = home.join("opencode/themes/evernight.json");
    let plugin = home.join("evernight/live/opencode/plugins/evernight/tui.ts");
    let cli = home.join("opencode/cli.json");
    fs::create_dir_all(theme.parent().unwrap()).unwrap();
    fs::write(&theme, "original").unwrap();
    assert!(run(&["install", "--opencode", "--live", "-y"])
        .status
        .success());
    let old = fs::read(&cli).unwrap();
    for path in [&theme, &plugin] {
        fs::write(path, "older").unwrap();
        fs::write(format!("{}.evernight/installed", path.display()), "older").unwrap();
    }
    for flag in ["--dry-run", "--check"] {
        let result = run(&["update", flag]);
        assert!(result.status.success());
        let text = String::from_utf8(result.stdout).unwrap();
        assert!(text.contains("evernight.json") && text.contains("tui.ts"));
    }
    assert!(run(&["update", "--ghostty", "-y"]).status.success());
    assert!(run(&["update"]).status.success());
    assert_eq!(fs::read(&plugin).unwrap(), b"older");
    fs::write(&plugin, "hand edited").unwrap();
    assert!(!run(&["update", "-y"]).status.success());
    assert_eq!(fs::read(&theme).unwrap(), b"older");
    fs::write(&plugin, "older").unwrap();
    assert!(run(&["update", "--opencode", "-y"]).status.success());
    assert_eq!(
        fs::read(&theme).unwrap(),
        include_bytes!("../opencode/themes/evernight.json")
    );
    assert_eq!(
        fs::read(&plugin).unwrap(),
        include_bytes!("../opencode/plugins/evernight/tui.ts")
    );
    assert_eq!(fs::read(&cli).unwrap(), old);
    assert!(!home.join("ghostty").exists() && !home.join("starship.toml").exists());
    assert!(String::from_utf8_lossy(&run(&["update", "--check"]).stdout).contains("Up to date"));
    assert!(run(&["uninstall", "--opencode", "-y"]).status.success());
    assert_eq!(fs::read(&theme).unwrap(), b"original");
}

#[test]
fn live_cycle() {
    use serde_json::{json, Value};
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home with spaces");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_evn"))
            .args(args)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env("SHELL", "/bin/bash")
            .output()
            .unwrap()
    };
    let cli = home.join("opencode/cli.json");
    let read = || serde_json::from_slice::<Value>(&fs::read(&cli).unwrap()).unwrap();
    let live = home.join("evernight/live");
    let frames = live.join("assets/evernight-frames.bin");
    let theme = home.join("opencode/themes/evernight.json");
    let install = ["install", "--opencode", "--activate", "--live", "-y"];
    let remove = ["uninstall", "--opencode", "-y"];
    assert!(!run(&["install", "--live", "-y"]).status.success());
    assert!(!run(&["uninstall", "--opencode", "--live", "-y"])
        .status
        .success());
    let dry = run(&["install", "--opencode", "--activate", "--live", "--dry-run"]);
    assert!(dry.status.success());
    assert!(String::from_utf8_lossy(&dry.stdout).contains("evernight-frames.bin"));
    assert!(!home.exists());
    assert!(run(&install).status.success());
    assert!(read()["plugins"][0]["package"]
        .as_str()
        .unwrap()
        .contains("home%20with%20spaces"));
    assert_eq!(
        fs::read(&frames).unwrap(),
        include_bytes!("../assets/evernight-frames.bin").as_slice()
    );
    assert!(run(&remove).status.success());
    assert!(!cli.exists() && !live.exists() && !theme.exists());

    let old =
        json!({"theme":{"name":"old"},"plugins":["other",{"package":"example","options":{"n":1}}]});
    fs::write(&cli, old.to_string()).unwrap();
    assert!(run(&["install", "--opencode", "-y"]).status.success());
    assert_eq!(read(), old);
    assert!(!live.exists());
    fs::create_dir_all(frames.parent().unwrap()).unwrap();
    fs::write(&frames, "previous").unwrap();
    assert!(run(&["install", "--opencode", "--live", "-y"])
        .status
        .success());
    assert_eq!(read()["theme"], old["theme"]);
    assert!(run(&install).status.success());
    assert!(run(&install).status.success());
    assert_eq!(read()["plugins"].as_array().unwrap().len(), 3);
    assert_eq!(read()["theme"]["name"], "evernight");
    fs::write(
        home.join("evernight/config.toml"),
        "[opencode]\nbrightness=45\nfps=6\nanimation=false\n",
    )
    .unwrap();
    assert!(run(&install).status.success());
    let mut data = read();
    assert_eq!(data["plugins"][2]["options"]["brightness"], 45);
    assert_eq!(data["plugins"][2]["options"]["fps"], 6);
    assert_eq!(data["plugins"][2]["options"]["animation"], false);
    let status = run(&["status"]);
    assert!(String::from_utf8_lossy(&status.stdout).contains("OpenCode --live: registered"));
    data["plugins"][2]["options"]["fps"] = json!(9);
    fs::write(&cli, data.to_string()).unwrap();
    assert!(!run(&remove).status.success());
    assert!(frames.exists() && theme.exists());
    data["plugins"][2]["options"]["fps"] = json!(6);
    data["plugins"].as_array_mut().unwrap().push(json!("later"));
    data["mouse"] = json!(false);
    fs::write(&cli, data.to_string()).unwrap();
    fs::write(&frames, b"edited").unwrap();
    assert!(!run(&remove).status.success());
    assert!(theme.exists());
    fs::write(&frames, include_bytes!("../assets/evernight-frames.bin")).unwrap();
    assert!(run(&["uninstall", "--opencode", "--dry-run"])
        .status
        .success());
    assert_eq!(read(), data);
    assert!(run(&remove).status.success());
    assert_eq!(fs::read_to_string(&frames).unwrap(), "previous");
    assert_eq!(
        read(),
        json!({"theme":{"name":"old"},"mouse":false,"plugins":["other",{"package":"example","options":{"n":1}},"later"]})
    );
    assert!(!cli.with_file_name("cli.json.evernight").exists());
}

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
