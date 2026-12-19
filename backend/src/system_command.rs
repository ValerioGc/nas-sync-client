use std::{
    io::{Read, Seek},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const MAX_OUTPUT: u64 = 65536;

/// Toolkit settings an AppImage makes for itself, without naming its folder.
const APPIMAGE_ONLY: [&str; 2] = ["GDK_BACKEND", "GTK_THEME"];

/// The variables an AppImage changed for its own libraries, with the value for other programs.
fn restored(
    variables: impl Iterator<Item = (String, String)>,
    appdir: &str,
) -> Vec<(String, Option<String>)> {
    variables
        .filter(|(name, value)| value.contains(appdir) || APPIMAGE_ONLY.contains(&name.as_str()))
        .map(|(name, value)| {
            let outside: Vec<&str> = value
                .split(':')
                .filter(|part| !part.is_empty() && !part.contains(appdir))
                .collect();
            let kept = !outside.is_empty() && !APPIMAGE_ONLY.contains(&name.as_str());
            (name, kept.then(|| outside.join(":")))
        })
        .collect()
}

/// Gives a program of the system the environment it would have outside an AppImage.
pub fn outside_appimage(command: &mut Command) {
    if let Some(appdir) = std::env::var("APPDIR").ok().filter(|path| !path.is_empty()) {
        let variables = std::env::vars_os().filter_map(|(name, value)| {
            Some((name.into_string().ok()?, value.into_string().ok()?))
        });
        for (name, value) in restored(variables, &appdir) {
            let _ = match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
}

/// A file avoids pipe backpressure and reader threads that could outlive a timeout.
pub fn output(command: &mut Command, timeout: Duration) -> Option<Vec<u8>> {
    let mut capture = tempfile::NamedTempFile::new().ok()?;
    let stdout = capture.as_file().try_clone().ok()?;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => {
                thread::sleep(
                    Duration::from_millis(10).min(timeout.saturating_sub(started.elapsed())),
                );
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if !status.success() {
        return None;
    }
    capture.as_file_mut().rewind().ok()?;
    let mut bytes = Vec::new();
    capture
        .as_file_mut()
        .take(MAX_OUTPUT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_OUTPUT).then_some(bytes)
}

#[cfg(test)]
#[path = "../tests/system_command/mod.rs"]
mod tests;
