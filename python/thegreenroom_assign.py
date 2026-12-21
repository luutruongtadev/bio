#!/usr/bin/env python3
"""
thegreenroom-assign — nghe cuộc họp tiếng Anh, hiện phụ đề tiếng Việt (chỉ người ngồi trước màn hình thấy).

Cách chạy (Windows 10 bản 2004 trở lên / Windows 11, Python 3.10+):
    py thegreenroom_assign.py                  nghe âm thanh hệ thống, hiện phụ đề
    py thegreenroom_assign.py --file a.wav     thử với một file WAV (in kết quả ra màn hình)
    py thegreenroom_assign.py --model base.en  nhận dạng chính xác hơn nhưng chậm hơn (mặc định: tiny.en)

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

# In tiếng Việt an toàn cả khi đầu ra bị chuyển hướng (Windows mặc định cp1252 -> crash).
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8", errors="replace")
    except Exception:  # noqa: BLE001
        pass

# Luồng tính toán (OpenMP) mặc định "quay chờ" tốn CPU sau mỗi lần xử lý; cho chúng ngủ
# ngay để nhường CPU cho video / app họp. Phải đặt TRƯỚC khi nạp ctranslate2.
os.environ.setdefault("OMP_WAIT_POLICY", "PASSIVE")
os.environ.setdefault("KMP_BLOCKTIME", "0")

HERE = Path(__file__).resolve().parent

# Khi nghe trực tiếp chỉ in "Running"; thông tin chi tiết chỉ in ở --file / --tu-kiem-tra.
# Lỗi, cảnh báo và việc cài/tải lần đầu luôn được in.
VERBOSE = True


def info(msg):
    if VERBOSE:
        print(msg)

MODELS_DIR = HERE / "models"
RECORD_DIR = HERE / "ban_ghi"

# Bản đóng gói: thư viện nằm sẵn trong thư mục "libs" cạnh file này (build cho
# đúng một phiên bản Python). Đặt lên đầu sys.path để dùng nó thay vì cài qua pip.
LIBS_DIR = HERE / "libs"
BUNDLED = LIBS_DIR.is_dir()
if BUNDLED:
    sys.path.insert(0, str(LIBS_DIR))
    _built_for = (LIBS_DIR / "PYTHON_VERSION").read_text().strip() if (LIBS_DIR / "PYTHON_VERSION").exists() else ""
    _running = f"{sys.version_info.major}.{sys.version_info.minor}"
    if _built_for and _built_for != _running:
        sys.exit(f"Gói này đóng gói cho Python {_built_for}, nhưng máy đang chạy Python {_running}. "
                 f"Hãy chạy bằng: py -{_built_for} thegreenroom_assign.py")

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

    if BUNDLED:
        return  # thư viện đã đóng gói kèm, không cài gì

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
    marker = target / ".sha256-ok"
    if not marker.exists():
        for name, digest in MT_FILES.items():
            if digest and sha256(target / name) != digest:
                (target / name).unlink()
                sys.exit(f"File model {name} sai SHA-256 (tải lỗi hoặc bị sửa). Đã xoá, hãy chạy lại.")
        marker.write_text("ok")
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


# Model nhận dạng (Systran/faster-whisper-*, MIT), ghim đúng commit + SHA-256 của model.bin.
WHISPER_MODELS = {
    "tiny.en": ("0d3d19a32d3338f10357c0889762bd8d64bbdeba",
                "1a5afae06a4db91c975c9a9d78be5cc110ee4ea022ad57d55492e4550e936b2a"),
    "base.en": ("3d3d5dee26484f91867d81cb899cfcf72b96be6c",
                "2a166925539a16005f14ff328359f9b9adb9dc4fb631bb3b227526862e93e2ef"),
    "small.en": ("d1d751a5f8271d482d14ca55d9e2deeebbae577f",
                 "62b2a45b05ee59acb4a5341b33ee35e041395d378d418a18acfe4c9e768ee37a"),
}
WHISPER_FILES = ["model.bin", "config.json", "tokenizer.json", "vocabulary.txt"]


def get_whisper_model(name):
    """Thư mục model nhận dạng; chỉ tải khi chưa có (sau đó dùng offline, không hỏi mạng)."""
    if name not in WHISPER_MODELS:
        sys.exit(f"Model không hỗ trợ: {name}. Chọn một trong: {', '.join(WHISPER_MODELS)}")
    revision, digest = WHISPER_MODELS[name]
    target = MODELS_DIR / f"faster-whisper-{name}"
    target.mkdir(parents=True, exist_ok=True)
    for f in WHISPER_FILES:
        if not (target / f).exists():
            from huggingface_hub import hf_hub_download

            print(f"Đang tải model nhận dạng {name}: {f} ...")
            hf_hub_download(f"Systran/faster-whisper-{name}", f, revision=revision, local_dir=target)
    marker = target / ".sha256-ok"  # kiểm SHA-256 một lần (file 145 MB, đọc mất vài giây)
    if not marker.exists():
        if sha256(target / "model.bin") != digest:
            (target / "model.bin").unlink()
            sys.exit(f"Model nhận dạng {name} sai SHA-256 (tải lỗi hoặc bị sửa). Đã xoá, hãy chạy lại.")
        marker.write_text(digest)
    return target


class Recognizer:
    """Nhận dạng tiếng Anh bằng Whisper (faster-whisper, int8, CPU)."""

    def __init__(self, model_name, threads):
        from faster_whisper import WhisperModel

        path = get_whisper_model(model_name)
        info(f"Đang nạp model nhận dạng '{model_name}'...")
        self.model = WhisperModel(str(path), device="cpu", compute_type="int8", cpu_threads=threads)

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
    """Gom âm thanh 16 kHz; trả về một đoạn khi người nói ngừng ~0.5 s, hoặc ở khoảng lặng ngắn sau ~4 s (tối đa 6 s)."""

    MAX_THRESHOLD = 0.03  # tiếng nói thường ở mức 0,05–0,3

    def __init__(self, rate=16000, silence_s=0.5, max_s=4.0, hard_max_s=6.0, min_s=1.5, min_threshold=0.006):
        import collections

        import numpy as np

        self.np = np
        self.rate, self.silence, self.max, self.min = rate, silence_s, max_s, min_s
        self.hard_max = hard_max_s
        self.min_thr = min_threshold
        # Mức ồn nền = mức ở bách phân vị 10 trong ~10 s gần nhất; "lặng" = dưới 2,5 lần mức đó.
        # (Dùng mức nhỏ nhất thì một khoảnh khắc lặng tuyệt đối kéo ngưỡng xuống quá thấp.)
        # Ngưỡng cố định không dùng được: tiếng nền cuộc họp thường cao hơn nó.
        # Có trần MAX_THRESHOLD: nếu âm thanh to liên tục (nhạc, nói liền) thì "ồn nền"
        # dâng lên bằng tiếng nói và tiếng nói sẽ bị coi là im lặng.
        self.levels = collections.deque(maxlen=100)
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
        floor = float(np.percentile(self.levels, 10))  # bỏ qua vài khoảnh khắc lặng bất thường
        threshold = min(self.MAX_THRESHOLD, max(self.min_thr, 2.5 * floor))
        loud = level > threshold
        if not self.voiced and not loud:
            return None  # bỏ qua im lặng trước khi có tiếng
        self.voiced = True
        self.buf.append((chunk, loud))
        self.n += len(chunk)
        self.quiet = 0 if loud else self.quiet + len(chunk)
        dur = self.n / self.rate
        if dur >= self.min and self.quiet >= self.silence * self.rate:
            return self._cut(len(self.buf))  # người nói ngừng: chốt cả đoạn
        if dur >= self.max:
            # Quá 4 s: cắt ở khoảng lặng THẬT gần nhất trong ~1,5 s cuối (giữa các cụm từ).
            # Không có thì đợi tiếp tới khoảng lặng đầu tiên, tối đa 6 s.
            # (Cắt ở chỗ "nhỏ tiếng nhất" dễ rơi vào giữa một từ -> nhận dạng sai.)
            first = max(1, len(self.buf) - int(1.5 * self.rate / max(1, len(chunk))))
            pauses = [i for i in range(first, len(self.buf)) if not self.buf[i][1]]
            if pauses:
                return self._cut(pauses[-1] + 1)
            if dur >= self.hard_max:
                return self._cut(len(self.buf))
        return None

    def _cut(self, k):
        np = self.np
        out = np.concatenate([c for c, _ in self.buf[:k]])
        rest = self.buf[k:]
        self.buf = rest
        self.n = sum(len(c) for c, _ in rest)
        self.quiet = 0
        self.voiced = bool(rest)
        return out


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
    info(f"Đang nghe: {dev['name']} ({rate} Hz, {ch} kênh)")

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
        self.vi = tk.Label(root, text="thegreenroom-assign đang nghe… (chuột phải để đóng)", fg="white", bg="black",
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


BELOW_NORMAL_PRIORITY_CLASS = 0x4000


def lower_priority():
    """Chạy thegreenroom-assign ở mức ưu tiên dưới bình thường: khi CPU bận, video và app họp được dùng
    CPU trước, thegreenroom-assign chỉ dùng phần còn dư (phụ đề có thể chậm hơn chút, nhưng không làm giật)."""
    if sys.platform != "win32":
        return False
    import ctypes

    k32 = ctypes.windll.kernel32
    k32.GetCurrentProcess.restype = ctypes.c_void_p
    return bool(k32.SetPriorityClass(ctypes.c_void_p(k32.GetCurrentProcess()), BELOW_NORMAL_PRIORITY_CLASS))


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
    print("Running")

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
        info(f"Đã lưu bản ghi: {saved} (và file .md cùng tên)")


def self_test(model_name):
    """Kiểm tra từng phần, in OK/LỖI. Trả về mã thoát 0 nếu tất cả đều ổn."""
    failures = []

    def check(name, fn):
        try:
            info = fn()
            print(f"[OK]   {name}" + (f": {info}" if info else ""))
        except (Exception, SystemExit) as e:  # noqa: BLE001 — muốn báo mọi lỗi, kể cả sys.exit
            print(f"[LỖI]  {name}: {e}")
            failures.append(name)

    check("Python", lambda: sys.version.split()[0] + (" + thư viện đóng gói kèm" if BUNDLED else ""))
    check("Thư viện", lambda: [__import__(m) for m in REQUIRED] and "đủ")
    check("Model nhận dạng", lambda: Recognizer(model_name, 2) and model_name)
    check("Dịch thử", lambda: "Can everyone see my screen? -> " + Translator(2)("Can everyone see my screen?"))
    if sys.platform == "win32":
        def caption():
            win = CaptionWindow(26, False, 0.85, True)
            win.show("Self-test", "thegreenroom-assign tự kiểm tra: phụ đề ẩn khỏi chia sẻ màn hình")
            win.root.after(1500, win.close)
            win.root.mainloop()
            win.root.destroy()
            return "đã xác nhận WDA_EXCLUDEFROMCAPTURE"

        def loopback():
            import pyaudiowpatch as pyaudio

            p = pyaudio.PyAudio()
            try:
                return p.get_default_wasapi_loopback()["name"]
            finally:
                p.terminate()

        check("Phụ đề ẩn khỏi chia sẻ màn hình", caption)
        check("Thiết bị thu âm hệ thống", loopback)
    print("\nTất cả đều ổn." if not failures else f"\nCó {len(failures)} mục lỗi: {', '.join(failures)}")
    return 1 if failures else 0


def main():
    ap = argparse.ArgumentParser(description="Phụ đề tiếng Việt cho cuộc họp tiếng Anh")
    ap.add_argument("--file", help="thử với một file WAV thay vì nghe trực tiếp")
    # tiny.en: đo trên đoạn 4 s nhanh hơn base.en 2,4 lần (0,33 s so với 0,79 s), CPU giảm
    # một nửa -> ít làm giật video / app họp hơn. Đổi lại kém chính xác hơn khi giọng khó nghe.
    ap.add_argument("--model", default="tiny.en", choices=list(WHISPER_MODELS),
                    help="model nhận dạng: tiny.en (mặc định, nhanh nhất), base.en (chính xác hơn), "
                         "small.en (chính xác nhất, chậm)")
    ap.add_argument("--font", type=int, default=26, help="cỡ chữ phụ đề")
    ap.add_argument("--top", action="store_true", help="đặt phụ đề ở trên thay vì dưới")
    ap.add_argument("--opacity", type=float, default=0.85, help="độ đục nền 0.3–1.0")
    ap.add_argument("--song-ngu", action="store_true", help="hiện cả câu tiếng Anh")
    ap.add_argument("--tu-kiem-tra", action="store_true", help="kiểm tra thư viện, model, phụ đề, thu âm")
    ap.add_argument("--tai-model", action="store_true", help="chỉ tải model rồi thoát (dùng khi đóng gói)")
    args = ap.parse_args()

    ensure_packages()
    if args.tai_model:
        get_whisper_model(args.model)
        get_mt_model()
        print("Đã tải xong model.")
        return
    if args.tu_kiem_tra:
        sys.exit(self_test(args.model))

    global VERBOSE
    if not args.file:
        VERBOSE = False  # nghe trực tiếp: cửa sổ đen chỉ hiện "Running"
    lower_priority()
    threads = max(2, (os.cpu_count() or 4) // 2)
    asr = Recognizer(args.model, threads)
    mt = Translator(threads)
    info("Model đã sẵn sàng (chạy offline).")

    if args.file:
        run_file(args.file, asr, mt)
    elif sys.platform != "win32":
        sys.exit("Chế độ nghe trực tiếp chỉ chạy trên Windows. Dùng --file để thử.")
    else:
        run_live(args, asr, mt)


if __name__ == "__main__":
    main()
