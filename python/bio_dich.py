#!/usr/bin/env python3
"""
Bio — nghe cuộc họp tiếng Anh, hiện phụ đề tiếng Việt (chỉ người ngồi trước màn hình thấy).

Cách chạy (Windows 10 bản 2004 trở lên / Windows 11, Python 3.10+):
    py bio_dich.py                  nghe âm thanh hệ thống, hiện phụ đề
    py bio_dich.py --file a.wav     thử với một file WAV (in kết quả ra màn hình)
    py bio_dich.py --model small.en nhận dạng chính xác hơn nhưng chậm hơn

Lần đầu: tự cài thư viện (pip) và tự tải model (~220 MB). Cần mạng MỘT lần.
Sau đó chạy hoàn toàn offline: âm thanh và văn bản không rời khỏi máy.

Đóng: bấm chuột phải vào dòng phụ đề, hoặc Ctrl+C trong cửa sổ đen.
Bản ghi song ngữ (.srt + .md) được lưu vào thư mục "ban_ghi" cạnh file này khi đóng.

Dựa trên ý tưởng của Cicada (https://github.com/wquguru/cicada, Apache-2.0).
"""

import argparse
import hashlib
import os
import queue
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
MODELS_DIR = HERE / "models"
RECORD_DIR = HERE / "ban_ghi"

# ---------------------------------------------------------------- cài thư viện
REQUIRED = {  # tên import -> tên gói pip
    "numpy": "numpy",
    "faster_whisper": "faster-whisper",
    "sentencepiece": "sentencepiece",
}
if sys.platform == "win32":
    REQUIRED["pyaudiowpatch"] = "PyAudioWPatch"


def ensure_packages():
    import importlib.util

    missing = [pkg for mod, pkg in REQUIRED.items() if importlib.util.find_spec(mod) is None]
    if not missing:
        return
    print(f"Lần đầu chạy: đang cài thư viện {', '.join(missing)} (chỉ một lần)...")
    in_venv = sys.prefix != getattr(sys, "base_prefix", sys.prefix)
    user = [] if in_venv else ["--user"]  # --user không dùng được trong venv
    cmd = [sys.executable, "-m", "pip", "install", *user, "--disable-pip-version-check", *missing]
    if subprocess.call(cmd) != 0:
        print("\nKhông cài được thư viện. Nếu mạng công ty có proxy, thử:")
        print(f"  {sys.executable} -m pip install --user --proxy http://PROXY:PORT {' '.join(missing)}")
        sys.exit(1)
    import site
    import importlib

    # Thư mục --user vừa tạo có thể chưa nằm trong sys.path của tiến trình này.
    user_site = site.getusersitepackages()
    if user_site not in sys.path:
        sys.path.append(user_site)
    importlib.invalidate_caches()


# ---------------------------------------------------------------- model dịch
# Bản CTranslate2 của Helsinki-NLP/opus-mt-en-vi (Apache-2.0), ghim đúng commit + SHA-256.
MT_REPO = "gaudi/opus-mt-en-vi-ctranslate2"
MT_REVISION = "7c857d6ce2db98ee7349b35c9731f189485e7dc0"
MT_FILES = {
    "model.bin": "b6a9ead6ecb19aba93eb84c61529d4ce43bafee3140b2ca663ba028c48627583",
    "source.spm": "fdd9ab486ca8ea060967105e30db7d8928729c78a67448711d2dd7c3153b37cd",
    "target.spm": "fb8ad63c818f073c246952c91b2cb1f16aa30728bf51b5c179b8481bc0e20bb5",
    "config.json": None,
    "shared_vocabulary.json": None,
}


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def get_mt_model():
    from huggingface_hub import hf_hub_download

    target = MODELS_DIR / "opus-mt-en-vi-ct2"
    target.mkdir(parents=True, exist_ok=True)
    for name, digest in MT_FILES.items():
        path = target / name
        if not path.exists():
            print(f"Đang tải model dịch: {name} ...")
            hf_hub_download(MT_REPO, name, revision=MT_REVISION, local_dir=target)
        if digest and sha256(path) != digest:
            path.unlink()
            sys.exit(f"File model {name} sai SHA-256 (tải lỗi hoặc bị sửa). Đã xoá, hãy chạy lại.")
    return target


