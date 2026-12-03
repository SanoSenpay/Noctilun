use anyhow::{anyhow, Result};
use async_trait::async_trait;
use foxen_plugin_host::{HostApi, PluginInstaller, PluginManifest, PluginSandbox};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

struct CliValidationHost;

#[async_trait]
impl HostApi for CliValidationHost {
    async fn send_chat_message(&self, _chat_id: &str, _text: &str) -> Result<()> {
        Ok(())
    }
    async fn show_notification(&self, _title: &str, _body: &str) -> Result<()> {
        Ok(())
    }
    async fn storage_get(&self, _plugin_id: &str, _key: &str) -> Result<Option<String>> {
        Ok(None)
    }
    async fn storage_set(&self, _plugin_id: &str, _key: &str, _value: &str) -> Result<()> {
        Ok(())
    }
    async fn register_shortcut(&self, _shortcut: &str) -> Result<()> {
        Ok(())
    }
}

fn print_help() {
    println!(
        r#"noc-cli — Noctilun Plugin Developer CLI

USAGE:
  noc-cli init <plugin-id> [--name <Name>] [--template settings|custom-page] [--dir <path>]
  noc-cli validate [dir_or_nocpl]
  noc-cli pack [dir] [--out <file.nocpl>]
  noc-cli dev [dir] [--target <plugins_dir>] [--once]
"#
    );
}

