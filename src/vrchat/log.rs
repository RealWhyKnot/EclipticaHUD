use std::fs::File;
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
const CHUNK: usize = 65536;
const RESCAN: Duration = Duration::from_secs(1);
const MAX_LINE: usize = 1 << 20;
const DRAINS: u8 = 5;

pub(crate) fn log_directory() -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE")?;
    Some(Path::new(&profile).join("AppData/LocalLow/VRChat/VRChat"))
}

pub(crate) fn all_logs(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut logs: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("output_log_") && name.ends_with(".txt")
        })
        .map(|entry| entry.path())
        .collect();
    logs.sort();
    logs
}

pub(crate) fn newest_log(directory: &Path) -> Option<PathBuf> {
    all_logs(directory).pop()
}

pub(crate) fn open_shared(path: &Path) -> std::io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_ALL)
        .open(path)
}

pub(crate) fn read_lines(path: &Path, visit: impl FnMut(&str)) -> std::io::Result<()> {
    read_lines_from(std::io::BufReader::new(open_shared(path)?), visit)
}

fn read_lines_from(mut reader: impl BufRead, mut visit: impl FnMut(&str)) -> std::io::Result<()> {
    let mut raw = Vec::new();
    while (&mut reader)
        .take(crate::numeric::to_u64(MAX_LINE) + 1)
        .read_until(b'\n', &mut raw)?
        > 0
    {
        let line = raw.strip_suffix(b"\n").unwrap_or(&raw);
        if line.len() <= MAX_LINE {
            visit(String::from_utf8_lossy(line).trim_end_matches(['\r', '\n']));
        } else {
            reader.skip_until(b'\n')?;
        }
        raw.clear();
    }
    Ok(())
}

