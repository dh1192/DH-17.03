# Hướng dẫn cài đặt, sử dụng & xử lý sự cố / User Guide

[Trang chủ](../../README.vi.md) · [English overview](../../README.md) · [Biên dịch & Đóng gói](BUILD_GUIDE.md) · [Kiến trúc](../architecture/ARCHITECTURE.md)

---

## Phần 1 · Cài đặt, nâng cấp, sao lưu & gỡ bỏ

### Trước khi cài

Bộ cài mục tiêu là `DH_17.03_Setup.exe` (Windows x64). Source ZIP không phải bộ cài. Kiểm tra file với SHA-256 do chính nơi build cung cấp:

```cmd
certutil -hashfile "%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe" SHA256
```

Đối chiếu với `DH_17.03_Setup.exe.sha256`. Windows 10/11 x64 cần WebView2 Runtime, .NET Framework 4.7.2+ cho dịch vụ cảm biến. CLI AI được cài riêng. Không chạy toàn bộ app hoặc AI CLI dưới quyền Administrator.

### Cài mới hoặc nâng cấp

1. Thoát DH 17.03 từ biểu tượng ở khay hệ thống. Thoát phần mềm điều khiển cùng panel.
2. Với nâng cấp, sao lưu cấu hình/theme riêng trước.
3. Chạy EXE bằng tài khoản Windows thông thường và chọn các tùy chọn cần thiết:
   - **Start DH 17.03 in the background when I sign in to Windows**
   - **Enable hardware sensor service** (cần UAC cho Windows service `LibrePanelSensors`)
   - **Install the signed PawnIO hardware driver if needed** (tùy chọn)
   - **Create a desktop shortcut** (tùy chọn)
4. Mở từ Start Menu **DH 17.03** và kiểm tra **Start**, **Settings → Sensors**, trạng thái màn hình.

| Thành phần | Đường dẫn / định danh nội bộ |
| --- | --- |
| Thư mục app | `%LOCALAPPDATA%\Programs\DuyHaiAIMonitor` |
| EXE giao diện | `DuyHaiAIMonitor.exe` |
| CLI chẩn đoán | `libre-panel.exe` (tên tương thích) |
| Data | `share\libre-panel` trong thư mục app |
| Cấu hình/theme người dùng | `%APPDATA%\DuyHaiAIMonitor` |
| Dịch vụ | `LibrePanelSensors`, Windows service đặc quyền |
| Hồ sơ AI | `%LOCALAPPDATA%\DH1703\AI-Profiles` |

Một số tên kỹ thuật giữ nguyên `Libre*` để tương thích. Không đổi tên EXE/driver thủ công.

