#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::all
)]
mod bindings;
mod taskmgr;
mod win32_bindings;
mod winui_bindings;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.first().map(|s| s.as_str()) {
        Some("run") => run(),
        Some("agent-check") => agent_check(&args[1..]),
        Some("test-service") => test_service(&args[1..]),
        Some("services-e2e") => services_e2e(),
        Some("l10n-taskmgr") => l10n_taskmgr(&args[1..]),
        Some("bindings") => win32_bindings::run(&workspace_root()?),
        Some("winui-bindings") => winui_bindings::run(&args[1..], &workspace_root()?),
        _ => {
            eprintln!(
                "Usage: cargo run -p xtask -- <run|agent-check [--wsl]|test-service install|test-service remove|services-e2e|l10n-taskmgr [<dir with <locale>\\Taskmgr.exe.mui>]|bindings|winui-bindings <WinUI winmd dir>>"
            );

            std::process::exit(1);
        }
    }
}

fn build_service_fixture(root: &Path) -> anyhow::Result<PathBuf> {
    let status = Command::new("cargo")
        .args([
            "build",
            "--locked",
            "-p",
            "service-fixture",
            "--bin",
            "uniproc-service-fixture",
        ])
        .current_dir(root)
        .status()?;
    anyhow::ensure!(status.success(), "service fixture build failed: {status}");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let target = if target.is_absolute() {
        target
    } else {
        root.join(target)
    };

    Ok(target.join("debug/uniproc-service-fixture.exe"))
}

fn test_service(args: &[String]) -> anyhow::Result<()> {
    let action = args.first().map(String::as_str).unwrap_or("");
    anyhow::ensure!(
        matches!(action, "install" | "remove") && args.len() == 1,
        "Usage: xtask test-service <install|remove>"
    );

    let root = workspace_root()?;
    let exe = build_service_fixture(&root)?;
    let status = Command::new(exe).arg(action).current_dir(root).status()?;
    anyhow::ensure!(status.success(), "test service {action} failed: {status}");

    Ok(())
}

fn services_e2e() -> anyhow::Result<()> {
    anyhow::ensure!(
        agent_running(),
        "start the real Windows monitor before services-e2e"
    );

    let root = workspace_root()?;
    let exe = build_service_fixture(&root)?;
    let status = Command::new("cargo")
        .args([
            "test",
            "--locked",
            "-p",
            "desktop",
            "services_scm_e2e",
            "--",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("UNIPROC_SERVICE_FIXTURE_EXE", exe)
        .current_dir(root)
        .status()?;
    anyhow::ensure!(status.success(), "services-e2e failed: {status}");

    Ok(())
}

fn l10n_taskmgr(args: &[String]) -> anyhow::Result<()> {
    taskmgr::run(args, &workspace_root()?)
}

fn agent_check(extra_args: &[String]) -> anyhow::Result<()> {
    let workspace_root = workspace_root()?;

    ensure_agent_running(&workspace_root)?;

    let mut args = vec!["run", "-p", "domain", "--example", "agent_e2e"];

    if !extra_args.is_empty() {
        args.push("--");
        args.extend(extra_args.iter().map(|s| s.as_str()));
    }

    let status = Command::new("cargo")
        .args(&args)
        .current_dir(&workspace_root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| anyhow::anyhow!("failed to spawn the agent_e2e example: {e}"))?;

    if !status.success() {
        anyhow::bail!("agent-check failed with {status}");
    }

    Ok(())
}

fn run() -> anyhow::Result<()> {
    let workspace_root = workspace_root()?;

    ensure_agent_running(&workspace_root)?;

    run_desktop(&workspace_root)
}

fn ensure_agent_running(workspace_root: &Path) -> anyhow::Result<()> {
    if agent_running() {
        println!("uniproc-windows-agent is already running.");
        return Ok(());
    }

    let agent_dir = workspace_root.join("../uniproc-windows-agent");
    println!();
    println!("uniproc-windows-agent is not running.");
    println!("It must be started manually with administrator rights.");
    println!("In another terminal, run:");
    println!();
    println!("    cd {}", agent_dir.display());
    println!("    cargo run -- run");
    println!();
    println!("Press Enter here once the agent is running...");
    let _ = std::io::stdin().read_line(&mut String::new());

    if !agent_running() {
        anyhow::bail!("uniproc-windows-agent is still not running. Aborting.");
    }

    Ok(())
}

fn run_desktop(workspace_root: &Path) -> anyhow::Result<()> {
    let mut desktop = Command::new("cargo")
        .args(["run", "-p", "desktop"])
        .current_dir(workspace_root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| anyhow::anyhow!("failed to spawn desktop: {e}"))?;

    let status = desktop.wait()?;

    if !status.success() {
        anyhow::bail!("desktop exited with {status}");
    }

    Ok(())
}

fn agent_running() -> bool {
    let output = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq uniproc-windows-agent.exe", "/NH"])
        .output();

    match output {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.contains("uniproc-windows-agent.exe")
        }
        Err(_) => false,
    }
}

fn workspace_root() -> anyhow::Result<PathBuf> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| anyhow::anyhow!("CARGO_MANIFEST_DIR not set"))?;

    PathBuf::from(manifest_dir)
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .ok_or_else(|| anyhow::anyhow!("cannot resolve workspace root"))
}
