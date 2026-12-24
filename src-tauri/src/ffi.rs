//! The few Win32 calls Spectrum needs, declared by hand so there is no dependency on a bindings crate's API.

#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

pub type HANDLE = *mut c_void;
pub type HICON = HANDLE;
pub type HDC = HANDLE;
pub type HBITMAP = HANDLE;

pub const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
pub const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
pub const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
pub const INVALID_FILE_ATTRIBUTES: u32 = 0xFFFF_FFFF;

pub const SHCNE_ATTRIBUTES: i32 = 0x0000_0800;
pub const SHCNE_UPDATEDIR: i32 = 0x0000_1000;
pub const SHCNE_UPDATEITEM: i32 = 0x0000_2000;
const SHCNF_PATHW: u32 = 0x0005;
/// Deliver the notification before returning (a headless `--set` exits right after).
const SHCNF_FLUSH: u32 = 0x1000;

const SIID_FOLDER: i32 = 3;
const SHGSI_ICONLOCATION: u32 = 0; // "only the file and index of the icon": the flag is zero in shellapi.h
const DI_NORMAL: u32 = 0x0003;

#[repr(C)]
struct BITMAPINFOHEADER {
    biSize: u32,
    biWidth: i32,
    biHeight: i32,
    biPlanes: u16,
    biBitCount: u16,
    biCompression: u32,
    biSizeImage: u32,
    biXPelsPerMeter: i32,
    biYPelsPerMeter: i32,
    biClrUsed: u32,
    biClrImportant: u32,
}

#[repr(C)]
struct BITMAPINFO {
    bmiHeader: BITMAPINFOHEADER,
    bmiColors: [u32; 1],
}

#[repr(C)]
struct SHSTOCKICONINFO {
    cbSize: u32,
    hIcon: HICON,
    iSysImageIndex: i32,
    iIcon: i32,
    szPath: [u16; 260],
}

#[repr(C)]
struct SHFOLDERCUSTOMSETTINGS {
    dwSize: u32,
    dwMask: u32,
    pvid: *mut c_void,
    pszWebViewTemplate: *mut u16,
    cchWebViewTemplate: u32,
    pszWebViewTemplateVersion: *mut u16,
    pszInfoTip: *mut u16,
    cchInfoTip: u32,
    pclsid: *mut c_void,
    dwFlags: u32,
    pszIconFile: *mut u16,
    cchIconFile: u32,
    iIconIndex: i32,
    pszLogo: *mut u16,
    cchLogo: u32,
}

#[link(name = "user32")]
extern "system" {
    fn PrivateExtractIconsW(
        szFileName: *const u16,
        nIconIndex: i32,
        cxIcon: i32,
        cyIcon: i32,
        phicon: *mut HICON,
        piconid: *mut u32,
        nIcons: u32,
        flags: u32,
    ) -> u32;
    fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: u32,
        hbrFlickerFreeDraw: HANDLE,
        diFlags: u32,
    ) -> i32;
    fn DestroyIcon(hIcon: HICON) -> i32;
    fn GetDC(hwnd: HANDLE) -> HDC;
    fn ReleaseDC(hwnd: HANDLE, hdc: HDC) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> i32;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: u32,
        ppvBits: *mut *mut c_void,
        hSection: HANDLE,
        offset: u32,
    ) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HANDLE) -> HANDLE;
    fn DeleteObject(h: HANDLE) -> i32;
    fn GdiFlush() -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetFileAttributesW(lpFileName: *const u16) -> u32;
    fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: u32) -> i32;
    fn CreateMutexW(lpMutexAttributes: *const c_void, bInitialOwner: i32, lpName: *const u16) -> HANDLE;
    fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: u32) -> u32;
    fn ReleaseMutex(hMutex: HANDLE) -> i32;
    fn CloseHandle(hObject: HANDLE) -> i32;
    fn SetProcessMitigationPolicy(MitigationPolicy: i32, lpBuffer: *const c_void, dwLength: usize) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHChangeNotify(wEventId: i32, uFlags: u32, dwItem1: *const c_void, dwItem2: *const c_void);
    fn SHGetStockIconInfo(siid: i32, uFlags: u32, psii: *mut SHSTOCKICONINFO) -> i32;
    fn SHGetSetFolderCustomSettings(pfcs: *mut SHFOLDERCUSTOMSETTINGS, pszPath: *const u16, dwReadWrite: u32) -> i32;
}

/// Keep DLLs that other programs inject through global window hooks (audio effects, lighting control, overlays) out of
/// this process: their start-up code delays the window. Call it before the first window, which is when hooks load.
/// Best effort, lasts for the life of the process. Returns whether Windows accepted it.
pub fn refuse_injected_code() -> bool {
    const PROCESS_EXTENSION_POINT_DISABLE_POLICY: i32 = 6;
    let disable_extension_points: u32 = 1;
    unsafe {
        SetProcessMitigationPolicy(
            PROCESS_EXTENSION_POINT_DISABLE_POLICY,
            &disable_extension_points as *const u32 as *const c_void,
            std::mem::size_of::<u32>(),
        ) != 0
    }
}

/// NUL-terminated UTF-16 for a path or string.
pub fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn file_attrs(path: &Path) -> Option<u32> {
    let w = wide(path.as_os_str());
    let a = unsafe { GetFileAttributesW(w.as_ptr()) };
    (a != INVALID_FILE_ATTRIBUTES).then_some(a)
}

