use super::fetch::Cancel;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, HANDLE, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows_sys::core::BOOL;

const CANCEL_POLL: Duration = Duration::from_millis(50);

pub(super) struct Pipe {
    file: File,
    deadline: Instant,
    cancel: Cancel,
}

fn is_os_error(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == Some(crate::numeric::to_i32(code))
}

fn cancelled() -> io::Error {
    io::ErrorKind::ConnectionAborted.into()
}

fn closed_as_end(error: io::Error) -> io::Result<usize> {
    if is_os_error(&error, ERROR_BROKEN_PIPE) {
        Ok(0)
    } else {
        Err(error)
    }
}

impl Pipe {
    pub(super) fn open(path: &str, limit: Duration, cancel: Cancel) -> io::Result<Pipe> {
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(path)?;
        Ok(Pipe {
            file,
            deadline: Instant::now() + limit,
            cancel,
        })
    }

    fn handle(&self) -> HANDLE {
        self.file.as_raw_handle()
    }

    fn finish(&self, started: BOOL, overlapped: &OVERLAPPED) -> io::Result<usize> {
        if started == 0 {
            let error = io::Error::last_os_error();
            if !is_os_error(&error, ERROR_IO_PENDING) {
                return closed_as_end(error);
            }
        }
        let mut moved = 0u32;
        loop {
            if self.cancel.is_cancelled() {
                break;
            }
            let left = self.deadline.saturating_duration_since(Instant::now());
            let wait = left.min(CANCEL_POLL);
            // SAFETY: `overlapped` is the request just issued on this open handle and outlives the wait.
            let done = unsafe {
                GetOverlappedResultEx(
                    self.handle(),
                    overlapped,
                    &raw mut moved,
                    crate::numeric::to_u32(wait.as_millis()),
                    0,
                )
            };
            if done != 0 {
                return Ok(crate::numeric::to_usize(moved));
            }
            let error = io::Error::last_os_error();
            if !is_os_error(&error, WAIT_TIMEOUT) && !is_os_error(&error, ERROR_IO_INCOMPLETE) {
                return closed_as_end(error);
            }
            if Instant::now() >= self.deadline {
                break;
            }
        }
        // SAFETY: the request named by `overlapped` is still pending on this open handle.
        unsafe { CancelIoEx(self.handle(), overlapped) };
        // SAFETY: waiting here until the cancelled request settles keeps its buffer and `overlapped` alive for it.
        let settled = unsafe { GetOverlappedResult(self.handle(), overlapped, &raw mut moved, 1) };
        if self.cancel.is_cancelled() {
            return Err(cancelled());
        }
        if settled != 0 && moved > 0 {
            return Ok(crate::numeric::to_usize(moved));
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.is_cancelled() {
            return Err(cancelled());
        }
        let mut overlapped = OVERLAPPED::default();
        // SAFETY: `finish` waits until the request completes or is cancelled, so `buf` and `overlapped` outlive it.
        let started = unsafe {
            ReadFile(
                self.handle(),
                buf.as_mut_ptr(),
                crate::numeric::to_u32(buf.len()),
                std::ptr::null_mut(),
                &raw mut overlapped,
            )
        };
        self.finish(started, &overlapped)
    }
}

impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.cancel.is_cancelled() {
            return Err(cancelled());
        }
        let mut overlapped = OVERLAPPED::default();
        // SAFETY: `finish` waits until the request completes or is cancelled, so `buf` and `overlapped` outlive it.
        let started = unsafe {
            WriteFile(
                self.handle(),
                buf.as_ptr(),
                crate::numeric::to_u32(buf.len()),
                std::ptr::null_mut(),
                &raw mut overlapped,
            )
        };
        self.finish(started, &overlapped)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
pub(super) fn test_server() -> (String, File) {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use std::sync::atomic::{AtomicU64, Ordering};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = format!(
        r"\\.\pipe\ehud-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` is a NUL-terminated name that outlives the call, and null security attributes are allowed.
    let handle = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            std::ptr::null(),
        )
    };
    assert_ne!(handle, INVALID_HANDLE_VALUE, "a test pipe can be created");
    // SAFETY: the handle was just created, is valid and has no other owner.
    let owned = unsafe { OwnedHandle::from_raw_handle(handle) };
    (name, File::from(owned))
}

#[cfg(test)]
pub(super) fn accept(server: &File) {
    use windows_sys::Win32::Foundation::ERROR_PIPE_CONNECTED;
    use windows_sys::Win32::System::Pipes::ConnectNamedPipe;
    // SAFETY: `server` is an open, synchronous pipe handle, so no OVERLAPPED is needed.
    let connected = unsafe { ConnectNamedPipe(server.as_raw_handle(), std::ptr::null_mut()) };
    if connected == 0 {
        let error = io::Error::last_os_error();
        assert!(is_os_error(&error, ERROR_PIPE_CONNECTED), "{error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    #[test]
    fn a_read_with_no_answer_gives_up_at_the_deadline() {
        let (name, _server) = test_server();
        let mut pipe = Pipe::open(&name, Duration::from_millis(50), Cancel::default())
            .expect("the test pipe opens");
        let started = Instant::now();
        let mut byte = [0u8; 1];
        assert_eq!(
            pipe.read(&mut byte).map_err(|error| error.kind()),
            Err(io::ErrorKind::TimedOut)
        );
        assert!(started.elapsed() < Duration::from_mins(1));
    }

    #[test]
    fn a_cancelled_read_aborts_before_the_deadline() {
        let (name, _server) = test_server();
        let cancel = Cancel::default();
        let mut pipe = Pipe::open(&name, Duration::from_secs(20), cancel.clone())
            .expect("the test pipe opens");
        let trigger = cancel;
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            trigger.cancel();
        });
        let started = Instant::now();
        let mut byte = [0u8; 1];
        assert_eq!(
            pipe.read(&mut byte).map_err(|error| error.kind()),
            Err(io::ErrorKind::ConnectionAborted)
        );
        canceller.join().expect("canceller thread exits cleanly");
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(
            pipe.write_all(b"hi\n").map_err(|error| error.kind()),
            Err(io::ErrorKind::ConnectionAborted)
        );
        let mut reader = io::BufReader::new(pipe);
        let mut line = String::new();
        assert_eq!(
            reader.read_line(&mut line).map_err(|error| error.kind()),
            Err(io::ErrorKind::ConnectionAborted)
        );
    }

    #[test]
    fn data_flows_both_ways_and_a_closed_server_reads_as_the_end() {
        let (name, mut server) = test_server();
        let mut pipe = Pipe::open(&name, Duration::from_mins(1), Cancel::default())
            .expect("the test pipe opens");
        pipe.write_all(b"hi\n").expect("the request is written");
        let mut asked = [0u8; 3];
        server.read_exact(&mut asked).expect("the server reads it");
        assert_eq!(&asked, b"hi\n");
        server.write_all(b"ok").expect("the server answers");
        let mut answer = [0u8; 2];
        pipe.read_exact(&mut answer).expect("the answer arrives");
        assert_eq!(&answer, b"ok");
        drop(server);
        let mut rest = [0u8; 1];
        assert_eq!(pipe.read(&mut rest).map_err(|error| error.kind()), Ok(0));
    }
}
