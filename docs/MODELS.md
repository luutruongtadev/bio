# Model AI: báo cáo Viettel + đề xuất cặp model

> Tài liệu này phục vụ quyết định chọn model. Model **không** nằm trong repo;
> khi chạy lần đầu, ứng dụng tải theo `models/manifest.json` và kiểm **SHA-256**.

## 1. Viettel có model chạy offline không?

**Kết luận: Không tìm thấy model AI của Viettel phát hành trọng số mở, chạy
offline, phù hợp cho (a) nhận dạng tiếng Anh hoặc (b) dịch Anh→Việt.** Những gì
có công khai của Viettel là **API đám mây** hoặc **mô hình ngôn ngữ lớn (LLM)
tiếng Việt**, không phải ASR tiếng Anh hay MT Anh→Việt tải về được.

Bằng chứng (đã kiểm):
- **ASR của Viettel là API thương mại**, không có trọng số tải về. Trong các
  bảng so sánh ASR tiếng Việt, "Viettel ASR" được xếp nhóm *API*; danh mục
  công cụ giọng nói ghi Viettel AI là *Commercial*.
  Nguồn: [awesome-voice-agents (vectornguyen76)](https://github.com/vectornguyen76/awesome-voice-agents).
- Tổ chức Hugging Face liên quan tới Viettel:
  - **nlp-vtcc** (Viettel Cyberspace Center): các model là *toán/code* LLM
    (codex-math, wizardmath, codellama…), không phải ASR/MT.
    [huggingface.co/nlp-vtcc](https://huggingface.co/nlp-vtcc)
  - **VTSNLP** (Viettel Solutions): chủ yếu là bản tinh chỉnh LLM, ví dụ
    [Llama3-ViettelSolutions-8B](https://huggingface.co/VTSNLP/Llama3-ViettelSolutions-8B)
    — quá nặng, không phải model phụ đề/dịch chuyên dụng.
  - Không tìm thấy tổ chức "Viettel-AI" với ASR tiếng Anh hoặc MT Anh→Việt
    kèm trọng số tải về và giấy phép cho phân phối.

**Hệ quả thiết kế:**
- **Mặc định = offline**, dùng model thay thế (bên dưới).
- Nếu bạn có **API Viettel** (ASR và/hoặc dịch), ta thêm **chế độ trực tuyến**
  tuỳ chọn: người dùng tự bật, khoá API lưu bằng **Windows DPAPI**
  (đã có sẵn `bio-core::secret`). Offline vẫn là mặc định.

> Nếu bạn biết một trang chính thức của Viettel có trọng số offline (kèm giấy
> phép), gửi link — tôi sẽ kiểm và bổ sung vào manifest.

---

## 2. Ba cặp model offline đề xuất (ASR tiếng Anh + dịch Anh→Việt)

Tất cả chạy CPU. ASR dùng **whisper.cpp** qua `whisper-rs`. Dịch dùng **ONNX
Runtime (`ort`)** hoặc **CTranslate2** (int8). Số liệu là ước lượng điển hình,
**sẽ đo lại** trên máy thật sau khi bạn chọn.

| | Cặp A — Nhẹ & nhanh (đề xuất mặc định) | Cặp B — Dịch mượt hơn | Cặp C — Chất lượng cao nhất |
|---|---|---|---|
| **ASR** | Whisper `small.en` q5 (~180 MB) | Whisper `small.en` q5 (~180 MB) | Whisper `medium.en` q5 (~500 MB) hoặc distil-whisper |
| **Dịch EN→VI** | MarianMT `Helsinki-NLP/opus-mt-en-vi` → CT2 int8 (~80 MB) | VietAI `envit5-translation` → CT2 int8 (~300 MB) | NLLB-200 distilled 600M → CT2 int8 (~650 MB) |
| **RAM khi chạy** | ~0.8–1.1 GB | ~1.1–1.4 GB | ~1.6–2.2 GB ⚠️ dễ vượt 1.5 GB |
| **Độ trễ (CPU laptop)** | ~0.8–1.3 s ✅ | ~1.0–1.6 s | ~1.8–3 s ⚠️ |
| **Tải về** | ~260 MB | ~480 MB | ~1.15 GB |
| **Chất lượng dịch** | Khá | Tốt (chuyên Anh–Việt) | Rất tốt |
| **Giấy phép dịch** | MarianMT/OPUS: **CC-BY-4.0** (cho phát hành) ✅ | envit5: cần xác nhận (thường Apache-2.0/mở) ⚠️ | NLLB: **CC-BY-NC-4.0** → **phi thương mại** ⚠️ |
| **Giấy phép ASR** | Whisper (OpenAI): **MIT** ✅ | MIT ✅ | MIT ✅ |

### Nhận xét
- **Cặp A** bám sát ràng buộc của bạn nhất: **RAM < 1.5 GB**, **trễ ~1.5 s**,
  **chạy CPU**, giấy phép đều cho phép phân phối. → *đề xuất làm mặc định.*
- **Cặp B** cho bản dịch tự nhiên hơn (model huấn luyện riêng cho Anh–Việt),
  đổi lại nặng và chậm hơn chút. Cần **xác nhận giấy phép envit5** trước khi
  đóng gói link tải.
- **Cặp C** chất lượng cao nhất nhưng **NLLB là CC-BY-NC** (không dùng thương
  mại) và **dễ vượt mốc RAM/độ trễ** — chỉ nên là tuỳ chọn cho máy mạnh.

### Việc cần làm sau khi bạn chọn
1. Chốt cặp (hoặc yêu cầu đo thử trên máy thật).
2. Chuyển model dịch sang ONNX/CT2 int8, whisper sang ggml q5.
3. Điền `models/manifest.json`: URL + **SHA-256** + kích thước + giấy phép.
4. Hoàn thiện backend: `bio-asr::whisper_backend` (feature `whisper`) và
   `bio-mt::ort_backend` (feature `ort`).
5. Đo lại RAM/độ trễ, ghi vào bảng này.

Nguồn tham khảo model mở:
[Whisper (OpenAI, MIT)](https://github.com/openai/whisper) ·
[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[Helsinki-NLP OPUS-MT](https://huggingface.co/Helsinki-NLP) ·
[VietAI/envit5-translation](https://huggingface.co/VietAI/envit5-translation) ·
[NLLB-200](https://huggingface.co/facebook/nllb-200-distilled-600M).