class Translator:
    """Dịch Anh -> Việt bằng MarianMT (CTranslate2, int8, CPU)."""

    def __init__(self, threads):
        import ctranslate2
        import sentencepiece as spm

        path = get_mt_model()
        self.model = ctranslate2.Translator(
            str(path), device="cpu", compute_type="int8", intra_threads=threads
        )
        self.sp_src = spm.SentencePieceProcessor(model_file=str(path / "source.spm"))
        self.sp_tgt = spm.SentencePieceProcessor(model_file=str(path / "target.spm"))

    def __call__(self, text):
        sentences = split_sentences(text)
        if not sentences:
            return ""
        # Dịch TỪNG câu (theo lô): đưa nhiều câu một lúc thì model hay làm rơi mất câu.
        batch = [self.sp_src.encode(x, out_type=str) + ["</s>"] for x in sentences]
        out = self.model.translate_batch(batch, beam_size=2, max_decoding_length=256)
        return " ".join(self.sp_tgt.decode(r.hypotheses[0]).strip() for r in out)


def split_sentences(text):
    """Tách câu theo . ! ? và viết hoa chữ đầu (chữ thường đầu câu làm model dịch sai)."""
    import re

    parts = [x.strip() for x in re.split(r"(?<=[.!?])\s+", text.strip()) if x.strip()]
    return [x[0].upper() + x[1:] for x in parts]


class Recognizer:
    """Nhận dạng tiếng Anh bằng Whisper (faster-whisper, int8, CPU)."""

    def __init__(self, model_name, threads):
        from faster_whisper import WhisperModel

        print(f"Đang nạp model nhận dạng '{model_name}' (lần đầu sẽ tải về)...")
        self.model = WhisperModel(
            model_name,
            device="cpu",
            compute_type="int8",
            cpu_threads=threads,
            download_root=str(MODELS_DIR / "whisper"),
        )

    def __call__(self, audio16k):
        segments, _ = self.model.transcribe(
            audio16k,
            language="en",
            beam_size=1,
            vad_filter=True,
            condition_on_previous_text=False,
            without_timestamps=True,
        )
        return " ".join(s.text.strip() for s in segments).strip()


# ---------------------------------------------------------------- chia câu theo khoảng lặng
class Segmenter:
    """Gom âm thanh 16 kHz; trả về một đoạn khi người nói ngừng ~0.5 s hoặc đoạn dài ~7 s."""

    def __init__(self, rate=16000, silence_s=0.5, max_s=7.0, min_s=1.5, min_threshold=0.006):
        import collections

        import numpy as np

        self.np = np
        self.rate, self.silence, self.max, self.min = rate, silence_s, max_s, min_s
        self.min_thr = min_threshold
        # Mức ồn nền = mức nhỏ nhất trong ~5 s gần nhất; "lặng" = dưới 2,5 lần mức đó.
        # Ngưỡng cố định không dùng được: tiếng nền cuộc họp thường cao hơn nó.
        self.levels = collections.deque(maxlen=50)
        self.buf = []
        self.n = 0
        self.quiet = 0
        self.voiced = False

    def push(self, chunk):
        np = self.np
        if not len(chunk):
            return None
        level = float(np.sqrt(np.mean(chunk**2)))
        self.levels.append(level)
        threshold = max(self.min_thr, 2.5 * min(self.levels))
        loud = level > threshold
        if not self.voiced and not loud:
            return None  # bỏ qua im lặng trước khi có tiếng
        self.voiced = True
        self.buf.append(chunk)
        self.n += len(chunk)
        self.quiet = 0 if loud else self.quiet + len(chunk)
        dur = self.n / self.rate
        if dur >= self.max or (dur >= self.min and self.quiet >= self.silence * self.rate):
            out = np.concatenate(self.buf)
            self.buf, self.n, self.quiet, self.voiced = [], 0, 0, False
            return out
        return None