fn file_id(file: &File) -> Option<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    // SAFETY: BY_HANDLE_FILE_INFORMATION is plain data for which all zeroes is a valid value.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle is open for as long as `file`, and `info` is a live struct.
    let is_ok =
        unsafe { GetFileInformationByHandle(file.as_raw_handle().cast(), &raw mut info) } != 0;
    is_ok.then_some((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

#[derive(Default)]
pub(crate) struct LogWatch {
    directory: Option<PathBuf>,
    pub path: Option<PathBuf>,
    pub pass: u64,
    file: Option<File>,
    offset: u64,
    carry: Vec<u8>,
    should_skip: bool,
    drains: u8,
    scanned: Option<Instant>,
    rescan: Duration,
}

impl LogWatch {
    pub(crate) fn new() -> Self {
        LogWatch {
            directory: log_directory(),
            rescan: RESCAN,
            ..Default::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn for_directory(directory: PathBuf) -> Self {
        LogWatch {
            directory: Some(directory),
            ..Default::default()
        }
    }

    pub(crate) fn poll(&mut self, mut on_line: impl FnMut(&str)) -> bool {
        let Some(directory) = self.directory.as_deref() else {
            return false;
        };
        let is_due = self
            .scanned
            .is_none_or(|scanned_at| scanned_at.elapsed() >= self.rescan);
        if is_due {
            self.scanned = Some(Instant::now());
            let newest = newest_log(directory);
            if newest.is_some() && (newest != self.path || !self.is_same_file()) {
                if self.drains < DRAINS && self.read_new(&mut on_line) {
                    self.drains += 1;
                    self.scanned = None;
                    return false;
                }
                let was_rotated = self.path.is_some();
                self.file = newest.as_deref().and_then(|path| open_shared(path).ok());
                self.path = newest;
                self.offset = 0;
                self.pass += 1;
                self.carry.clear();
                self.should_skip = false;
                self.drains = 0;
                if was_rotated {
                    return true;
                }
            }
        }
        self.read_new(&mut on_line);
        false
    }

    fn is_same_file(&self) -> bool {
        let (Some(path), Some(file)) = (self.path.as_deref(), self.file.as_ref()) else {
            return true;
        };
        match (
            open_shared(path).ok().and_then(|opened| file_id(&opened)),
            file_id(file),
        ) {
            (Some(now), Some(open)) => now == open,
            _ => true,
        }
    }

    fn read_new(&mut self, on_line: &mut impl FnMut(&str)) -> bool {
        let mut has_read = false;
        let Some(file) = self.file.as_mut() else {
            return false;
        };
        let len = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(_) => return false,
        };
        if len < self.offset {
            self.offset = 0;
            self.pass += 1;
            self.carry.clear();
            self.should_skip = false;
        }
        if len == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return false;
        }
        let mut buf = vec![0u8; CHUNK];
        while self.offset < len {
            let read = match file.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(read) => read,
            };
            has_read = true;
            self.offset += crate::numeric::to_u64(read);
            let mut data = &buf[..read];
            while let Some(newline) = data.iter().position(|&byte| byte == b'\n') {
                let (head, tail) = data.split_at(newline);
                data = &tail[1..];
                if std::mem::take(&mut self.should_skip) {
                    continue;
                }
                if self.carry.len() + head.len() > MAX_LINE {
                    self.carry = Vec::new();
                } else if self.carry.is_empty() {
                    emit(head, on_line);
                } else {
                    self.carry.extend_from_slice(head);
                    let whole = std::mem::take(&mut self.carry);
                    emit(&whole, on_line);
                }
            }
            if self.should_skip {
                continue;
            }
            if self.carry.len() + data.len() > MAX_LINE {
                self.carry = Vec::new();
                self.should_skip = true;
            } else {
                self.carry.extend_from_slice(data);
            }
        }
        has_read
    }
}

fn emit(bytes: &[u8], on_line: &mut impl FnMut(&str)) {
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => on_line(text),
        Err(_) => on_line(&String::from_utf8_lossy(bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn watch_for(directory: &Path) -> LogWatch {
        LogWatch::for_directory(directory.to_path_buf())
    }

    fn collect(watch: &mut LogWatch) -> (Vec<String>, bool) {
        let mut out = Vec::new();
        let rotated = watch.poll(|line| out.push(line.to_string()));
        (out, rotated)
    }

    #[test]
    fn tail_partial_and_rotation() {
        let directory = std::env::temp_dir().join(format!("ehud_test_{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let first_log = directory.join("output_log_2026-01-01_00-00-00.txt");
        let mut first_file = File::create(&first_log).unwrap();
        first_file
            .write_all("line one\r\nline two\nparti".as_bytes())
            .unwrap();
        first_file.flush().unwrap();

        let mut watch = watch_for(&directory);
        let (lines, rotated) = collect(&mut watch);
        assert_eq!(lines, ["line one", "line two"]);
        assert!(!rotated);

        first_file.write_all("al done\n".as_bytes()).unwrap();
        first_file.flush().unwrap();
        assert_eq!(
            collect(&mut watch),
            (vec!["partial done".to_string()], false)
        );
        assert_eq!(collect(&mut watch), (Vec::new(), false));

        let second_log = directory.join("output_log_2026-01-02_00-00-00.txt");
        std::fs::write(&second_log, "fresh \u{1d04}\u{29c} log\n").unwrap();
        let future = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        File::options()
            .write(true)
            .open(&second_log)
            .unwrap()
            .set_modified(future)
            .unwrap();
        assert_eq!(collect(&mut watch), (Vec::new(), true));
        assert_eq!(
            collect(&mut watch),
            (vec!["fresh \u{1d04}\u{29c} log".to_string()], false)
        );
        assert_eq!(watch.path.as_deref(), Some(second_log.as_path()));
        assert_eq!(all_logs(&directory), [first_log, second_log.clone()]);

        drop(first_file);
        std::fs::remove_dir_all(&directory).unwrap();
        assert_eq!(collect(&mut watch), (Vec::new(), false));
        assert_eq!(watch.path.as_deref(), Some(second_log.as_path()));
    }

    #[test]
    fn newest_by_name_not_mtime() {
        let directory = std::env::temp_dir().join(format!("ehud_names_{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let old = directory.join("output_log_2026-01-01_00-00-00.txt");
        let new = directory.join("output_log_2026-01-02_00-00-00.txt");
        std::fs::write(&new, "b\n").unwrap();
        std::fs::write(&old, "a\n").unwrap();
        let future = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(future)
            .unwrap();
        assert_eq!(newest_log(&directory).as_deref(), Some(new.as_path()));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn rescan_is_throttled() {
        let directory = std::env::temp_dir().join(format!("ehud_throttle_{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("output_log_2026-01-01_00-00-00.txt"), "a\n").unwrap();
        let mut watch = LogWatch {
            directory: Some(directory.clone()),
            rescan: Duration::from_secs(60),
            ..Default::default()
        };
        assert_eq!(collect(&mut watch), (vec!["a".to_string()], false));
        std::fs::write(directory.join("output_log_2026-01-02_00-00-00.txt"), "b\n").unwrap();
        assert_eq!(collect(&mut watch), (Vec::new(), false));
        watch.scanned = None;
        assert_eq!(collect(&mut watch), (Vec::new(), true));
        assert_eq!(collect(&mut watch), (vec!["b".to_string()], false));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    fn append(path: &Path, bytes: &[u8]) {
        File::options()
            .append(true)
            .open(path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }

    #[test]
    fn oversized_line_is_dropped_and_resyncs() {
        let directory = std::env::temp_dir().join(format!("ehud_long_{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let log = directory.join("output_log_2026-01-01_00-00-00.txt");
        let mut start = b"before\n".to_vec();
        start.extend(std::iter::repeat_n(b'x', MAX_LINE + 10));
        std::fs::write(&log, &start).unwrap();
        let mut watch = watch_for(&directory);
        assert_eq!(collect(&mut watch), (vec!["before".to_string()], false));
        assert!(watch.should_skip && watch.carry.capacity() == 0);
        for _ in 0..3 {
            append(&log, &vec![b'y'; CHUNK * 3]);
            assert_eq!(collect(&mut watch), (Vec::new(), false));
            assert_eq!(watch.carry.capacity(), 0);
        }
        append(&log, b"end of junk\nafter\r\npart");
        assert_eq!(collect(&mut watch), (vec!["after".to_string()], false));
        assert_eq!(watch.carry, b"part");

        let mut edge = b"ial\n".to_vec();
        edge.extend(std::iter::repeat_n(b'a', MAX_LINE - 1));
        edge.extend(b"\r\n");
        edge.extend(std::iter::repeat_n(b'b', MAX_LINE + 1));
        edge.extend(b"\nlast\n");
        append(&log, &edge);
        let (lines, _) = collect(&mut watch);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "partial");
        assert_eq!(lines[1].len(), MAX_LINE - 1);
        assert_eq!(lines[2], "last");
        assert!(!watch.should_skip && watch.carry.is_empty());

        append(&log, &vec![b'c'; MAX_LINE - 4]);
        assert_eq!(collect(&mut watch), (Vec::new(), false));
        append(&log, b"dddd");
        assert_eq!(collect(&mut watch), (Vec::new(), false));
        append(&log, b"e\nok\n");
        assert_eq!(collect(&mut watch), (vec!["ok".to_string()], false));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn read_lines_drops_oversized_lines() {
        let mut data = b"a\r\n".to_vec();
        data.extend(std::iter::repeat_n(b'x', MAX_LINE + 1));
        data.extend(b"\nb\n");
        data.extend(std::iter::repeat_n(b'y', MAX_LINE));
        data.extend(b"\n");
        data.extend(std::iter::repeat_n(b'z', MAX_LINE * 2));
        data.extend(b"\nc\n");
        data.extend(std::iter::repeat_n(b'w', MAX_LINE + 5));
        let mut got = Vec::new();
        read_lines_from(std::io::Cursor::new(data), |line| {
            got.push(line.to_string());
        })
        .unwrap();
        assert_eq!(got.len(), 4);
        assert_eq!(got[..2], ["a", "b"]);
        assert_eq!(got[2].len(), MAX_LINE);
        assert_eq!(got[3], "c");
        let mut got = Vec::new();
        read_lines_from(std::io::Cursor::new(b"one\ntwo".to_vec()), |line| {
            got.push(line.to_string());
        })
        .unwrap();
        assert_eq!(got, ["one", "two"]);
    }

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(std::string::ToString::to_string).collect()
    }

    fn rotation_directory(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let directory = std::env::temp_dir().join(format!("ehud_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let old = directory.join("output_log_2026-01-01_00-00-00.txt");
        let new = directory.join("output_log_2026-01-02_00-00-00.txt");
        (directory, old, new)
    }

    #[test]
    fn old_file_grows_after_the_new_one_appears() {
        let (directory, old, new) = rotation_directory("drain");
        std::fs::write(&old, "one\n").unwrap();
        let mut watch = watch_for(&directory);
        assert_eq!(collect(&mut watch), (lines(&["one"]), false));
        std::fs::write(&new, "fresh\n").unwrap();
        append(&old, b"boss down\n");
        assert_eq!(collect(&mut watch), (lines(&["boss down"]), false));
        assert_eq!(watch.path.as_deref(), Some(old.as_path()));
        append(&old, b"session end\n");
        assert_eq!(collect(&mut watch), (lines(&["session end"]), false));
        assert_eq!(collect(&mut watch), (Vec::new(), true));
        assert_eq!(watch.path.as_deref(), Some(new.as_path()));
        append(&old, b"too late\n");
        assert_eq!(collect(&mut watch), (lines(&["fresh"]), false));
        assert_eq!(collect(&mut watch), (Vec::new(), false));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn a_busy_old_file_cannot_hold_the_switch() {
        let (directory, old, new) = rotation_directory("busy");
        std::fs::write(&old, "one\n").unwrap();
        let mut watch = watch_for(&directory);
        collect(&mut watch);
        std::fs::write(&new, "fresh\n").unwrap();
        for index in 0..DRAINS {
            append(&old, format!("still going {index}\n").as_bytes());
            assert_eq!(
                collect(&mut watch),
                (vec![format!("still going {index}")], false)
            );
        }
        append(&old, b"more\n");
        assert_eq!(collect(&mut watch), (Vec::new(), true));
        assert_eq!(collect(&mut watch), (lines(&["fresh"]), false));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn rotation_middle_line() {
        let (directory, old, new) = rotation_directory("midline");
        std::fs::write(&old, "one\nboss ki").unwrap();
        let mut watch = watch_for(&directory);
        assert_eq!(collect(&mut watch), (lines(&["one"]), false));
        std::fs::write(&new, "fresh\n").unwrap();
        append(&old, b"lled\ncut of");
        assert_eq!(collect(&mut watch), (lines(&["boss killed"]), false));
        assert_eq!(watch.carry, b"cut of");
        assert_eq!(collect(&mut watch), (Vec::new(), true));
        assert_eq!(watch.carry.len(), 0);
        assert_eq!(collect(&mut watch), (lines(&["fresh"]), false));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn replaced_in_place_is_read_from_the_start() {
        let (directory, old, _) = rotation_directory("replace");
        std::fs::write(&old, "first\n").unwrap();
        let mut watch = watch_for(&directory);
        assert_eq!(collect(&mut watch), (lines(&["first"]), false));
        let pass = watch.pass;
        append(&old, b"last words\n");
        std::fs::remove_file(&old).unwrap();
        std::fs::write(&old, "brand new\n").unwrap();
        assert_eq!(collect(&mut watch), (lines(&["last words"]), false));
        assert_eq!(collect(&mut watch), (Vec::new(), true));
        assert_eq!(watch.pass, pass + 1);
        assert_eq!(collect(&mut watch), (lines(&["brand new"]), false));
        assert_eq!(collect(&mut watch), (Vec::new(), false));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn truncated_file_is_read_again() {
        let (directory, old, _) = rotation_directory("truncate");
        std::fs::write(&old, "aaaa\nbbbb\npart").unwrap();
        let mut watch = watch_for(&directory);
        assert_eq!(collect(&mut watch), (lines(&["aaaa", "bbbb"]), false));
        let pass = watch.pass;
        File::options()
            .write(true)
            .truncate(true)
            .open(&old)
            .unwrap()
            .write_all(b"c\n")
            .unwrap();
        assert_eq!(collect(&mut watch), (lines(&["c"]), false));
        assert_eq!(watch.pass, pass + 1);
        assert_eq!(watch.path.as_deref(), Some(old.as_path()));
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