pub fn cmd_init(
    id: &str,
    name: Option<&str>,
    template: &str,
    target_dir: Option<&Path>,
) -> Result<PathBuf> {
    let display_name = name.unwrap_or("My Noctilun Plugin");
    let dir_name = id.split('.').last().unwrap_or(id);
    let out_dir = target_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(dir_name));

    std::fs::create_dir_all(&out_dir)?;

    let is_custom = template == "custom-page";
    let manifest_json = if is_custom {
        format!(
            r##"{{
  "manifest_version": 2,
  "id": "{id}",
  "name": "{display_name}",
  "version": "1.0.0",
  "description": "Custom-page Noctilun plugin scaffold",
  "author": "Developer",
  "license": "MIT",
  "api_version": "2.0",
  "min_app_version": "0.1.0",
  "entry": "index.js",
  "ui": {{
    "sidebar": {{
      "label": "{display_name}",
      "icon": "assets/icon.svg",
      "badge_color": "#3b82f6"
    }},
    "custom_page": "ui/index.html"
  }},
  "permissions": {{
    "required": ["ui.custom_page", "ui.sidebar", "ui.settings", "storage"],
    "optional": ["notifications"],
    "network": []
  }},
  "permission_reasons": {{
    "ui.custom_page": "Renders an isolated plugin workspace page",
    "ui.sidebar": "Adds a quick-open button in the Noctilun sidebar",
    "storage": "Persists plugin state locally"
  }}
}}"##
        )
    } else {
        format!(
            r##"{{
  "manifest_version": 2,
  "id": "{id}",
  "name": "{display_name}",
  "version": "1.0.0",
  "description": "Reactive Create.SettingMenu plugin scaffold",
  "author": "Developer",
  "license": "MIT",
  "api_version": "2.0",
  "min_app_version": "0.1.0",
  "entry": "index.js",
  "permissions": {{
    "required": ["ui.settings", "storage"],
    "optional": ["notifications"],
    "network": []
  }},
  "permission_reasons": {{
    "ui.settings": "Displays interactive settings window in Noctilun",
    "storage": "Saves plugin settings"
  }}
}}"##
        )
    };

    // Validate generated manifest strictly before writing
    PluginManifest::parse_str(&manifest_json)?;
    std::fs::write(out_dir.join("manifest.json"), manifest_json)?;

    if is_custom {
        std::fs::create_dir_all(out_dir.join("assets"))?;
        std::fs::create_dir_all(out_dir.join("ui"))?;
        std::fs::write(
            out_dir.join("assets").join("icon.svg"),
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 15 9 22 9 16.5 14 18.5 21 12 17 5.5 21 7.5 14 2 9 9 9 12 2"/></svg>"#,
        )?;
        std::fs::write(
            out_dir.join("ui").join("index.html"),
            format!(
                r#"<!doctype html>
<html lang="ru">
<head>
  <meta charset="utf-8" />
  <title>{display_name}</title>
  <style>
    body {{ margin: 0; font-family: system-ui, sans-serif; background: #121318; color: #ededed; padding: 24px; }}
    .card {{ background: #181920; border: 1px solid rgba(255,255,255,0.08); border-radius: 12px; padding: 20px; max-width: 640px; }}
    button {{ background: #3b82f6; color: #fff; border: none; border-radius: 8px; padding: 8px 14px; cursor: pointer; }}
    pre {{ background: #0f1015; padding: 12px; border-radius: 8px; overflow: auto; }}
  </style>
</head>
<body>
  <div class="card">
    <h2>{display_name}</h2>
    <p>Изолированная страница <code>noc-plugin://</code> работает в sandbox-контейнере.</p>
    <button id="ping">Отправить RPC в QuickJS</button>
    <pre id="out">Нажмите кнопку для проверки postMessage RPC...</pre>
  </div>
  <script>
    let reqId = 1;
    const pending = new Map();
    window.addEventListener("message", (ev) => {{
      const d = ev.data;
      if (d && d.__nocRpcReply && pending.has(d.id)) {{
        const p = pending.get(d.id);
        pending.delete(d.id);
        d.ok ? p.resolve(d.result) : p.reject(d.error);
      }}
    }});
    function rpc(payload) {{
      return new Promise((resolve, reject) => {{
        const id = reqId++;
        pending.set(id, {{ resolve, reject }});
        window.parent.postMessage({{ __nocRpc: true, id, payload }}, "*");
      }});
    }}
    document.getElementById("ping").onclick = async () => {{
      const res = await rpc({{ action: "ping", at: Date.now() }});
      document.getElementById("out").textContent = JSON.stringify(res, null, 2);
    }};
  </script>
</body>
</html>"#
            ),
        )?;
        std::fs::write(
            out_dir.join("index.js"),
            format!(
                r#"const page = Create.CustomSettingsMenu({{
  title: "{display_name}",
  page: "ui/index.html",
  sidebar: {{
    label: "{display_name}",
    icon: "assets/icon.svg"
  }},
  onMessage: function (msg) {{
    noc.log("RPC from UI: " + JSON.stringify(msg));
    return {{ ok: true, echo: msg, serverTime: Date.now() }};
  }}
}});

noc.log("{display_name} loaded");"#
            ),
        )?;
    } else {
        std::fs::write(
            out_dir.join("index.js"),
            format!(
                r#"const win = Create.SettingMenu({{
  title: "{display_name}",
  description: "Настройки плагина",
  onSave: function (values) {{
    noc.log("Saved config: " + JSON.stringify(values));
  }}
}});

const tab = win.addTab({{ id: "general", label: "Основные" }});
const enabled = Create.SettingsToggle({{
  id: "enabled",
  label: "Включить плагин",
  defaultValue: true
}});
const greeting = Create.SettingsTextInput({{
  id: "greeting",
  label: "Приветственный текст",
  defaultValue: "Здравствуйте!"
}});

tab.add([enabled, greeting]);
noc.ui.registerSettingsMenu(win);"#
            ),
        )?;
    }

    Ok(out_dir)
}

pub fn cmd_validate(target: &Path) -> Result<PluginManifest> {
    if target.is_file() {
        let bytes = std::fs::read(target)?;
        let inspection = PluginInstaller::inspect_bytes(&bytes, None)?;
        println!(
            "[noc-cli] OK archive: {} v{} (sha256={}, {} files, {} bytes)",
            inspection.manifest.id,
            inspection.manifest.version,
            &inspection.sha256[..12],
            inspection.file_count,
            inspection.archive_bytes
        );
        return Ok(inspection.manifest);
    }

    if !target.is_dir() {
        return Err(anyhow!("Path {:?} does not exist", target));
    }

    let manifest_path = if target.join("manifest.json").exists() {
        target.join("manifest.json")
    } else if target.join("plugin.json").exists() {
        target.join("plugin.json")
    } else {
        return Err(anyhow!("No manifest.json found in {:?}", target));
    };

    let raw = std::fs::read_to_string(&manifest_path)?;
    let manifest = PluginManifest::parse_str(&raw)?;
    let entry_path = target.join(&manifest.entry);
    if !entry_path.is_file() {
        return Err(anyhow!("Declared entry '{}' does not exist", manifest.entry));
    }
    if let Some(ref cp) = manifest.ui.custom_page {
        if !cp.trim().is_empty() && !target.join(cp).is_file() {
            return Err(anyhow!("Declared ui.custom_page '{}' does not exist", cp));
        }
    }

    let script = std::fs::read_to_string(&entry_path)?;
    let host: Arc<dyn HostApi> = Arc::new(CliValidationHost);
    let sandbox = PluginSandbox::new_with_dir(
        manifest.clone(),
        Some(target.to_path_buf()),
        None,
        host,
        foxen_plugin_host::sandbox::DEFAULT_CPU_BUDGET_MS,
    )?;
    sandbox.run_entry(&script)?;

    println!(
        "[noc-cli] OK directory: {} v{} (sandbox entry + manifest verified, {} permissions)",
        manifest.id,
        manifest.version,
        manifest.describe_permissions().len()
    );
    Ok(manifest)
}

pub fn cmd_pack(src_dir: &Path, out_file: Option<&Path>) -> Result<PathBuf> {
    let manifest = cmd_validate(src_dir)?;
    let out_path = out_file.map(PathBuf::from).unwrap_or_else(|| {
        src_dir.join(format!("{}-{}.nocpl", manifest.id, manifest.version))
    });
    let inspection = PluginInstaller::pack_dir(src_dir, &out_path)?;
    println!(
        "[noc-cli] Packed -> {:?} ({} bytes, sha256={})",
        out_path, inspection.archive_bytes, inspection.sha256
    );
    Ok(out_path)
}

fn collect_mtimes(dir: &Path, map: &mut HashMap<PathBuf, SystemTime>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" || name == "target" || name.ends_with(".nocpl") {
            continue;
        }
        if p.is_dir() {
            collect_mtimes(&p, map)?;
        } else if p.is_file() {
            if let Ok(meta) = entry.metadata() {
                if let Ok(mtime) = meta.modified() {
                    map.insert(p, mtime);
                }
            }
        }
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" || name == "target" || name.ends_with(".nocpl") {
            continue;
        }
        let target = dst.join(&name);
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else if p.is_file() {
            std::fs::copy(&p, &target)?;
        }
    }
    Ok(())
}

