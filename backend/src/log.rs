//! Diagnostic log of the client in `client.log`, with the previous one kept beside it.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 512 * 1024;

pub struct Log {
    path: PathBuf,
    last: Mutex<HashMap<&'static str, String>>,
}

/// UTC time of a Unix timestamp, as `2026-12-18T22:46:05Z`.
pub fn utc(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Days to a civil date, with years that start in March and eras of 400 years.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

impl Log {
    pub fn new(directory: &Path) -> Self {
        let _ = fs::create_dir_all(directory);
        Self {
            path: directory.join("client.log"),
            last: Mutex::default(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends a line. A log that cannot be written never stops the client.
    pub fn write(&self, text: &str) {
        if fs::metadata(&self.path).is_ok_and(|file| file.len() > MAX_BYTES) {
            let _ = fs::rename(&self.path, self.path.with_extension("log.old"));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let _ = options.open(&self.path).and_then(|mut file| {
            file.write_all(format!("{} {}\n", utc(now), text.replace('\n', " ")).as_bytes())
        });
    }

    /// Appends what a topic says only when it differs from the last time.
    pub fn changed(&self, topic: &'static str, text: String) {
        let Ok(mut last) = self.last.lock() else {
            return;
        };
        if last.get(topic) != Some(&text) {
            self.write(&format!("{topic}: {text}"));
            last.insert(topic, text);
        }
    }
}

#[cfg(test)]
#[path = "../tests/log/mod.rs"]
mod tests;
