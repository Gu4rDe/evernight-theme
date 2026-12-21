use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path};
use tempfile::NamedTempFile;

const SCHEMA: &str = "https://opencode.ai/v2/cli.json";

// Record only what is needed to undo our change, never the entire CLI config.
#[derive(Serialize, Deserialize)]
struct Previous {
    owner: String,
    file: bool,
    theme: bool,
    named: bool,
    name: Value,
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
pub fn selection(path: &Path, remove: bool, apply: bool) -> Result<Option<&'static str>> {
    let state = path.with_file_name("cli.json.evernight");
    let previous = read(&state)?
        .map(|bytes| serde_json::from_slice::<Previous>(&bytes))
        .transpose()
        .with_context(|| format!("Inspect {}", state.display()))?;
    if let Some(saved) = &previous {
        ensure!(saved.owner == "evernight", "Inspect {}", state.display());
    } else if remove {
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
    let active = data["theme"]["name"] == "evernight";
    if remove {
        let saved = previous.unwrap();
        if active && apply {
            let theme = data["theme"].as_object_mut().unwrap();
            if saved.named {
                theme.insert("name".into(), saved.name);
            } else {
                theme.remove("name");
            }
            if !saved.theme && theme.is_empty() {
                data.as_object_mut().unwrap().remove("theme");
            }
            if !saved.file && data == json!({"$schema": SCHEMA}) {
                fs::remove_file(path)?;
            } else {
                save(path, &data)?;
            }
        }
        if apply {
            fs::remove_file(state)?;
        }
        return Ok(active.then_some("restore-theme"));
    }
    if active {
        return Ok(None);
    }
    if apply {
        let saved = Previous {
            owner: "evernight".into(),
            file: file.is_some(),
            theme: data.get("theme").is_some(),
            named: data["theme"].get("name").is_some(),
            name: data["theme"]["name"].clone(),
        };
        save(&state, &saved)?;
        data["theme"]["name"] = json!("evernight");
        save(path, &data)?;
    }
    Ok(Some("activate"))
}
