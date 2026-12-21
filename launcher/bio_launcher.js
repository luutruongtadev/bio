#!/usr/bin/env node
// Bio launcher (Node.js) — chạy Bio khi Windows chặn mở bio.exe.
//
// Dùng khi bạn đã có Node.js. Script gỡ "Mark of the Web" của bio.exe bằng
// cách xoá luồng phụ Zone.Identifier (qua PowerShell Unblock-File), rồi chạy
// bio.exe. Do người dùng chủ động, hợp lệ, không qua mặt cơ chế bảo vệ.
// Không cần admin, không nối mạng.
//
// Cách dùng:  node bio_launcher.js   (đặt cùng thư mục với bio.exe)

const path = require("path");
const fs = require("fs");
const { spawn } = require("child_process");

if (process.platform !== "win32") {
  console.log("Launcher nay chi chay tren Windows.");
  process.exit(1);
}

const here = __dirname;
const exe = path.join(here, "bio.exe");

if (!fs.existsSync(exe)) {
  console.log(`Khong tim thay bio.exe canh file nay: ${exe}`);
  console.log("Hay dat bio_launcher.js cung thu muc voi bio.exe.");
  process.exit(1);
}

// Go Mark of the Web bang Unblock-File (chac chan, dung cho moi loai ADS).
try {
  const ps = spawn(
    "powershell",
    ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", `Unblock-File -LiteralPath '${exe.replace(/'/g, "''")}'`],
    { stdio: "ignore" }
  );
  ps.on("close", launch);
  ps.on("error", launch); // khong co powershell thi van thu chay
} catch {
  launch();
}

function launch() {
  console.log("Dang khoi chay Bio...");
  const child = spawn(exe, [], { cwd: here, detached: true, stdio: "ignore" });
  child.unref();
}
