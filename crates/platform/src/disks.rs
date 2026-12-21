//! The disks of a machine, where they are not all under one top.

use std::path::PathBuf;

/// Where each disk begins, on a system that has a top for each (Windows: `C:\`, `D:\`), a
/// disk with nothing in it included. Empty where everything is under one top. Asks the
/// system which letters are taken and reads no disk.
pub fn tops() -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        // SAFETY: takes nothing and gives a number, one bit for each letter.
        let taken = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        ('A'..='Z')
            .enumerate()
            .filter(|(bit, _)| taken & (1 << bit) != 0)
            .map(|(_, letter)| PathBuf::from(format!("{letter}:\\")))
            .collect()
    }
    #[cfg(not(target_os = "windows"))]
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_with_one_top_has_none_to_list() {
        if cfg!(target_os = "windows") {
            // The disk this runs from is among them, as its top is written.
            let here = std::env::temp_dir();
            assert!(
                tops().iter().any(|top| here.starts_with(top)),
                "{:?}",
                tops()
            );
        } else {
            assert_eq!(tops(), Vec::<PathBuf>::new());
        }
    }
}
