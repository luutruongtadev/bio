//! Biểu tượng khay hệ thống (Windows) với menu tiếng Việt:
//! Bắt đầu nghe / Dừng / Cài đặt / Thoát.

#![allow(clippy::missing_safety_doc)]

use crate::state::Session;
use bio_caption::{CaptionError, CaptionWindow, WinCaptionWindow};
use bio_core::config::Config;
use std::sync::Arc;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, LoadIconW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    TrackPopupMenu, TranslateMessage, HMENU, IDI_APPLICATION, MF_STRING, MSG, TPM_BOTTOMALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_DESTROY, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPED,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};

const WM_TRAY: u32 = WM_APP + 1;
const ID_START: usize = 1001;
const ID_STOP: usize = 1002;
const ID_SETTINGS: usize = 1003;
const ID_QUIT: usize = 1004;

struct App {
    config: Config,
    session: Option<Session>,
}

static mut APP: Option<App> = None;

pub fn run(config: Config) -> anyhow::Result<()> {
    unsafe {
        APP = Some(App {
            config,
            session: None,
        });

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            lpszClassName: w!("BioTrayHost"),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            w!("BioTrayHost"),
            w!("Bio"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;

        add_tray_icon(hwnd)?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        remove_tray_icon(hwnd);
        Ok(())
    }
}

unsafe fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        ..Default::default()
    };
    nid.hIcon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
    let tip = "Bio — phụ đề tiếng Việt";
    for (i, c) in tip.encode_utf16().enumerate().take(127) {
        nid.szTip[i] = c;
    }
    nid
}

unsafe fn add_tray_icon(hwnd: HWND) -> anyhow::Result<()> {
    let nid = notify_data(hwnd);
    if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
        anyhow::bail!("không thêm được biểu tượng khay");
    }
    Ok(())
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = notify_data(hwnd);
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_menu(hwnd: HWND) {
    let menu: HMENU = match CreatePopupMenu() {
        Ok(m) => m,
        Err(_) => return,
    };
    let app = APP.as_ref().unwrap();
    let listening = app.session.is_some();

    if listening {
        let _ = AppendMenuW(menu, MF_STRING, ID_STOP, w!("Dừng"));
    } else {
        let _ = AppendMenuW(menu, MF_STRING, ID_START, w!("Bắt đầu nghe"));
    }
    let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS, w!("Cài đặt…"));
    let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Thoát"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // Bắt buộc theo tài liệu: foreground trước TrackPopupMenu để menu tự đóng.
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        Some(0),
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
}

unsafe fn on_start() {
    let app = APP.as_mut().unwrap();
    if app.session.is_some() {
        return;
    }
    // Tạo cửa sổ phụ đề: áp affinity NGAY. Nếu lỗi → KHÔNG nghe, báo người dùng.
    let caption: Arc<dyn CaptionWindow + Send + Sync> =
        match WinCaptionWindow::new(&app.config.caption) {
            Ok(w) => Arc::new(w),
            Err(CaptionError::AffinityFailed) => {
                warn_box(
                    "Không thể ẩn phụ đề khỏi chia sẻ màn hình.\n\
                     Vì an toàn, Bio sẽ không hiện phụ đề. \
                     Hãy cập nhật Windows và driver đồ hoạ rồi thử lại.",
                );
                return;
            }
            Err(e) => {
                warn_box(&format!("Lỗi tạo cửa sổ phụ đề: {e}"));
                return;
            }
        };

    match Session::start(app.config.clone(), caption) {
        Ok(s) => app.session = Some(s),
        Err(e) => warn_box(&format!("Không bắt đầu nghe được: {e}")),
    }
}

unsafe fn on_stop() {
    let app = APP.as_mut().unwrap();
    if let Some(mut s) = app.session.take() {
        s.stop();
    }
}

unsafe fn warn_box(msg: &str) {
    let wide: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    MessageBoxW(
        None,
        PCWSTR(wide.as_ptr()),
        w!("Bio"),
        MB_OK | MB_ICONWARNING,
    );
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TRAY => {
                if (lp.0 as u32) == WM_RBUTTONUP {
                    show_menu(hwnd);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                match (wp.0 & 0xFFFF) as usize {
                    ID_START => on_start(),
                    ID_STOP => on_stop(),
                    ID_SETTINGS => {
                        // TODO: cửa sổ Cài đặt (cỡ chữ, vị trí, độ mờ, chế độ, chọn model).
                        warn_box("Cài đặt sẽ có ở bản sau.");
                    }
                    ID_QUIT => {
                        on_stop();
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
