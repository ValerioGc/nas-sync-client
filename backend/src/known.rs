//! The files each synced folder already has, to tell a new file from a modified one. The engine
//! reports both as modified.
//!
//! Only a 64-bit hash of each path is kept, 8 bytes in a file per folder. A hash written again
//! removes the previous one, so a change only adds bytes to the file.

use crate::history::Entry;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

const RECORD: usize = 8;

#[derive(Debug)]
pub struct Known {
    directory: PathBuf,
    folders: HashMap<String, HashSet<u64>>,
}

/// FNV-1a, the same at every start of the client.
pub fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn toggled(bytes: &[u8]) -> HashSet<u64> {
    let mut files = HashSet::new();
    for record in bytes.as_chunks::<RECORD>().0 {
        let file = u64::from_le_bytes(*record);
        if !files.remove(&file) {
            files.insert(file);
        }
    }
    files
}

impl Known {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            folders: HashMap::new(),
        }
    }

    /// The identity of a folder comes from the NAS, so it never becomes a file name as it is.
    fn path(&self, folder: &str) -> PathBuf {
        self.directory.join(format!("{:016x}", hash(folder)))
    }

    /// Whether the files of a folder are known, reading them the first time.
    pub fn has(&mut self, folder: &str) -> bool {
        if self.folders.contains_key(folder) {
            return true;
        }
        let Ok(bytes) = fs::read(self.path(folder)) else {
            return false;
        };
        let files = toggled(&bytes);
        if bytes.len() != files.len() * RECORD {
            self.write(folder, &files);
        }
        self.folders.insert(folder.to_owned(), files);
        true
    }

    /// Notes all the files a folder has.
    pub fn learn<'a>(&mut self, folder: &str, paths: impl IntoIterator<Item = &'a str>) {
        let files: HashSet<u64> = paths.into_iter().map(hash).collect();
        self.write(folder, &files);
        self.folders.insert(folder.to_owned(), files);
    }

    fn write(&self, folder: &str, files: &HashSet<u64>) {
        let bytes: Vec<u8> = files.iter().flat_map(|file| file.to_le_bytes()).collect();
        let _ =
            fs::create_dir_all(&self.directory).and_then(|()| fs::write(self.path(folder), bytes));
    }

    /// Corrects the action of an entry and notes what it did to the files of its folder.
    pub fn label(&mut self, entry: &mut Entry) {
        let path = self.path(&entry.folder);
        let Some(files) = self.folders.get_mut(&entry.folder) else {
            return;
        };
        let file = hash(&entry.path);
        let changed = match entry.action.as_str() {
            "deleted" => files.remove(&file),
            "added" | "modified" => {
                let new = files.insert(file);
                entry.action = if new { "added" } else { "modified" }.to_owned();
                new
            }
            _ => false,
        };
        if changed {
            let _ = OpenOptions::new()
                .append(true)
                .open(path)
                .and_then(|mut known| known.write_all(&file.to_le_bytes()));
        }
    }

    /// Forgets the folders no longer synced.
    pub fn retain_folders(&mut self, folders: &[String]) {
        self.folders.retain(|folder, _| folders.contains(folder));
        let kept: Vec<PathBuf> = folders.iter().map(|folder| self.path(folder)).collect();
        for file in fs::read_dir(&self.directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            if !kept.contains(&file.path()) {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/known/mod.rs"]
mod tests;
