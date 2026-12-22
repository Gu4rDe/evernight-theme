use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path};
use tempfile::NamedTempFile;

const SCHEMA: &str = "https://opencode.ai/v2/cli.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub enabled: bool,
    pub animation: bool,
    pub fps: u8,
    pub brightness: u8,
    pub auto_layout: bool,
    pub pixel_perfect: bool,
    pub pause_on_blur: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            animation: true,
            fps: 0,
            brightness: 100,
            auto_layout: true,
            pixel_perfect: true,
            pause_on_blur: true,
        }
    }
}

pub fn bundle(root: &Path) -> Result<()> {
    macro_rules! embed {
        ($($file:literal),*) => {
            $(fs::write(root.join($file), include_bytes!(concat!("../", $file)))?;)*
        };
    }
    fs::create_dir_all(root.join("opencode/plugins/evernight"))?;
    fs::create_dir(root.join("assets"))?;
    embed!(
        "opencode/plugins/evernight/package.json",
        "opencode/plugins/evernight/tui.ts",
        "opencode/plugins/evernight/layout.ts",
        "opencode/plugins/evernight/animation.ts",
        "assets/evernight-concept.png",
        "assets/evernight-frames.bin"
    );
    Ok(())
}

// Record only what is needed to undo our change, never the entire CLI config.
#[derive(Serialize, Deserialize)]
struct Previous {
    owner: String,
    file: bool,
    theme: bool,
    named: bool,
    name: Value,
    // Older records always represented an automatic theme selection.
    #[serde(default)]
    plugin_only: bool,
    #[serde(default)]
    plugin: Option<Value>,
    #[serde(default)]
    had_plugins: bool,
    #[serde(default)]
    null_plugins: bool,
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => ensure!(meta.is_file(), "Expected regular file: {}", path.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    Ok(Some(fs::read(path)?))
}

fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().unwrap())?;
    serde_json::to_writer_pretty(&mut tmp, value)?;
    writeln!(tmp)?;
    tmp.persist(path)?;
    Ok(())
}

/// Preview and apply use the same checks. Read the latest preferences again
/// after the installer finishes so edits made during installation survive.
fn previous(path: &Path) -> Result<Option<Previous>> {
    let state = path.with_file_name("cli.json.evernight");
    let previous = read(&state)?
        .map(|bytes| serde_json::from_slice::<Previous>(&bytes))
        .transpose()
        .with_context(|| format!("Inspect {}", state.display()))?;
    if let Some(saved) = &previous {
        ensure!(saved.owner == "evernight", "Inspect {}", state.display());
    }
    Ok(previous)
}

pub fn installed(path: &Path) -> Result<bool> {
    Ok(previous(path)?.is_some_and(|s| s.plugin.is_some()))
}

// A plain theme installation also works without a readable CLI config.
pub fn active(path: &Path) -> bool {
    read(path)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .is_some_and(|data| data["theme"]["name"] == "evernight")
}

fn entry(prefs: &Preferences) -> Result<Value> {
    let path = crate::config_home()?.join("evernight/live/opencode/plugins/evernight");
    let mut url = String::from("file://");
    for byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            url.push(*byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(json!({"package":url,"options":prefs}))
}

fn matches_url(value: &Value, url: &Value) -> bool {
    value == url || value.get("package") == Some(url)
}

pub fn selection(
    path: &Path,
    remove: bool,
    activate: bool,
    live: Option<&Preferences>,
    apply: bool,
) -> Result<Option<&'static str>> {
    let state = path.with_file_name("cli.json.evernight");
    let previous = previous(path)?;
    if remove && previous.is_none() {
        return Ok(None);
    }

    let file = read(path)?;
    let mut data: Value = match &file {
        Some(bytes) => serde_json::from_slice(bytes)
            .with_context(|| format!("Invalid JSON: {}", path.display()))?,
        None => json!({"$schema": SCHEMA}),
    };
    ensure!(
        data.is_object() && data.get("theme").is_none_or(Value::is_object),
        "Expected OpenCode settings with an optional theme object: {}",
        path.display()
    );
    let before = data.clone();
    let active = data["theme"]["name"] == "evernight";
    let mut saved = previous.unwrap_or_else(|| Previous {
        owner: "evernight".into(),
        file: file.is_some(),
        theme: false,
        named: false,
        name: Value::Null,
        plugin_only: true,
        plugin: None,
        had_plugins: false,
        null_plugins: false,
    });
    let mut change = None;
    if let Some(prefs) = live {
        let target = entry(prefs)?;
        let had_plugins = data.get("plugins").is_some();
        let null_plugins = had_plugins && data["plugins"].is_null();
        if null_plugins {
            data["plugins"] = json!([]);
        }
        let plugins = data
            .as_object_mut()
            .unwrap()
            .entry("plugins")
            .or_insert(json!([]))
            .as_array_mut()
            .context("Expected a plugins array in cli.json")?;
        let mut indices = plugins
            .iter()
            .enumerate()
            .filter(|(_, v)| matches_url(v, &target["package"]))
            .map(|(i, _)| i);
        let index = indices.next();
        ensure!(
            indices.next().is_none(),
            "Duplicate Evernight plugin in cli.json"
        );
        if let Some(i) = index {
            ensure!(
                saved.plugin.as_ref() == Some(&plugins[i]),
                "Unmanaged or edited Evernight plugin in cli.json"
            );
            if remove {
                plugins.remove(i);
                if plugins.is_empty() {
                    if saved.null_plugins {
                        data["plugins"] = Value::Null;
                    } else if !saved.had_plugins {
                        data.as_object_mut().unwrap().remove("plugins");
                    }
                }
            } else {
                plugins[i] = target.clone();
            }
        } else if !remove {
            if saved.plugin.is_none() {
                saved.had_plugins = had_plugins;
                saved.null_plugins = null_plugins;
            }
            plugins.push(target.clone());
        } else {
            data = before.clone();
        }
        saved.plugin = Some(target);
        if before != data {
            change = Some(if remove { "remove-live" } else { "live" });
        }
    }
    if remove {
        if active && !saved.plugin_only {
            change = Some("restore-theme");
            let theme = data["theme"].as_object_mut().unwrap();
            if saved.named {
                theme.insert("name".into(), saved.name);
            } else {
                theme.remove("name");
            }
            if !saved.theme && theme.is_empty() {
                data.as_object_mut().unwrap().remove("theme");
            }
        }
        if apply {
            if !saved.file && data == json!({"$schema": SCHEMA}) && file.is_some() {
                fs::remove_file(path)?;
            } else if data != before {
                save(path, &data)?;
            }
            fs::remove_file(state)?;
        }
        return Ok(change);
    }
    if activate && !active {
        if saved.plugin_only {
            saved.theme = data.get("theme").is_some();
            saved.named = data["theme"].get("name").is_some();
            saved.name = data["theme"]["name"].clone();
            saved.plugin_only = false;
        }
        data["theme"]["name"] = json!("evernight");
        change = Some("activate");
    }
    if apply && data != before {
        save(&state, &saved)?;
        save(path, &data)?;
    }
    Ok(change)
}