pub fn set_file_attrs(path: &Path, attrs: u32) -> bool {
    let w = wide(path.as_os_str());
    unsafe { SetFileAttributesW(w.as_ptr(), attrs) != 0 }
}

/// Tell Explorer that `path` changed. `event` is one of the SHCNE_* constants.
pub fn notify(event: i32, path: &Path) {
    let w = wide(path.as_os_str());
    unsafe { SHChangeNotify(event, SHCNF_PATHW | SHCNF_FLUSH, w.as_ptr() as *const c_void, std::ptr::null()) }
}

/// Windows' own "set this folder's icon" call (what Explorer's Properties > Customize > Change Icon uses).
/// It sets the folder attribute, writes `desktop.ini` and notifies the shell in the order Explorer expects, and the
/// desktop shows the result at once. Writing the file ourselves and notifying afterwards made the desktop lag.
/// Returns whether Windows accepted it.
pub fn set_folder_icon(dir: &Path, icon: &Path, index: i32) -> bool {
    const FCSM_ICONFILE: u32 = 0x0000_0010;
    const FCS_FORCEWRITE: u32 = 0x0000_0002;
    let mut icon_buf = wide(icon.as_os_str());
    if icon_buf.len() < 260 {
        icon_buf.resize(260, 0);
    }
    let mut fcs: SHFOLDERCUSTOMSETTINGS = unsafe { std::mem::zeroed() };
    fcs.dwSize = std::mem::size_of::<SHFOLDERCUSTOMSETTINGS>() as u32;
    fcs.dwMask = FCSM_ICONFILE;
    fcs.pszIconFile = icon_buf.as_mut_ptr();
    fcs.cchIconFile = icon_buf.len() as u32;
    fcs.iIconIndex = index;
    let dir_w = wide(dir.as_os_str());
    unsafe { SHGetSetFolderCustomSettings(&mut fcs, dir_w.as_ptr(), FCS_FORCEWRITE) == 0 }
}

/// One Spectrum at a time touches the store and the folders: the GUI, and every
/// `--set` process Explorer starts when several folders are selected.
pub struct Lock(HANDLE);

impl Lock {
    pub fn acquire() -> Lock {
        let name = wide(OsStr::new("Local\\SpectrumStoreLock"));
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if !h.is_null() {
                // A stuck holder must not freeze us for ever: go on after 15 s.
                WaitForSingleObject(h, 15_000);
            }
            Lock(h)
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
}

/// Windows' own folder icon at `size` x `size`, as straight (non-premultiplied) RGBA.
/// It is read from the system at run time (so it follows the user's Windows version) and never shipped.
pub fn system_folder_rgba(size: u32) -> Option<Vec<u8>> {
    unsafe {
        let mut info: SHSTOCKICONINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHSTOCKICONINFO>() as u32;
        if SHGetStockIconInfo(SIID_FOLDER, SHGSI_ICONLOCATION, &mut info) < 0 || info.szPath[0] == 0 {
            return None;
        }
        let mut hicon: HICON = null_mut();
        let mut id: u32 = 0;
        let n = PrivateExtractIconsW(info.szPath.as_ptr(), info.iIcon, size as i32, size as i32, &mut hicon, &mut id, 1, 0);
        if n == 0 || n == u32::MAX || hicon.is_null() {
            return None;
        }
        let pixels = draw_icon(hicon, size);
        DestroyIcon(hicon);
        pixels
    }
}

unsafe fn draw_icon(hicon: HICON, size: u32) -> Option<Vec<u8>> {
    let screen = GetDC(null_mut());
    let mem = CreateCompatibleDC(screen);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [0],
    };
    let mut bits: *mut c_void = null_mut();
    let dib = CreateDIBSection(screen, &bmi, 0, &mut bits, null_mut(), 0);
    let mut result = None;
    if !dib.is_null() && !bits.is_null() {
        let old = SelectObject(mem, dib);
        let len = (size * size * 4) as usize;
        std::ptr::write_bytes(bits as *mut u8, 0, len);
        let ok = DrawIconEx(mem, 0, 0, hicon, size as i32, size as i32, 0, null_mut(), DI_NORMAL);
        GdiFlush();
        if ok != 0 {
            let bgra = std::slice::from_raw_parts(bits as *const u8, len);
            result = Some(bgra_premultiplied_to_rgba(bgra));
        }
        SelectObject(mem, old);
    }
    if !dib.is_null() {
        DeleteObject(dib);
    }
    DeleteDC(mem);
    ReleaseDC(null_mut(), screen);
    result
}

/// GDI hands back BGRA with premultiplied alpha. Icons without an alpha channel come back with alpha 0
/// everywhere: treat any painted pixel of those as opaque.
fn bgra_premultiplied_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let has_alpha = bgra.chunks_exact(4).any(|p| p[3] != 0);
    let mut out = Vec::with_capacity(bgra.len());
    for p in bgra.chunks_exact(4) {
        let (b, g, r, a) = (p[0], p[1], p[2], p[3]);
        if !has_alpha {
            let painted = b != 0 || g != 0 || r != 0;
            out.extend_from_slice(&[r, g, b, if painted { 255 } else { 0 }]);
        } else if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let un = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            out.extend_from_slice(&[un(r), un(g), un(b), a]);
        }
    }
    out
}
