//! Ending a program together with those it started, on Windows: a job object holds them all.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::process::Child;

windows_core::link!("kernel32.dll" "system" fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> RawHandle);
windows_core::link!("kernel32.dll" "system" fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32);
windows_core::link!("kernel32.dll" "system" fn TerminateJobObject(job: RawHandle, code: u32) -> i32);

/// A program, and all that it starts from then on. What still runs when it is dropped goes on.
pub struct Job(OwnedHandle);

impl Job {
    /// To call as soon as `child` has started: what it started before is not in the job. The launcher
    /// of git takes about a millisecond to start git, and this takes a few hundredths of one.
    pub fn of(child: &Child) -> io::Result<Job> {
        // SAFETY: without attributes nor name, a new job, that nothing else holds.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle was just created, and is only given here.
        let job = Job(unsafe { OwnedHandle::from_raw_handle(job) });
        // SAFETY: both handles are open as long as what holds them, `job` and `child`.
        match unsafe { AssignProcessToJobObject(job.0.as_raw_handle(), child.as_raw_handle()) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(job),
        }
    }

    /// Ends them all.
    pub fn end(&self) {
        // SAFETY: the handle is open as long as `self`.
        unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
    }
}
