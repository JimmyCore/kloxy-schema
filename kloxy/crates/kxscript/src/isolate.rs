//! Windows process boundary. Only two pipe endpoints pass to the child.
use std::io::{PipeReader, PipeWriter};
use std::os::windows::{
    ffi::OsStrExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
};
extern "C" {
    fn kx_single_input(file: RawHandle, expected: *const u16) -> i32;
    fn kx_restricted() -> i32;
    fn kx_completed(process: RawHandle) -> i32;
    fn kx_network_denied(port: u16) -> i32;
    fn kx_start(image: *const u16, input: RawHandle, output: RawHandle, owner: *mut RawHandle, process: *mut RawHandle) -> u32;
}
pub fn single_input(file: &std::fs::File, path: &std::path::Path) -> bool {
    let expected: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // Both borrowed inputs remain alive for the synchronous check.
    unsafe { kx_single_input(file.as_raw_handle(), expected.as_ptr()) != 0 }
}

pub struct Child {
    pub input: PipeWriter,
    pub output: PipeReader,
    pub job: OwnedHandle,
    pub process: OwnedHandle,
}
pub fn launch() -> std::io::Result<Child> {
    let image = std::env::current_exe()?;
    let image: Vec<_> = image.as_os_str().encode_wide().chain([0]).collect();
    let (reader, input) = std::io::pipe()?;
    let (output, writer) = std::io::pipe()?;
    let mut job = std::ptr::null_mut();
    let mut process = std::ptr::null_mut();
    // The launcher duplicates both live endpoints and transfers two handles only on success.
    unsafe {
        let error = kx_start(image.as_ptr(), reader.as_raw_handle(), writer.as_raw_handle(), &mut job, &mut process);
        if error != 0 {
            return Err(std::io::Error::from_raw_os_error(error as i32));
        }
        Ok(Child { input, output, job: OwnedHandle::from_raw_handle(job), process: OwnedHandle::from_raw_handle(process) })
    }
}

pub fn restricted() -> bool {
    // Queries the current process token and enclosing job.
    unsafe { kx_restricted() != 0 }
}
pub fn completed(process: &OwnedHandle) -> bool {
    // The handle stays valid until the wait returns.
    unsafe { kx_completed(process.as_raw_handle()) != 0 }
}

pub fn network_denied(port: u16) -> bool {
    // Connect only to the temporary listener on loopback.
    unsafe { kx_network_denied(port) != 0 }
}
