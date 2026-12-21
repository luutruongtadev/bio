# thegreenroom-assign — phụ đề tiếng Việt cho cuộc họp tiếng Anh

Nghe cuộc họp tiếng Anh (Zoom, Teams, Meet, video trên trình duyệt) và hiện
phụ đề tiếng Việt. Phụ đề **ẩn khỏi chia sẻ màn hình**: chỉ người ngồi trước máy thấy.

## Chạy
**Cách 1 — gói đóng sẵn (khuyên dùng, không cần mạng):** tải `thegreenroom-assign-windows`
ở trang Actions của repo, giải nén, **bấm đúp `thegreenroom-assign\thegreenroom-assign.cmd`**. Thư viện và
model đã có sẵn trong gói (khoảng 450 MB). Cần Python **3.12** đã cài trên máy.

**Cách 2 — chỉ file .py:** `py thegreenroom_assign.py`. Lần đầu tự cài thư viện và tải model
(~280 MB), **cần mạng một lần**; sau đó chạy offline.

**Kiểm tra máy:** `thegreenroom-assign.cmd --tu-kiem-tra` (thư viện, model, dịch thử, phụ đề ẩn
khỏi chia sẻ màn hình, thiết bị thu âm).
- **Đóng:** bấm chuột phải vào dòng phụ đề (hoặc Ctrl+C ở cửa sổ đen).
  Bản ghi song ngữ (`.srt` + `.md`) được lưu vào thư mục `ban_ghi`.

Cần: Windows 10 bản 2004+ hoặc Windows 11, Python 3.10+ (có tkinter, bản cài từ python.org có sẵn).

## Tuỳ chọn
| Lệnh | Tác dụng |
|---|---|
| `py thegreenroom_assign.py --song-ngu` | Hiện cả câu tiếng Anh |
| `py thegreenroom_assign.py --model base.en` | Nhận dạng chính xác hơn, chậm hơn ~2 lần (mặc định là `tiny.en`, nhanh nhất). Gói đóng sẵn có cả hai. `small.en` chính xác nhất nhưng phải tải thêm. |
| `py thegreenroom_assign.py --font 32 --top` | Chữ to hơn, đặt phụ đề ở trên |
| `py thegreenroom_assign.py --opacity 0.6` | Nền trong hơn |
| `py thegreenroom_assign.py --file a.wav` | Thử với một file WAV, in kết quả ra màn hình |
| `py thegreenroom_assign.py --tu-kiem-tra` | Tự kiểm tra từng phần, báo OK/LỖI |

## Lưu ý
- thegreenroom-assign chạy ở **mức ưu tiên thấp**: khi máy bận, video và app họp được dùng CPU trước.
- Phụ đề hiện sau mỗi khoảng nghỉ của người nói. Nếu nói liền, cắt ở khoảng nghỉ ngắn
  đầu tiên sau ~4 giây (tối đa 6 giây), nên câu dài có thể bị chia làm hai.
- Cửa sổ đen (console) **không** hiện nội dung phụ đề, vì nó **không** được ẩn khỏi chia sẻ màn hình.
- Nếu mạng công ty có proxy và bước cài thư viện báo lỗi:
  `py -m pip install --user --proxy http://PROXY:PORT faster-whisper sentencepiece PyAudioWPatch`
- thegreenroom-assign nghe **loa mặc định** của Windows. Nếu app họp phát ra thiết bị khác, đặt thiết bị đó làm mặc định.

## Model (offline)
- Nhận dạng: Whisper `tiny.en` (mặc định) và `base.en` qua faster-whisper (MIT).
- Dịch: Helsinki-NLP `opus-mt-en-vi`, bản CTranslate2 `gaudi/opus-mt-en-vi-ctranslate2`
  (Apache-2.0), ghim commit và kiểm SHA-256.

## Phát triển
- Test (không cần model): `py test_thegreenroom_assign.py`
- CI (`.github/workflows/build.yml`) kiểm tra code, đóng gói thư viện + model cho
  Python 3.12 Windows x64, chạy thử offline trên Windows, rồi xuất artifact `thegreenroom-assign-windows`.

## Giấy phép
Apache-2.0 (`LICENSE`, `NOTICE`). Lấy ý tưởng từ [Cicada](https://github.com/wquguru/cicada) (Apache-2.0).
