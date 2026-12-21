# Bio — Phụ đề tiếng Việt cho cuộc họp online

Nghe cuộc họp online **tiếng Anh** (Zoom, Teams, Google Meet, video trên trình
duyệt) và hiện **phụ đề tiếng Việt** cho **chỉ người ngồi trước màn hình** thấy.

- **Một chiều:** tiếng Anh → tiếng Việt. Không phát hiện ngôn ngữ, không ngôn ngữ khác.
- **Offline, riêng tư:** âm thanh và văn bản không rời khỏi máy (ở chế độ mặc định).
- **Chỉ Windows 10/11.** Viết bằng **Rust** (không Electron, không .NET).

> Bản rút gọn (fork) từ dự án mã nguồn mở [Cicada](https://github.com/wquguru/cicada)
> (Apache-2.0). Kỹ thuật Windows của Cicada được **viết lại bằng Rust**. Xem `NOTICE`.

---

## Tính năng
- **Phụ đề chỉ bạn thấy:** cửa sổ phụ đề ẩn khỏi chụp/chia sẻ màn hình bằng
  `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, áp dụng **ngay khi tạo**.
  Nếu không ẩn được → **không hiện phụ đề**, chỉ báo lỗi. Không có tuỳ chọn cho
  người khác thấy. Cửa sổ không chiếm focus, luôn trên cùng.
- **Thu âm hệ thống** bằng WASAPI *process loopback*, **loại trừ chính Bio**
  (không nghe lại tiếng của mình).
- **Nhận dạng + dịch chạy trên máy** (xem `docs/MODELS.md`).
- **Khay hệ thống:** Bắt đầu nghe / Dừng / Cài đặt / Thoát.
- **Bản ghi song ngữ**, xuất **SRT** và **Markdown**.

## Trạng thái hiện tại
Khung đã dựng và chạy: thu âm (WASAPI loopback), cửa sổ phụ đề ẩn-khỏi-capture,
khay hệ thống, đường ống xử lý, cấu hình, xuất SRT/Markdown, lưu khoá DPAPI, CI
build ra file Windows.

**Đang chờ bạn chốt cặp model** (xem `docs/MODELS.md`). Trước khi chốt, ứng dụng
dùng backend giả (`NullRecognizer`/`EchoTranslator`) nên chưa ra phụ đề thật.

## Cấu trúc
```
crates/
  bio-core     cấu hình, bản ghi, xuất SRT/MD, DPAPI, manifest model
  bio-audio    WASAPI process loopback (loại trừ chính app)
  bio-caption  cửa sổ phụ đề ẩn-khỏi-capture, không focus
  bio-asr      trait nhận dạng tiếng Anh (+ chỗ cho whisper.cpp)
  bio-mt       trait dịch EN→VI (+ chỗ cho ONNX/CT2)
  bio-app      khay hệ thống + đường ống + điều phối
launcher/      mở khi Windows chặn .exe (cmd / PowerShell / Python / Node)
docs/          MODELS.md, HUONG_DAN_CHAY.md
```

## Build
- **Windows (bản chạy):** `cargo build --release --bin bio`
- **Lint/test (mọi nền, kể cả Linux CI):** `cargo test` · `cargo clippy`
- **CI** tự build file Windows và đóng gói `Bio-windows-x64.zip`
  (xem `.github/workflows/windows.yml`).

Khi Windows chặn mở `bio.exe`, xem **`docs/HUONG_DAN_CHAY.md`**.

## Quyền riêng tư
Chế độ offline: không analytics, không server, không gửi log. Chỉ nối mạng khi
**tải model** (có kiểm SHA-256) và khi bạn **tự bật chế độ trực tuyến**.

## Giấy phép
Apache-2.0 (xem `LICENSE`, `NOTICE`). Model đi kèm có giấy phép riêng — xem
`docs/MODELS.md`.
