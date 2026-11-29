use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Context;

const TARGETS: [(&str, &str); 2] = [
    (
        "crates/desktop/src/window_press/bindings.txt",
        "crates/desktop/src/window_press/bindings.rs",
    ),
    (
        "crates/desktop/src/frame_ready/bindings.txt",
        "crates/desktop/src/frame_ready/bindings.rs",
    ),
];
pub fn run(args: &[String], workspace_root: &Path) -> anyhow::Result<()> {
    let winmd = match args.first() {
        Some(dir) => PathBuf::from(dir),
        None => reactor_metadata(workspace_root)
            .context("could not locate the pinned WinUI metadata; pass the WinMD directory explicitly")?,
    };
    anyhow::ensure!(winmd.is_dir(), "no WinUI metadata at {}", winmd.display());

    for (filter, output) in TARGETS {
        let mut builder = windows_bindgen::builder();
        builder
            .input(&winmd)
            .input_default()
            .output(workspace_root.join(output))
            .flat()
            .minimal()
            .filter_file(workspace_root.join(filter));
        builder.write();
        println!("{output}");
    }

    Ok(())
}

fn reactor_metadata(workspace_root: &Path) -> Option<PathBuf> {
    let output = Command::new("cargo")
        .args(["metadata", "--locked", "--format-version", "1"])
        .current_dir(workspace_root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let manifest = metadata["packages"]
        .as_array()?
        .iter()
        .find(|package| package["name"] == "windows-reactor-setup")?["manifest_path"]
        .as_str()?;
    let crates = Path::new(manifest).ancestors().nth(3)?;
    let winmd = crates.join("tools/reactor-metadata/winmd");

    winmd.is_dir().then_some(winmd)
}
