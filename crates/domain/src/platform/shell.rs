use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Arc;
use std::thread::Builder;

use anyhow::{Result, bail};
use app_contracts::features::processes::WindowCommand;
use windows_core::{HSTRING, PCWSTR};

use crate::bindings::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, HWND, IsIconic, LPARAM, PostMessageW, SHOP_FILEPATH,
    SHObjectProperties, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow,
    ShellExecuteW, ShowWindow, WM_CLOSE, WPARAM,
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
    Window {
        handle: isize,
        command: WindowCommand,
    },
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
    Builder::new()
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
        SHObjectProperties(
            None,
            SHOP_FILEPATH as u32,
            &HSTRING::from(path),
            PCWSTR::null(),
        )
    };

    if !shown.as_bool() {
        bail!("SHObjectProperties refused {path}");
    }

    Ok(())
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
    fn a_query_is_percent_encoded() {
        assert_eq!(encode_query("my app.exe"), "my+app.exe");
        assert_eq!(encode_query("a&b=c"), "a%26b%3Dc");
        assert_eq!(encode_query("проц"), "%D0%BF%D1%80%D0%BE%D1%86");
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub file: String,
    pub args: String,
}

impl Launch {
    pub fn new(file: impl Into<String>, args: &str) -> Self {
        Self {
            file: file.into(),
            args: args.to_owned(),
        }
    }
}

pub fn launch(launch: Launch) {
    let spawned = std::thread::Builder::new()
        .name("system-tool".into())
        .spawn(move || {
            if let Err(err) = shell_open(&launch) {
                tracing::warn!(?launch, %err, "system tool did not start");
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "system tool launcher thread did not start");
    }
}

fn shell_open(launch: &Launch) -> Result<()> {
    let args = HSTRING::from(launch.args.as_str());
    let instance = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32);
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(launch.file.as_str()),
            if launch.args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(args.as_ptr())
            },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (instance.0 as isize) <= 32 {
        bail!("ShellExecuteW failed with {}", instance.0 as isize);
    }
    Ok(())
}