### Kiểm tra sau khi cài

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" devices
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" sensors --check-service
sc query LibrePanelSensors
```

### Sao lưu, khôi phục & gỡ cài đặt

- **Sao lưu:** Thoát app, sao chép `%APPDATA%\DuyHaiAIMonitor` sang nơi lưu trữ cá nhân. Không đưa hồ sơ CLI hoặc config cá nhân lên GitHub.
- **Gỡ cài đặt:** Dùng **Settings → Apps → Installed apps → DH 17.03 → Uninstall**. Không xóa file khi app còn chạy.

---

## Phần 2 · Sử dụng màn hình MAJESTY, cảm biến & đa tài khoản AI

### 1. Màn hình MAJESTY và giao diện

| Mục | Chức năng |
| --- | --- |
| Start | Theme đang chạy, ảnh render, trạng thái panel, chỉnh sáng, xoay, pause/refresh |
| Design | Chỉnh theme, layer, background, widget và Live values |
| Settings | Panel, cảm biến, AI activity, khởi động và hệ thống |

Kết nối panel qua USB. Chọn MAJESTY 9.16 (1920 × 462) nếu thiết bị khớp. Chọn theme `duyhai-majesty-1920x462` hoặc `dh1703-multi-accounts`. Chỉnh hướng xoay (0°, 90°, 180°, 270°) và độ sáng phù hợp (khởi đầu ~60%).

### 2. CPU/GPU và cảm biến

Vào **Settings → Sensors → Advanced → How it is read → Sensor service**. Kiểm tra Mode = `sensor service` và trạng thái `reachable`. Không cần mở LibreHardwareMonitor riêng khi dùng service.

![Trích ảnh kiểm tra Sensor service từ máy phát triển](../architecture/sensor-service.png)

Trong Design, bật **Live values**; khi tắt, preview dùng dữ liệu mẫu. Sau khi chỉnh theme, bấm **To the panel**.

### 3. Chuẩn bị & kết nối CLI AI

Kiểm tra các CLI chính thức trong CMD:

```cmd
codex --version
claude --version
agy --version
```

- **Codex / Claude Code:** Có thể tạo nhiều hồ sơ (`CODEX_HOME` / `CLAUDE_CONFIG_DIR` dưới `%LOCALAPPDATA%\DH1703\AI-Profiles\...`) và thêm trong **Settings → Game mode and more → AI activity** hoặc qua `tools\dh1703_accounts\DH_ACCOUNTS.cmd`.
- **Google AI / Antigravity:** Slot 1 đồng bộ read-only với phiên `agy` hiện tại (`agy login --status`, `agy usage --json`). Các Slot 2+ kết nối Chrome cô lập qua Windows local worker ngay trong **Settings → AI activity**.
- **Hiển thị tràn chéo (Cross-platform Overflow):** Trên theme Majesty 1920 × 462, khi một nền tảng có > 5 tài khoản, thẻ tài khoản thứ #6–#9 tự động mở rộng liền mạch sang vùng trống của nền tảng bên cạnh với kích thước chuẩn đồng nhất (`418×42`).

### 4. Theme, ảnh và video nền

1. Sao lưu/export theme trước khi sửa. Design → Background → Picture or video → chọn file.
2. Hỗ trợ PNG/JPEG/WebP/GIF và MP4/WebM/MOV/M4V/MKV qua FFmpeg.
3. Nếu nền mới không hiện, kiểm tra layer `background-media` và ẩn layer cũ nếu cần.
4. Với video: Cover / Contain / Stretch, Speed = 1, Background FPS = 5, bật **Settings → Panel → Motion on the panel → Full motion**.

---

## Phần 3 · Xử lý sự cố thường gặp

| Hiện tượng | Kiểm tra đầu tiên |
| --- | --- |
| Không tìm thấy panel | `libre-panel.exe devices`, cáp/cổng USB, thoát phần mềm vendor trùng |
| Preview trống / FreeType lỗi | Kiểm tra đủ `freetype.dll`, `jpeg62.dll`, `libwebp*.dll` cạnh EXE |
| Design có số nhưng Start thiếu | Bật Live values, kiểm tra Sensor service (`sc query LibrePanelSensors`) |
| Đã đổi nền nhưng nền cũ còn | Kiểm tra layer `background-media` có đang che không |
| MP4 lỗi hoặc đen | Kiểm tra `tools\ffmpeg.exe`, dùng H.264 `yuv420p` |
| Không có quota AI | Kiểm tra `codex login status` / `claude auth status` / `agy usage --json` |
| `ISCC.exe NOT FOUND` | Cài Inno Setup 6/7 hoặc truyền `-InnoCompiler` |
| `Snapshot source changed` | Chạy `py -3 packaging\dh1703\VERIFY_SOURCE.py` |

### Lệnh chẩn đoán nhanh

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" devices
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" doctor
powershell -NoProfile -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\CHECK_USB.ps1" -Seconds 60
powershell -NoProfile -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\ENABLE_SENSORS.ps1"
```

Trước khi gửi log, che email, đường dẫn cá nhân và token cục bộ. Xem chính sách bảo mật tại [SECURITY.md](../project/SECURITY.md).
