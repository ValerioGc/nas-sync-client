//! Opens a folder of the computer in the file manager of the system.

use crate::{error::ClientError, system_command};
use std::{
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "windows")]
const PROGRAM: &str = "explorer";
#[cfg(not(target_os = "windows"))]
const PROGRAM: &str = "xdg-open";

/// Time for the program to report a failure. Some file managers keep it running until closed.
const ANSWER: Duration = Duration::from_secs(3);

/// `explorer` answers with a failure also when it opens the folder.
fn refused(child: &mut Child) -> bool {
    let deadline = Instant::now() + ANSWER;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return !status.success() && !cfg!(target_os = "windows"),
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(_) => return true,
        }
    }
    false
}

fn open_with(program: &str, folder: &Path) -> Result<(), ClientError> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(ClientError::FolderNotOpened);
    }
    let mut command = Command::new(program);
    command
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    system_command::outside_appimage(&mut command);
    let mut child = command.spawn().map_err(|_| ClientError::FolderNotOpened)?;
    if refused(&mut child) {
        return Err(ClientError::FolderNotOpened);
    }
    thread::spawn(move || child.wait());
    Ok(())
}

pub fn open(folder: &Path) -> Result<(), ClientError> {
    open_with(PROGRAM, folder)
}

#[cfg(test)]
#[path = "../tests/opener/mod.rs"]
mod tests;
