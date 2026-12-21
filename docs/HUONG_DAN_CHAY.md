# Hướng dẫn chạy Bio khi Windows chặn mở file .exe

Khi bạn tải `bio.exe` từ Internet, Windows gắn một dấu "Mark of the Web"
(luồng dữ liệu phụ `Zone.Identifier`). Vì dấu này, **SmartScreen** có thể hiện:

> "Windows protected your PC" / "Windows đã bảo vệ PC của bạn"

Đây là cảnh báo bình thường cho mọi phần mềm chưa mua chứng chỉ ký số đắt tiền,
**không phải** là máy báo virus. Có 3 cách mở, chọn một:

---

## Cách 1 — Dùng Bio.cmd (khuyên dùng, không cần cài gì)

1. Giải nén thư mục `Bio` ra ổ đĩa (ví dụ `C:\Bio`).
2. Bấm đúp **`Bio.cmd`**.
3. Lần đầu có thể hiện bảng xanh SmartScreen cho script — bấm
   **More info → Run anyway** (Thông tin thêm → Vẫn chạy).

`Bio.cmd` gọi `Bio-Launcher.ps1`: script gỡ "Mark of the Web" khỏi `bio.exe`
(bằng `Unblock-File`) rồi khởi chạy. Không cần quyền admin, không nối mạng.

## Cách 2 — Dùng Python (nếu máy đã có Python)

```
py bio_launcher.py
```
Đặt `bio_launcher.py` cùng thư mục với `bio.exe`. Script xoá luồng
`Zone.Identifier` rồi chạy `bio.exe`.

## Cách 3 — Dùng Node.js (nếu máy đã có Node)

```
node bio_launcher.js
```

## Cách thủ công (không cần launcher)

- Bấm chuột phải `bio.exe` → **Properties** → tích **Unblock** → **OK**, rồi
  bấm đúp `bio.exe`.
- Hoặc PowerShell: `Unblock-File .\bio.exe`

---

### Vì sao các launcher này hợp lệ
Chúng chỉ gỡ cờ "tải từ Internet" trên **chính** file `bio.exe` mà bạn đã chủ
động tải, giống hệt nút **Unblock** trong Properties của Windows. Chúng **không**
tắt SmartScreen toàn hệ thống, không chỉnh registry bảo mật, không ẩn khỏi
phần mềm diệt virus, và không tải thêm gì từ mạng.

### Muốn hết cảnh báo hẳn
Cần **ký số** (code signing) `bio.exe` bằng chứng chỉ của một tổ chức. Đó là
bước phát hành chính thức, nằm ngoài phạm vi bản dựng CI này.