pub fn cmd_dev(src_dir: &Path, target_plugins_dir: Option<&Path>, once: bool) -> Result<()> {
    let mut prev: HashMap<PathBuf, SystemTime> = HashMap::new();
    let mut first_run = true;

    loop {
        let mut curr: HashMap<PathBuf, SystemTime> = HashMap::new();
        collect_mtimes(src_dir, &mut curr)?;
        if first_run || curr != prev {
            first_run = false;
            prev = curr;
            match cmd_validate(src_dir) {
                Ok(manifest) => {
                    if let Some(target_root) = target_plugins_dir {
                        let dest = target_root.join(&manifest.id);
                        copy_dir_recursive(src_dir, &dest)?;
                        println!("[noc-cli dev] Synced '{}' -> {:?}", manifest.id, dest);
                    }
                }
                Err(e) => {
                    eprintln!("[noc-cli dev] Validation error: {}", e);
                    if once {
                        return Err(e);
                    }
                }
            }
        }
        if once {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(sub) = args.first().map(String::as_str) else {
        print_help();
        return Ok(());
    };

    match sub {
        "init" => {
            let id = args.get(1).ok_or_else(|| anyhow!("Missing <plugin-id>"))?;
            let name = flag_value(&args, "--name");
            let template = flag_value(&args, "--template").unwrap_or_else(|| "settings".to_string());
            let dir = flag_value(&args, "--dir");
            let out = cmd_init(id, name.as_deref(), &template, dir.as_deref().map(Path::new))?;
            println!("[noc-cli] Initialized '{}' plugin at {:?}", template, out);
        }
        "validate" => {
            let target = args.get(1).filter(|s| !s.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            cmd_validate(&target)?;
        }
        "pack" => {
            let dir = args.get(1).filter(|s| !s.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            let out = flag_value(&args, "--out");
            cmd_pack(&dir, out.as_deref().map(Path::new))?;
        }
        "dev" => {
            let dir = args.get(1).filter(|s| !s.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            let target = flag_value(&args, "--target");
            let once = args.iter().any(|a| a == "--once");
            cmd_dev(&dir, target.as_deref().map(Path::new), once)?;
        }
        _ => print_help(),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_init_validate_pack_and_dev_custom_page() {
        let base = std::env::temp_dir().join(format!("noc_cli_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src_dir = base.join("anime-src");
        let sync_dir = base.join("plugins-root");
        let out_pkg = base.join("out.nocpl");

        cmd_init("com.example.anime", Some("Anime Test"), "custom-page", Some(&src_dir)).unwrap();
        let manifest = cmd_validate(&src_dir).unwrap();
        assert_eq!(manifest.id, "com.example.anime");

        let packed = cmd_pack(&src_dir, Some(&out_pkg)).unwrap();
        assert!(packed.exists());
        cmd_validate(&packed).unwrap();

        cmd_dev(&src_dir, Some(&sync_dir), true).unwrap();
        assert!(sync_dir.join("com.example.anime").join("ui").join("index.html").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_cli_init_settings_template() {
        let base = std::env::temp_dir().join(format!("noc_cli_set_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        cmd_init("com.example.helper", Some("Helper"), "settings", Some(&base)).unwrap();
        let manifest = cmd_validate(&base).unwrap();
        assert_eq!(manifest.id, "com.example.helper");
        let _ = std::fs::remove_dir_all(&base);
    }
}
