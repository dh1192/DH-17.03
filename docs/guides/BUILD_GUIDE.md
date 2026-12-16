# Biên dịch, đóng gói & kiểm chứng / Build & Verification Guide

[Trang chủ](../../README.vi.md) · [English overview](../../README.md) · [Hướng dẫn sử dụng](USER_GUIDE.md) · [Kiến trúc](../architecture/ARCHITECTURE.md)

---

## 1. Công cụ phát triển (Windows x64)

- **Rust** (`x86_64-pc-windows-msvc`, ≥ 1.87 theo `rust/Cargo.toml`)
- **Visual Studio Build Tools** (Desktop development with C++, Windows SDK, CMake; NASM tùy chọn)
- **Python 3.10+** (`py -3` hoặc `python`)
- **.NET SDK 8+** (cho `sensorhost`)
- **Inno Setup 6/7** (`ISCC.exe`) để đóng gói `DH_17.03_Setup.exe`

```cmd
rustc -vV
cargo --version
cmake --version
py -3 --version
dotnet --info
where ISCC.exe
```

---

## 2. Cập nhật nhanh bản đang cài (không cần tạo bộ cài EXE)

Từ thư mục gốc repo (chạy bằng tài khoản Windows thường, không chạy Admin):

```cmd
UPDATE_DH1703.cmd
```

Tùy chọn:
- `--ui-only`: Chỉ đồng bộ `data/` và `packaging\dh1703\scripts\`, bỏ qua biên dịch Rust.
- `--no-launch`: Không tự mở lại `DuyHaiAIMonitor.exe`.
- `--no-pause`: Không dừng chờ phím ở cuối script.

---

## 3. Kiểm tra mã nguồn & test tự động

```cmd
py -3 packaging\dh1703\VERIFY_SOURCE.py
py -3 -m unittest discover -s tools\dh1703_accounts -p "test_*.py" -v
cargo test --manifest-path rust\Cargo.toml --locked -p lp-services -p libre-panel -p lp-theme -p lp-render
```

---

## 4. Tạo bộ cài đơn `DH_17.03_Setup.exe`

### Cách A · Build sạch từ mã nguồn (`BUILD_FROM_SOURCE.ps1`)

Thoát DH 17.03 khỏi khay hệ thống trước khi chạy:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\scripts\BUILD_FROM_SOURCE.ps1
```

Script kiểm tra manifest `packaging\dh1703\manifests\source-overlay-final.json`, chạy `cargo test --locked`, build Rust Release, biên dịch native DLL (`BUILD_NATIVE_DLLS.ps1`), tải dependency đã pin qua `build_helpers.py`, build C# `sensorhost`, tạo `RUST-LICENSES.txt` và gọi `BUILD_SETUP.ps1`.

### Cách B · Đóng gói từ app đang cài (`BUILD_SETUP.ps1`)

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\scripts\BUILD_SETUP.ps1
```

Tuỳ chọn:
- `-InnoCompiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"` nếu `ISCC.exe` không nằm trên `PATH`.
- `-IncludePersonalTheme`: đóng gói kèm đúng 1 theme có tên `HUY BAO` trong `%APPDATA%\DuyHaiAIMonitor\themes` (kiểm tra bản quyền media trước khi chia sẻ).

File đích: `%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe` kèm file `.sha256`.

---

## 5. Trạng thái kiểm chứng (Verification Notes)

- Các kiểm chứng tự động (`cargo test --locked`, `tools/dh1703_accounts` unittest, `VERIFY_SOURCE.py`, fixture MP4 preview gate) xác nhận logic Rust, giao thức relay HMAC, render theme và tính toàn vẹn manifest.
- Bản cài sạch trên VM/máy mới, độ ổn định USB dài hạn, chuyển động video vật lý và tài khoản live nhiều phiên cần xác nhận trực tiếp trên phần cứng mục tiêu sau mỗi đợt phát hành.
