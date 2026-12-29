//! Text encoding that `java` expects for its arguments.

use basalt_core::error::AppError;

/// Encodes `text` the way the Java launcher reads argument files and command lines.
///
/// On Windows it uses the legacy code page of the system, not UTF-8, so a user folder such as
/// `C:\Users\Iván` breaks if written as UTF-8.
///
/// # Errors
/// Fails if a character does not exist in that code page: Java could not open the path.
#[cfg(windows)]
pub fn encode(text: &str) -> Result<Vec<u8>, AppError> {
    use std::ptr;
    use windows_sys::Win32::Globalization::{
        CP_ACP, CP_UTF8, GetACP, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte,
    };

    if text.is_ascii() {
        return Ok(text.as_bytes().to_vec());
    }
    let unsupported = || {
        AppError::InvalidInput(format!(
            "Java cannot read this text with the language settings of Windows: {text}"
        ))
    };
    let wide: Vec<u16> = text.encode_utf16().collect();
    let length = i32::try_from(wide.len()).map_err(|_| unsupported())?;
    // SAFETY: every pointer is either null, where the API allows it, or points to a live buffer
    // whose length is passed next to it.
    #[allow(unsafe_code)]
    unsafe {
        if GetACP() == CP_UTF8 {
            return Ok(text.as_bytes().to_vec());
        }
        let size = WideCharToMultiByte(
            CP_ACP,
            WC_NO_BEST_FIT_CHARS,
            wide.as_ptr(),
            length,
            ptr::null_mut(),
            0,
            ptr::null(),
            ptr::null_mut(),
        );
        let mut bytes = vec![0; usize::try_from(size).map_err(|_| unsupported())?];
        let mut lossy = 0;
        let written = WideCharToMultiByte(
            CP_ACP,
            WC_NO_BEST_FIT_CHARS,
            wide.as_ptr(),
            length,
            bytes.as_mut_ptr(),
            size,
            ptr::null(),
            &raw mut lossy,
        );
        if written <= 0 || lossy != 0 {
            return Err(unsupported());
        }
        Ok(bytes)
    }
}

#[cfg(not(windows))]
#[allow(clippy::unnecessary_wraps)] // Same signature as on Windows.
pub fn encode(text: &str) -> Result<Vec<u8>, AppError> {
    Ok(text.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_is_unchanged() {
        assert_eq!(encode("C:\\a b").unwrap(), b"C:\\a b");
    }
}
