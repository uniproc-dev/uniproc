use anyhow::Result;
use std::path::Path;
use windows_core::HSTRING;

pub fn executable_path(command: &str) -> Result<String> {
    use crate::bindings::{CommandLineToArgvW, ExpandEnvironmentStringsW, HANDLE, LocalFree};
    use windows_core::PWSTR;
    let command = command.trim();
    anyhow::ensure!(
        !command.is_empty() && !command.contains('\0'),
        "invalid executable command line"
    );

    let source = HSTRING::from(command);
    let length = unsafe { ExpandEnvironmentStringsW(&source, None, 0) };
    anyhow::ensure!(length != 0, "could not expand executable path");
    let mut expanded = vec![0u16; length as usize];
    let written =
        unsafe { ExpandEnvironmentStringsW(&source, Some(PWSTR(expanded.as_mut_ptr())), length) };
    anyhow::ensure!(
        written != 0 && written <= length,
        "could not expand executable path"
    );

    let expanded = String::from_utf16(&expanded[..written as usize - 1])?;

    if !expanded.starts_with('"') {
        let mut candidates = expanded
            .char_indices()
            .filter(|(_, ch)| ch.is_whitespace())
            .map(|(at, _)| &expanded[..at])
            .chain(std::iter::once(expanded.as_str()));

        if let Some(path) = candidates.find(|path| Path::new(path).is_file()) {
            return Ok(path.to_owned());
        }
    }

    let source = HSTRING::from(expanded.as_str());
    let mut count = 0;
    let args = unsafe { CommandLineToArgvW(&source, &mut count) };
    anyhow::ensure!(!args.is_null(), "could not parse executable command line");
    let path = if count > 0 {
        unsafe { (*args).to_string() }
    } else {
        Ok(String::new())
    };
    unsafe {
        LocalFree(HANDLE(args.cast()));
    }

    let path = path?;
    anyhow::ensure!(!path.is_empty(), "executable path is empty");

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_executable_paths_keep_quotes_and_drop_arguments() {
        assert_eq!(
            executable_path(r#""C:\Service Fixtures\host.exe" --service "a b""#).unwrap(),
            r"C:\Service Fixtures\host.exe"
        );
        assert!(executable_path("  ").is_err());
        assert!(executable_path("host.exe\0other.exe").is_err());
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(
            executable_path(r"%SystemRoot%\System32\svchost.exe -k LocalService").unwrap(),
            format!(r"{root}\System32\svchost.exe")
        );
    }

    #[test]
    fn an_existing_unquoted_executable_can_contain_spaces() {
        let directory =
            std::env::temp_dir().join(format!("uniproc service path {}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("host.exe");
        std::fs::write(&path, []).unwrap();
        let actual = executable_path(&format!("{} --service", path.display()));
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
        assert_eq!(actual.unwrap(), path.to_string_lossy());
    }
}