def to_mono_16k(data, channels, rate):
    """int16 interleaved -> float32 mono 16 kHz."""
    import numpy as np

    x = np.frombuffer(data, dtype=np.int16).astype(np.float32) / 32768.0
    if channels > 1:
        x = x.reshape(-1, channels).mean(axis=1)
    if rate != 16000 and len(x):
        n_out = int(len(x) * 16000 / rate)
        x = np.interp(np.linspace(0, len(x) - 1, n_out), np.arange(len(x)), x).astype(np.float32)
    return x


# ---------------------------------------------------------------- thu âm hệ thống (Windows)
def start_loopback(on_audio):
    """Thu âm thanh đang phát ra loa mặc định (WASAPI loopback)."""
    import pyaudiowpatch as pyaudio

    p = pyaudio.PyAudio()
    try:
        dev = p.get_default_wasapi_loopback()
    except Exception as e:  # noqa: BLE001
        sys.exit(f"Không tìm thấy thiết bị thu âm hệ thống (WASAPI loopback): {e}")
    ch, rate = dev["maxInputChannels"], int(dev["defaultSampleRate"])
    print(f"Đang nghe: {dev['name']} ({rate} Hz, {ch} kênh)")

    def cb(data, frames, info, status):
        on_audio(to_mono_16k(data, ch, rate))
        return (None, pyaudio.paContinue)

    stream = p.open(
        format=pyaudio.paInt16,
        channels=ch,
        rate=rate,
        input=True,
        input_device_index=dev["index"],
        frames_per_buffer=int(rate * 0.1),
        stream_callback=cb,
    )
    stream.start_stream()
    return p, stream


# ---------------------------------------------------------------- cửa sổ phụ đề
WDA_EXCLUDEFROMCAPTURE = 0x11
GWL_EXSTYLE = -20
WS_EX_TOPMOST = 0x00000008
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_NOACTIVATE = 0x08000000
GA_ROOT = 2


