//! Biểu tượng khay hệ thống (Windows) với menu tiếng Việt:
//! Bắt đầu nghe / Dừng / Cài đặt / Thoát.

#![allow(clippy::missing_safety_doc)]

use crate::state::Session;
use bio_caption::{CaptionError, CaptionWindow, WinCaptionWindow};
use bio_core::config::Config;
use std::cell::RefCell;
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
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONWARNING, MB_OK};

const WM_TRAY: u32 = WM_APP + 1;
const ID_START: usize = 1001;
const ID_STOP: usize = 1002;
const ID_SETTINGS: usize = 1003;
const ID_QUIT: usize = 1004;

struct App {
    config: Config,
    session: Option<Session>,
}

// Trạng thái app chỉ sống trên luồng UI. Dùng thread_local + RefCell thay cho
// `static mut` (UB). Quy tắc: KHÔNG giữ borrow qua lời gọi modal
// (MessageBoxW, TrackPopupMenu) vì chúng chạy vòng lặp tin nhắn có thể gọi lại
// wndproc → borrow lần hai → panic.
thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(a.borrow_mut().as_mut().expect("APP chưa khởi tạo")))
}

pub fn run(config: Config) -> anyhow::Result<()> {
    unsafe {
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                config,
                session: None,
            })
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
    let listening = with_app(|app| app.session.is_some());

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
        0,
        hwnd,
        None,
    );
    let _ = DestroyMenu(menu);
}

unsafe fn on_start() {
    let Some(config) = with_app(|app| app.session.is_none().then(|| app.config.clone())) else {
        return; // đang nghe rồi
    };

    // Tạo cửa sổ phụ đề: áp affinity NGAY. Nếu lỗi → KHÔNG nghe, báo người dùng.
    let caption: Arc<dyn CaptionWindow + Send + Sync> = match WinCaptionWindow::new(&config.caption)
    {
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

    match Session::start(config, caption) {
        Ok(s) => with_app(|app| app.session = Some(s)),
        Err(e) => warn_box(&format!("Không bắt đầu nghe được: {e}")),
    }
}

unsafe fn on_stop() {
    let Some((mut session, save)) =
        with_app(|app| app.session.take().map(|s| (s, app.config.save_transcript)))
    else {
        return;
    };
    // Dừng ngoài borrow (join luồng xử lý). Session drop tại đây, trên luồng UI.
    session.stop();

    if save {
        let segments = session.transcript.lock().segments().to_vec();
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let name = bio_core::export::session_name(secs);
        match bio_core::export::save_session(&Config::recordings_dir(), &name, &segments) {
            Ok(Some((srt, _md))) => log::info!("đã lưu bản ghi: {}", srt.display()),
            Ok(None) => log::info!("phiên rỗng, không lưu bản ghi"),
            Err(e) => warn_box(&format!("Không lưu được bản ghi: {e}")),
        }
    }
}

/// Hộp thoại báo lỗi (dùng khi khởi động thất bại hoặc crash — bản release không có console).
pub fn error_box(msg: &str) {
    let wide: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide.as_ptr()),
            w!("Bio — lỗi"),
            MB_OK | MB_ICONERROR,
        );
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
                match wp.0 & 0xFFFF {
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
