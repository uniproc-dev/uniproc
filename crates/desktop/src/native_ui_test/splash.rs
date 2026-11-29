use std::{env, fs, thread, time::Duration};

use anyhow::{Context, bail};

use crate::test_agent;

pub(super) fn configure() -> anyhow::Result<()> {
    let command = env::var_os("UNIPROC_NATIVE_SPLASH_STEP")
        .context("The splash fixture needs a service control file")?;
    test_agent::set_up(false);

    match env::var("UNIPROC_NATIVE_SPLASH_MODE").as_deref() {
        Ok("offline") => {}
        Ok("outdated") => test_agent::set_outdated(true),
        Ok("in-process") => test_agent::set_elevated(true),
        Ok("refused") => test_agent::set_relaunch_refused(true),
        Ok("failed") => {
            test_agent::set_elevated(true);
            test_agent::set_in_process_fails(true);
        }
        _ => bail!("Unknown native splash fixture mode"),
    }

    thread::spawn(move || {
        for _ in 0..4800 {
            match fs::read_to_string(&command) {
                Ok(step) if step == "connect" => {
                    test_agent::set_outdated(false);
                    test_agent::set_up(true);
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                _ => thread::sleep(Duration::from_millis(25)),
            }
        }
    });
    Ok(())
}