class CaptionWindow:
    def __init__(self, font_size, at_top, opacity, bilingual):
        import ctypes
        import tkinter as tk

        try:  # chữ nét trên màn hình độ phân giải cao
            ctypes.windll.shcore.SetProcessDpiAwareness(1)
        except Exception:  # noqa: BLE001
            pass

        self.user32 = user32 = ctypes.windll.user32
        user32.GetAncestor.restype = ctypes.c_void_p
        user32.GetWindowLongW.restype = ctypes.c_long
        self.ctypes = ctypes
        self.opacity = opacity
        self.root = root = tk.Tk()
        root.overrideredirect(True)  # đặt TRƯỚC khi hiện: đổi sau sẽ tạo lại cửa sổ
        root.attributes("-topmost", True)
        root.attributes("-alpha", 0.0)  # trong suốt hoàn toàn cho tới khi đã ẩn khỏi capture
        root.configure(bg="black")

        sw, sh = root.winfo_screenwidth(), root.winfo_screenheight()
        self.sw, self.sh, self.at_top = sw, sh, at_top
        self.w = int(sw * 0.8)
        wrap = self.w - 40
        self.en = tk.Label(root, text="", fg="#bbbbbb", bg="black", wraplength=wrap,
                           font=("Segoe UI", max(10, font_size * 2 // 3)))
        self.vi = tk.Label(root, text="Bio đang nghe… (chuột phải để đóng)", fg="white", bg="black",
                           wraplength=wrap, font=("Segoe UI Semibold", font_size))
        if bilingual:
            self.en.pack(padx=20, pady=(10, 0))
        self.vi.pack(padx=20, pady=(4, 12))

        # ===== AN TOÀN RIÊNG TƯ =====
        # Cửa sổ Tk chỉ chắc chắn có handle thật sau khi được hiện. Nên: hiện ở NGOÀI
        # màn hình, TRONG SUỐT hoàn toàn -> áp WDA_EXCLUDEFROMCAPTURE -> kiểm lại ->
        # chỉ khi thành công mới đưa vào vị trí và cho hiện chữ.
        root.geometry(f"{self.w}x10+{-sw * 3}+{-sh * 3}")
        root.update()
        if not self._protect():
            root.destroy()
            sys.exit(
                "LỖI: Windows không cho ẩn cửa sổ phụ đề khỏi chia sẻ màn hình "
                "(cần Windows 10 bản 2004 trở lên). Vì an toàn, phụ đề sẽ KHÔNG hiện."
            )
        self._place()
        root.attributes("-alpha", opacity)

        for widget in (root, self.en, self.vi):
            widget.bind("<Button-3>", lambda e: self.close())
        self.closed = False
        self._watch()

    def _hwnd(self):
        return self.user32.GetAncestor(self.ctypes.c_void_p(self.root.winfo_id()), GA_ROOT)

    def _protect(self):
        """Ẩn khỏi chụp/chia sẻ màn hình + không lấy focus. Trả về True nếu đã xác nhận."""
        c, u = self.ctypes, self.user32
        hwnd = c.c_void_p(self._hwnd())
        u.SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
        got = c.c_uint32(0)
        if not u.GetWindowDisplayAffinity(hwnd, c.byref(got)) or got.value != WDA_EXCLUDEFROMCAPTURE:
            return False
        ex = u.GetWindowLongW(hwnd, GWL_EXSTYLE)
        u.SetWindowLongW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST)
        return True

    def _place(self):
        self.root.update_idletasks()
        h = self.root.winfo_reqheight()
        y = int(self.sh * 0.06) if self.at_top else self.sh - h - int(self.sh * 0.10)
        self.root.geometry(f"{self.w}x{h}+{(self.sw - self.w) // 2}+{y}")

    def _watch(self):
        # Mỗi 2 s: kiểm lại việc ẩn khỏi capture (nếu mất mà không áp lại được thì ẩn
        # phụ đề ngay), và đẩy lại lên trên cùng (app họp toàn màn hình có thể đè lên).
        if self.closed:
            return
        if not self._protect():
            self.root.attributes("-alpha", 0.0)
            self.vi.config(text="")
            self.en.config(text="")
            print("CẢNH BÁO: mất chế độ ẩn khỏi chia sẻ màn hình -> đã ẩn phụ đề.")
        self.root.attributes("-topmost", True)
        self.root.after(2000, self._watch)

    def show(self, en, vi):
        self.en.config(text=en)
        self.vi.config(text=vi)
        self._place()

    def close(self):
        self.closed = True
        self.root.quit()


# ---------------------------------------------------------------- bản ghi
def srt_time(s):
    ms = int(s * 1000)
    return f"{ms // 3600000:02}:{ms % 3600000 // 60000:02}:{ms % 60000 // 1000:02},{ms % 1000:03}"


def save_transcript(items):
    if not items:
        return None
    RECORD_DIR.mkdir(exist_ok=True)
    name = time.strftime("hop-%Y%m%d-%H%M%S")
    srt = RECORD_DIR / f"{name}.srt"
    md = RECORD_DIR / f"{name}.md"
    with open(srt, "w", encoding="utf-8") as f:
        for i, (t0, t1, en, vi) in enumerate(items, 1):
            f.write(f"{i}\n{srt_time(t0)} --> {srt_time(t1)}\n{en}\n{vi}\n\n")
    with open(md, "w", encoding="utf-8") as f:
        f.write(f"# Bản ghi cuộc họp — {name}\n\n| Thời điểm | Tiếng Anh | Tiếng Việt |\n|---|---|---|\n")
        for t0, _, en, vi in items:
            f.write(f"| {srt_time(t0)} | {en.replace('|', '/')} | {vi.replace('|', '/')} |\n")
    return srt


# ---------------------------------------------------------------- chạy
def run_file(path, asr, mt):
    """Chế độ thử: nhận dạng + dịch một file âm thanh, in ra màn hình."""
    import wave

    # Đọc WAV bằng thư viện chuẩn (decode_audio của faster-whisper lỗi với av>=19).
    with wave.open(str(path), "rb") as w:
        if w.getsampwidth() != 2:
            sys.exit("Chỉ hỗ trợ file WAV 16-bit PCM.")
        audio = to_mono_16k(w.readframes(w.getnframes()), w.getnchannels(), w.getframerate())
    seg = Segmenter()
    t0 = time.time()
    step = 1600  # 0.1 s
    chunks = [audio[i:i + step] for i in range(0, len(audio), step)]
    import numpy as np
    chunks.append(np.zeros(16000, dtype=np.float32))  # khoảng lặng cuối để chốt câu
    for c in chunks:
        piece = seg.push(c)
        if piece is not None:
            s = time.time()
            en = asr(piece)
            vi = mt(en)
            print(f"\nEN: {en}\nVI: {vi}\n(xử lý {len(piece) / 16000:.1f}s âm thanh mất {time.time() - s:.2f}s)")
    print(f"\nTổng thời gian: {time.time() - t0:.1f}s")


def run_live(args, asr, mt):
    win = CaptionWindow(args.font, args.top, args.opacity, args.song_ngu)
    audio_q = queue.Queue(maxsize=200)
    text_q = queue.Queue()
    items = []
    start = time.time()
    stop = threading.Event()

    def on_audio(x):
        try:
            audio_q.put_nowait(x)
        except queue.Full:
            pass  # máy quá tải: bỏ bớt để phụ đề không bị trễ dồn

    def worker():
        seg = Segmenter()
        while not stop.is_set():
            try:
                piece = seg.push(audio_q.get(timeout=0.3))
            except queue.Empty:
                continue
            if piece is None:
                continue
            t1 = time.time() - start
            en = asr(piece)
            if not en:
                continue
            vi = mt(en)
            items.append((max(0.0, t1 - len(piece) / 16000), t1, en, vi))
            text_q.put((en, vi))

    p, stream = start_loopback(on_audio)
    threading.Thread(target=worker, daemon=True).start()
    # KHÔNG in nội dung phụ đề ra cửa sổ đen: khi chia sẻ cả màn hình, cửa sổ đó người khác thấy được.
    print("Đang chạy. Phụ đề hiện ở cửa sổ riêng. Chuột phải vào phụ đề hoặc Ctrl+C để đóng.")

    def poll():
        try:
            while True:
                en, vi = text_q.get_nowait()
                win.show(en, vi)
        except queue.Empty:
            pass
        if not win.closed:
            win.root.after(100, poll)

    win.root.after(100, poll)
    try:
        win.root.mainloop()
    except KeyboardInterrupt:
        pass
    stop.set()
    stream.stop_stream()
    stream.close()
    p.terminate()
    saved = save_transcript(items)
    if saved:
        print(f"Đã lưu bản ghi: {saved} (và file .md cùng tên)")


def main():
    ap = argparse.ArgumentParser(description="Phụ đề tiếng Việt cho cuộc họp tiếng Anh")
    ap.add_argument("--file", help="thử với một file âm thanh thay vì nghe trực tiếp")
    ap.add_argument("--model", default="base.en",
                    help="model nhận dạng: tiny.en (nhanh nhất), base.en (mặc định), small.en (chính xác hơn)")
    ap.add_argument("--font", type=int, default=26, help="cỡ chữ phụ đề")
    ap.add_argument("--top", action="store_true", help="đặt phụ đề ở trên thay vì dưới")
    ap.add_argument("--opacity", type=float, default=0.85, help="độ đục nền 0.3–1.0")
    ap.add_argument("--song-ngu", action="store_true", help="hiện cả câu tiếng Anh")
    args = ap.parse_args()

    ensure_packages()
    threads = max(2, (os.cpu_count() or 4) // 2)
    asr = Recognizer(args.model, threads)
    mt = Translator(threads)
    print("Model đã sẵn sàng (chạy offline).")

    if args.file:
        run_file(args.file, asr, mt)
    elif sys.platform != "win32":
        sys.exit("Chế độ nghe trực tiếp chỉ chạy trên Windows. Dùng --file để thử.")
    else:
        run_live(args, asr, mt)


if __name__ == "__main__":
    main()
