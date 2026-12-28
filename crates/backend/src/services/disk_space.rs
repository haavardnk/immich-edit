use std::ffi::CString;
use std::io;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub const DISK_RESERVE: u64 = 2 * 1024 * 1024 * 1024;

pub fn spare_bytes(path: &Path) -> io::Result<u64> {
    Ok(available_bytes(path)?.saturating_sub(DISK_RESERVE))
}

#[allow(clippy::unnecessary_cast)]
pub fn available_bytes(path: &Path) -> io::Result<u64> {
    let path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut stat = MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let stat = unsafe { stat.assume_init() };
    Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_free_space_of_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        if available_bytes(dir.path()).unwrap() == 0 {
            panic!("a temp folder has no free space");
        }
        if available_bytes(&dir.path().join("missing")).is_ok() {
            panic!("a missing folder has free space");
        }
    }
}
