//! Match the installer by executable name, including older releases that
//! cannot participate in an application-level lock.
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    },
};

fn other_instance(entry: &PROCESSENTRY32W) -> bool {
    let end = entry
        .szExeFile
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szExeFile.len());
    entry.th32ProcessID != std::process::id()
        && String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("daena.exe")
}

pub(crate) fn can_install() -> bool {
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: ToolHelp receives a correctly sized writable entry. The snapshot
    // stays open for the iteration and is closed exactly once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
        while ok {
            if other_instance(&entry) {
                ok = false;
                break;
            }
            if Process32NextW(snapshot, &mut entry) == 0 {
                ok = GetLastError() == ERROR_NO_MORE_FILES;
                break;
            }
        }
        CloseHandle(snapshot);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_update_excludes_only_the_current_daena_process() {
        let mut entry = PROCESSENTRY32W::default();
        for (out, c) in entry.szExeFile.iter_mut().zip("Daena.EXE".encode_utf16()) {
            *out = c;
        }
        entry.th32ProcessID = std::process::id();
        assert!(!other_instance(&entry));
        entry.th32ProcessID += 1;
        assert!(other_instance(&entry));
        entry.szExeFile[0] = b'x' as u16;
        assert!(!other_instance(&entry));
    }
}
