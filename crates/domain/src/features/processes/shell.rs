use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Arc;

use anyhow::{bail, Result};
use app_contracts::features::processes::WindowCommand;
use windows_core::{HSTRING, PCWSTR};

use crate::bindings::{
    CoInitializeEx, IsIconic, PostMessageW, SHObjectProperties, SetForegroundWindow, ShellExecuteW,
    ShowWindow, COINIT_APARTMENTTHREADED, HWND, LPARAM, SHOP_FILEPATH, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WPARAM,
};

#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    #[link_ordinal(61)]
    fn RunFileDlg(
        owner: *mut core::ffi::c_void,
        icon: *mut core::ffi::c_void,
        directory: PCWSTR,
        title: PCWSTR,
        description: PCWSTR,
        flags: u32,
    );
}

const RUN_AS_ADMINISTRATOR_OPTION: u32 = 0x40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellRequest {
    RunNewTask,
    RevealFile(Arc<str>),
    FileProperties(Arc<str>),
    SearchOnline(Arc<str>),
    Window { handle: isize, command: WindowCommand },
}

pub fn run(request: ShellRequest) {
    let result = match &request {
        ShellRequest::RunNewTask => run_new_task(),
        ShellRequest::RevealFile(path) => reveal_file(path),
        ShellRequest::FileProperties(path) => file_properties(path),
        ShellRequest::SearchOnline(query) => search_online(query),
        ShellRequest::Window { handle, command } => window(*handle, *command),
    };
    if let Err(err) = result {
        tracing::warn!(?request, %err, "shell request failed");
    }
}

fn run_new_task() -> Result<()> {
    std::thread::Builder::new()
        .name("run-new-task".into())
        .spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32);
            RunFileDlg(
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
                RUN_AS_ADMINISTRATOR_OPTION,
            );
        })?;
    Ok(())
}

fn reveal_file(path: &str) -> Result<()> {
    Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()?;
    Ok(())
}

fn file_properties(path: &str) -> Result<()> {
    let shown = unsafe {
        SHObjectProperties(None, SHOP_FILEPATH as u32, &HSTRING::from(path), PCWSTR::null())
    };
    if !shown.as_bool() {
        bail!("SHObjectProperties refused {path}");
    }
    Ok(())
}

pub(crate) fn executable_path(command: &str) -> Result<String> {
    use crate::bindings::{CommandLineToArgvW, ExpandEnvironmentStringsW, HANDLE, LocalFree};
    use windows_core::PWSTR;
    let command = command.trim();
    anyhow::ensure!(!command.is_empty() && !command.contains('\0'), "invalid executable command line");
    let source = HSTRING::from(command);
    let length = unsafe { ExpandEnvironmentStringsW(&source, None, 0) };
    anyhow::ensure!(length != 0, "could not expand executable path");
    let mut expanded = vec![0u16; length as usize];
    let written = unsafe { ExpandEnvironmentStringsW(&source, Some(PWSTR(expanded.as_mut_ptr())), length) };
    anyhow::ensure!(written != 0 && written <= length, "could not expand executable path");
    let expanded = String::from_utf16(&expanded[..written as usize - 1])?;
    if !expanded.starts_with('"') {
        let mut candidates = expanded.char_indices().filter(|(_, ch)| ch.is_whitespace()).map(|(at, _)| &expanded[..at])
            .chain(std::iter::once(expanded.as_str()));
        if let Some(path) = candidates.find(|path| std::path::Path::new(path).is_file()) { return Ok(path.to_owned()); }
    }
    let source = HSTRING::from(expanded.as_str());
    let mut count = 0;
    let args = unsafe { CommandLineToArgvW(&source, &mut count) };
    anyhow::ensure!(!args.is_null(), "could not parse executable command line");
    let path = if count > 0 { unsafe { (*args).to_string() } } else { Ok(String::new()) };
    unsafe { LocalFree(HANDLE(args.cast())); }
    let path = path?;
    anyhow::ensure!(!path.is_empty(), "executable path is empty");
    Ok(path)
}

fn search_online(query: &str) -> Result<()> {
    let url = format!("https://www.bing.com/search?q={}", encode_query(query));
    let instance = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(url.as_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (instance.0 as isize) <= 32 {
        bail!("ShellExecuteW failed with {}", instance.0 as isize);
    }
    Ok(())
}

fn encode_query(query: &str) -> String {
    query
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn window(handle: isize, command: WindowCommand) -> Result<()> {
    let hwnd = HWND(handle as *mut core::ffi::c_void);
    unsafe {
        match command {
            WindowCommand::SwitchTo => {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                if !SetForegroundWindow(hwnd).as_bool() {
                    bail!("SetForegroundWindow refused");
                }
            }
            WindowCommand::Minimize => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            WindowCommand::Maximize => {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
            WindowCommand::Close => {
                if !PostMessageW(Some(hwnd), WM_CLOSE as u32, WPARAM(0), LPARAM(0)).as_bool() {
                    bail!("PostMessageW(WM_CLOSE) failed");
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_executable_paths_keep_quotes_and_drop_arguments() {
        assert_eq!(executable_path(r#""C:\Service Fixtures\host.exe" --service "a b""#).unwrap(),
            r"C:\Service Fixtures\host.exe");
        assert!(executable_path("  ").is_err());
        assert!(executable_path("host.exe\0other.exe").is_err());
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(executable_path(r"%SystemRoot%\System32\svchost.exe -k LocalService").unwrap(),
            format!(r"{root}\System32\svchost.exe"));
    }

    #[test]
    fn an_existing_unquoted_executable_can_contain_spaces() {
        let directory = std::env::temp_dir().join(format!("uniproc service path {}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("host.exe");
        std::fs::write(&path, []).unwrap();
        let actual = executable_path(&format!("{} --service", path.display()));
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
        assert_eq!(actual.unwrap(), path.to_string_lossy());
    }

    #[test]
    fn a_query_is_percent_encoded() {
        assert_eq!(encode_query("my app.exe"), "my+app.exe");
        assert_eq!(encode_query("a&b=c"), "a%26b%3Dc");
        assert_eq!(encode_query("проц"), "%D0%BF%D1%80%D0%BE%D1%86");
    }
}
