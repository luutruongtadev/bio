"""Test bộ cắt câu (không cần model). Chạy: py -m pytest test_thegreenroom_assign.py  hoặc  py test_thegreenroom_assign.py"""
import numpy as np

import thegreenroom_assign as b

R = 16000
STEP = R // 10  # 0,1 s mỗi khối, như khi thu âm thật


def tone(sec, amp=0.2):
    t = np.arange(int(sec * R)) / R
    return (amp * np.sin(2 * np.pi * 220 * t)).astype(np.float32)


def quiet(sec):
    return np.full(int(sec * R), 0.001, dtype=np.float32)


def feed(audio):
    seg, out = b.Segmenter(), []
    for i in range(0, len(audio), STEP):
        piece = seg.push(audio[i:i + STEP])
        if piece is not None:
            out.append(len(piece) / R)
    return out


def test_ngat_khi_nguoi_noi_ngung():
    lens = feed(np.concatenate([quiet(1), tone(2.0), quiet(1.0)]))
    assert len(lens) == 1 and 2.4 <= lens[0] <= 2.6  # 2 s tiếng + ~0,5 s lặng


def test_noi_lien_cat_o_khoang_lang_ngan_sau_4s():
    # 3,8 s tiếng, nghỉ 0,2 s (quá ngắn để chốt câu), rồi nói tiếp.
    lens = feed(np.concatenate([quiet(1), tone(3.8), quiet(0.2), tone(3.0), quiet(1.0)]))
    assert 3.9 <= lens[0] <= 4.1, lens  # cắt đúng ở khoảng nghỉ, không cắt giữa từ
    assert abs(sum(lens) - 7.5) < 0.2, lens  # không mất âm thanh nào


def test_noi_lien_khong_nghi_toi_da_6s():
    lens = feed(np.concatenate([quiet(1), tone(10.0)]))
    assert lens and abs(lens[0] - 6.0) < 0.15, lens


def test_tach_cau_va_viet_hoa():
    assert b.split_sentences("ask what. you can? ok") == ["Ask what.", "You can?", "Ok"]
    assert b.split_sentences("   ") == []


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
            print("OK", name)
