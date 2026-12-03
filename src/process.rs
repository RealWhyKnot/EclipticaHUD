use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

pub(crate) fn is_running(exe: &str) -> bool {
    // SAFETY: the snapshot handle is checked and closed here, and `entry` has its size set before the first call.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = crate::numeric::to_u32(std::mem::size_of::<PROCESSENTRY32W>());
        let mut was_found = false;
        let mut has_more = Process32FirstW(snapshot, &raw mut entry) != 0;
        while has_more && !was_found {
            let name: Vec<u16> = entry
                .szExeFile
                .iter()
                .copied()
                .take_while(|&unit| unit != 0)
                .collect();
            let name = String::from_utf16_lossy(&name);
            was_found = name.eq_ignore_ascii_case(exe);
            has_more = Process32NextW(snapshot, &raw mut entry) != 0;
        }
        CloseHandle(snapshot);
        was_found
    }
}
