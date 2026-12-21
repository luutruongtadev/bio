//! Cửa sổ phụ đề trên Windows: layered, topmost, no-activate, ẩn khỏi capture.

#![allow(clippy::missing_safety_doc)]

use crate::{CaptionError, CaptionText, CaptionWindow};
use bio_core::config::{CaptionAnchor, CaptionStyle, DisplayMode};
use parking_lot::Mutex;
use std::sync::Arc;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_WORDBREAK, FW_SEMIBOLD, PAINTSTRUCT,
    TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetSystemMetrics,
    GetWindowLongPtrW, LoadCursorW, RegisterClassW, SetLayeredWindowAttributes,
    SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA,
    HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, MA_NOACTIVATE, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SW_HIDE, SW_SHOWNA, WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE, WM_MOUSEACTIVATE, WM_PAINT,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// Dữ liệu dùng chung giữa luồng UI và lời gọi set_text.
struct Shared {
    text: CaptionText,
    style: CaptionStyle,
}

pub struct WinCaptionWindow {
    hwnd: HWND,
    shared: Arc<Mutex<Shared>>,
}

// HWND chỉ dùng trong luồng tạo ra nó; bọc để tiện lưu. An toàn vì ta chỉ
// gọi các hàm GDI/User32 vốn chịu được cross-thread cho các thao tác này.
unsafe impl Send for WinCaptionWindow {}
unsafe impl Sync for WinCaptionWindow {}

const CLASS_NAME: PCWSTR = w!("BioCaptionWindow");

impl WinCaptionWindow {
    pub fn new(style: &CaptionStyle) -> Result<Self, CaptionError> {
        unsafe {
            let shared = Arc::new(Mutex::new(Shared {
                text: CaptionText::default(),
                style: style.clone(),
            }));

            register_class();

            let ex = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED;
            let hwnd = CreateWindowExW(
                ex,
                CLASS_NAME,
                w!("Bio"),
                WS_POPUP,
                0,
                0,
                800,
                160,
                None,
                None,
                None,
                None,
            )
            .map_err(|e| CaptionError::Create(e.to_string()))?;

            // Lưu con trỏ Shared vào USERDATA để WndProc đọc khi vẽ.
            let raw = Arc::into_raw(shared.clone());
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);

            // ===== AN TOÀN RIÊNG TƯ: áp affinity NGAY, TRƯỚC khi hiện =====
            if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_err() {
                // Thất bại → huỷ cửa sổ, không bao giờ hiện phụ đề.
                let _ = DestroyWindow(hwnd);
                // Thu hồi Arc đã rò.
                drop(Arc::from_raw(raw));
                return Err(CaptionError::AffinityFailed);
            }

            let win = Self { hwnd, shared };
            win.apply_style(style);
            Ok(win)
        }
    }
}

impl CaptionWindow for WinCaptionWindow {
    fn set_text(&self, text: CaptionText) {
        self.shared.lock().text = text;
        unsafe {
            // Chỉ đánh dấu cần vẽ lại (bất đồng bộ). KHÔNG gọi UpdateWindow ở đây:
            // set_text chạy trên luồng xử lý, UpdateWindow sẽ gửi đồng bộ WM_PAINT
            // sang luồng UI → deadlock khi luồng UI đang join() lúc bấm Dừng.
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, false);
        }
    }

    fn apply_style(&self, style: &CaptionStyle) {
        self.shared.lock().style = style.clone();
        unsafe {
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let w = (sw as f32 * 0.8) as i32;
            let h = 160;
            let x = (sw - w) / 2;
            let y = match style.anchor {
                CaptionAnchor::Top => (sh as f32 * 0.06) as i32,
                CaptionAnchor::Bottom => sh - h - (sh as f32 * 0.10) as i32,
            };
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);

            let alpha = (style.opacity.clamp(0.0, 1.0) * 255.0) as u8;
            let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), alpha, LWA_ALPHA);

            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, true);
        }
    }

    fn show(&self) {
        unsafe {
            // SW_SHOWNA: hiện mà KHÔNG kích hoạt (không giật focus).
            let _ = ShowWindow(self.hwnd, SW_SHOWNA);
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
            );
        }
    }

    fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for WinCaptionWindow {
    fn drop(&mut self) {
        unsafe {
            let raw = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *const Mutex<Shared>;
            if !raw.is_null() {
                drop(Arc::from_raw(raw));
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe fn register_class() {
    static mut REGISTERED: bool = false;
    if REGISTERED {
        return;
    }
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        lpszClassName: CLASS_NAME,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    REGISTERED = true;
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // Không bao giờ kích hoạt khi bị bấm chuột → không cướp focus.
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_PAINT => {
                paint(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn paint(hwnd: HWND) {
    let raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Mutex<Shared>;
    if raw.is_null() {
        return;
    }
    let shared = &*raw;
    let guard = shared.lock();

    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);

    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);

    // Nền đen (độ mờ do SetLayeredWindowAttributes quyết định).
    let bg = CreateSolidBrush(COLORREF(0));
    FillRect(hdc, &rc, bg);
    let _ = DeleteObject(bg);

    SetBkMode(hdc, TRANSPARENT);

    let font = CreateFontW(
        -(guard.style.font_size as i32),
        0,
        0,
        0,
        FW_SEMIBOLD.0 as i32,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        w!("Segoe UI"),
    );
    let old = SelectObject(hdc, font);

    // Dựng chuỗi hiển thị theo chế độ.
    let mut display = String::new();
    match guard.style.display {
        DisplayMode::Bilingual if !guard.text.english.is_empty() => {
            display.push_str(&guard.text.english);
            display.push('\n');
            display.push_str(&guard.text.vietnamese);
        }
        _ => display.push_str(&guard.text.vietnamese),
    }

    let mut wide: Vec<u16> = display.encode_utf16().collect();
    if wide.is_empty() {
        wide.push(0);
    }
    SetTextColor(hdc, COLORREF(0x00FF_FFFF)); // trắng
    let mut text_rc = rc;
    DrawTextW(hdc, &mut wide, &mut text_rc, DT_CENTER | DT_WORDBREAK);

    SelectObject(hdc, old);
    let _ = DeleteObject(font);
    let _ = EndPaint(hwnd, &ps);
}

#[allow(dead_code)]
fn _ex_style_marker() -> WINDOW_EX_STYLE {
    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW
}
