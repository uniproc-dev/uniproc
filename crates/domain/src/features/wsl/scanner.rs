use anyhow::Context as _;
use app_contracts::features::wsl::{AgentPresence, DistroRow};
use std::pin::Pin;
use std::time::Duration;
use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub type DistroScan = Pin<Box<dyn Future<Output = anyhow::Result<Vec<DistroRow>>> + Send>>;

pub async fn scan_distros(timeout: Duration) -> anyhow::Result<Vec<DistroRow>> {
    let mut command = Command::new("wsl.exe");
    command.args(["-l", "-v"]);
    command.creation_flags(CREATE_NO_WINDOW);
    command.kill_on_drop(true);

    let output = tokio::time::timeout(timeout, command.output())
        .await
        .with_context(|| format!("wsl.exe did not answer in {timeout:?}"))??;

    let text = decode_utf16le(&output.stdout);

    Ok(parse_wsl_output(&text)
        .into_iter()
        .map(
            |Listed {
                 name,
                 running,
                 is_default,
             }| DistroRow {
                name,
                running,
                is_default,
                agent: AgentPresence::NotChecked,
                metrics: None,
            },
        )
        .collect())
}

fn decode_utf16le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();

    String::from_utf16_lossy(&units)
}

#[derive(Debug, PartialEq)]
pub struct Listed {
    pub name: String,
    pub running: bool,
    pub is_default: bool,
}

pub fn parse_wsl_output(output: &str) -> Vec<Listed> {
    let clean = output.replace('\0', "");

    clean
        .lines()
        .skip(1)
        .filter_map(|line| {
            let parts: Vec<&str> = line.trim().split_whitespace().collect();

            let (name, state, is_default) = match parts.as_slice() {
                ["*", name, state, ..] => (name, state, true),
                [name, state, ..] => (name, state, false),
                _ => return None,
            };

            Some(Listed {
                name: (*name).to_string(),
                running: state.eq_ignore_ascii_case("running"),
                is_default,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(name: &str, running: bool, is_default: bool) -> Listed {
        Listed {
            name: name.to_string(),
            running,
            is_default,
        }
    }

    #[test]
    fn reads_names_running_state_and_the_default() {
        let output = "  NAME      STATE           VERSION\n\
                      * Ubuntu    Running         2\n\
                        Debian    Stopped         2\n";

        assert_eq!(
            parse_wsl_output(output),
            vec![listed("Ubuntu", true, true), listed("Debian", false, false)]
        );
    }

    #[test]
    fn the_default_marker_does_not_shift_the_columns() {
        let starred = parse_wsl_output("HEADER\n* Ubuntu Running 2\n");
        let plain = parse_wsl_output("HEADER\nUbuntu Running 2\n");

        assert_eq!(starred, vec![listed("Ubuntu", true, true)]);
        assert_eq!(plain, vec![listed("Ubuntu", true, false)]);
    }

    #[test]
    fn utf16_padding_and_blank_lines_are_ignored() {
        let output = "N\0A\0M\0E\0\n\0*\0 \0U\0b\0u\0n\0t\0u\0 \0R\0u\0n\0n\0i\0n\0g\0 \02\0\n\n";

        assert_eq!(parse_wsl_output(output), vec![listed("Ubuntu", true, true)]);
    }

    #[test]
    fn a_message_instead_of_a_table_yields_nothing_usable() {
        let output = "Windows Subsystem for Linux has no installed distributions.\n";

        assert!(parse_wsl_output(output).is_empty());
    }

    #[test]
    fn decodes_what_wsl_actually_writes() {
        let utf16: Vec<u8> = "Ubuntu"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();

        assert_eq!(decode_utf16le(&utf16), "Ubuntu");
    }
}
