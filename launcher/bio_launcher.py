#!/usr/bin/env python3
"""Bio launcher (Python) — chạy Bio khi Windows chặn mở bio.exe.

Dùng khi bạn đã có Python cài sẵn. Script:
  1) Xoá luồng dữ liệu phụ "Zone.Identifier" (Mark of the Web) của bio.exe,
     tức gỡ cờ "tải từ Internet" khiến SmartScreen cảnh báo. Việc này do chính
     người dùng chủ động, hợp lệ, không qua mặt cơ chế bảo vệ nào.
  2) Khởi chạy bio.exe.

Không cần quyền admin. Không kết nối mạng.

Cách dùng:  py bio_launcher.py    (đặt cùng thư mục với bio.exe)
"""
import os
import sys
import subprocess

def main() -> int:
    if sys.platform != "win32":
        print("Launcher nay chi chay tren Windows.")
        return 1

    here = os.path.dirname(os.path.abspath(__file__))
    exe = os.path.join(here, "bio.exe")
    if not os.path.exists(exe):
        print(f"Khong tim thay bio.exe canh file nay: {exe}")
        print("Hay dat bio_launcher.py cung thu muc voi bio.exe.")
        input("Nhan Enter de dong...")
        return 1

    # Zone.Identifier la Alternate Data Stream; xoa file ADS = go Mark of the Web.
    zone = exe + ":Zone.Identifier"
    try:
        if os.path.exists(zone):
            os.remove(zone)
            print("Da go 'Mark of the Web' khoi bio.exe.")
    except OSError as e:
        print(f"Khong go duoc Mark of the Web ({e}); van thu khoi chay...")

    print("Dang khoi chay Bio...")
    try:
        subprocess.Popen([exe], cwd=here, close_fds=True)
    except OSError as e:
        print(f"Khong khoi chay duoc: {e}")
        return 1
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
