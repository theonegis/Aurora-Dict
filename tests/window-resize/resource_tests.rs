use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr, slice};
use windows_sys::{
    core::w,
    Win32::{
        Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
        },
        System::LibraryLoader::{
            FindResourceW, GetModuleHandleW, LoadResource, LockResource, SizeofResource,
        },
    },
};

fn query(data: &[u8], name: *const u16) -> (*mut c_void, u32) {
    let mut value = ptr::null_mut();
    let mut size = 0;
    assert_ne!(
        unsafe { VerQueryValueW(data.as_ptr().cast(), name, &mut value, &mut size) },
        0
    );
    assert!(!value.is_null());
    (value, size)
}

#[test]
fn native_executable_keeps_icon_version_strings_and_common_controls_manifest() {
    let module = unsafe { GetModuleHandleW(ptr::null()) };
    assert!(!module.is_null());
    // GPUI loads the application icon by numeric resource ID 1.
    let icon = unsafe { FindResourceW(module, 1 as *const u16, 14 as *const u16) };
    assert!(!icon.is_null(), "missing GPUI application icon resource 1");
    let manifest = unsafe { FindResourceW(module, 1 as *const u16, 24 as *const u16) };
    assert!(!manifest.is_null(), "missing application manifest");
    let size = unsafe { SizeofResource(module, manifest) };
    assert!(size > 0);
    let handle = unsafe { LoadResource(module, manifest) };
    assert!(!handle.is_null());
    let address = unsafe { LockResource(handle) };
    assert!(!address.is_null());
    let bytes = unsafe { slice::from_raw_parts(address.cast::<u8>(), size as usize) };
    let xml = String::from_utf8_lossy(bytes).replace('\0', "");
    assert!(xml.contains("Microsoft.Windows.Common-Controls"));
    assert!(xml.contains("6.0.0.0"));
    assert!(xml.contains("PerMonitorV2"));

    let filename: Vec<u16> = std::env::current_exe()
        .unwrap()
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut unused = 0;
    let size = unsafe { GetFileVersionInfoSizeW(filename.as_ptr(), &mut unused) };
    assert!(size > 0, "missing executable version metadata");
    let mut data = vec![0; size as usize];
    assert_ne!(
        unsafe { GetFileVersionInfoW(filename.as_ptr(), 0, size, data.as_mut_ptr().cast()) },
        0
    );
    let (fixed, length) = query(&data, w!("\\"));
    assert!(length as usize >= std::mem::size_of::<VS_FIXEDFILEINFO>());
    let info = unsafe { ptr::read_unaligned(fixed.cast::<VS_FIXEDFILEINFO>()) };
    // The test crate is 0.1.0. Production uses the same helper with its own Cargo version.
    assert_eq!(
        (
            info.dwFileVersionMS >> 16,
            info.dwFileVersionMS & 0xffff,
            info.dwFileVersionLS >> 16
        ),
        (0, 1, 0)
    );
    let (translation, length) = query(&data, w!("\\VarFileInfo\\Translation"));
    assert!(length >= 4);
    let language = unsafe { ptr::read_unaligned(translation.cast::<u16>()) };
    let codepage = unsafe { ptr::read_unaligned(translation.cast::<u16>().add(1)) };
    for (key, expected) in [
        ("ProductName", "Aurora Dict"),
        ("FileDescription", "Aurora Dict"),
        ("CompanyName", "TheOneGIS"),
    ] {
        let subkey: Vec<u16> = format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\{key}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let (value, length) = query(&data, subkey.as_ptr());
        let text = String::from_utf16_lossy(unsafe {
            slice::from_raw_parts(value.cast::<u16>(), length as usize)
        });
        assert_eq!(text.trim_end_matches('\0'), expected);
    }
}
