# Cài đặt DH 17.03 / Installation

[Trang chủ](README.vi.md) · [English overview](README.md) · [Build](BUILD.md)

## Trước khi cài

Bộ cài mục tiêu là `DH_17.03_Setup.exe` (Windows x64). Source ZIP không phải bộ cài. Kiểm tra file với SHA-256 do chính nơi build cung cấp:

```cmd
certutil -hashfile "%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe" SHA256
```

Đối chiếu với `DH_17.03_Setup.exe.sha256`. Hash xác nhận tính toàn vẹn so với bản tham chiếu, không thay thế chữ ký số. Binary DH chưa được dự án ký số. Không chạy file nhận từ nguồn lạ; không tắt SmartScreen hoặc phần mềm bảo vệ. Windows 10/11 x64 cần WebView2 Runtime, .NET Framework 4.7.2+ cho dịch vụ cảm biến. CLI AI được cài riêng.

## Cài mới hoặc nâng cấp

1. Thoát DH 17.03 từ biểu tượng ở khay hệ thống. Thoát phần mềm điều khiển cùng panel. Không gỡ ứng dụng/vendor driver nếu chưa xác định xung đột.
2. Với nâng cấp, sao lưu cấu hình/theme riêng (mục dưới). Đừng xóa thư mục cài đặt trước khi có bản thay thế đã kiểm tra.
3. Chạy EXE bằng tài khoản Windows thông thường. Đọc giấy phép và tùy chọn:
   - **Start DH 17.03 in the background when I sign in to Windows**: tự khởi động khi đăng nhập, không phải trước màn hình đăng nhập.
   - **Enable hardware sensor service**: cần UAC cho Windows service.
   - **Install the signed PawnIO hardware driver if needed**: tùy chọn, mặc định không chọn; chỉ bật nếu cần và đã kiểm tra tương thích/chữ ký. Để cài PawnIO qua bộ cài, cũng chọn sensor service.
   - **Create a desktop shortcut**: tùy chọn.
4. Mở từ Start Menu **DH 17.03**. Cấu hình mặc định được tạo chỉ khi chưa có; bản cài cũ có thể vẫn dùng motion calm/fps 1. Không đè theme hoặc hồ sơ đăng nhập cũ.
5. Kiểm tra **Start**, **Settings → Sensors**, trạng thái màn hình và đăng nhập lại Windows để xác nhận autostart. Xem [USER_GUIDE.md](USER_GUIDE.md).

| Thành phần | Đường dẫn / định danh nội bộ |
| --- | --- |
| Thư mục app | `%LOCALAPPDATA%\Programs\DuyHaiAIMonitor` |
| EXE giao diện | `DuyHaiAIMonitor.exe` |
| CLI chẩn đoán | `libre-panel.exe` (tên tương thích) |
| Data | `share\libre-panel` trong thư mục app |
| Cấu hình/theme người dùng | `%APPDATA%\DuyHaiAIMonitor` |
| Dịch vụ | `LibrePanelSensors`, Windows service đặc quyền |
| Hồ sơ AI tự tạo theo hướng dẫn | `%LOCALAPPDATA%\DH1703\AI-Profiles` |

Một số tên kỹ thuật vẫn sử dụng Libre vì tính tương thích; giữ nguyên. Không đổi tên EXE/driver thủ công.

## Kiểm tra sau khi cài

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" devices
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" sensors --check-service
sc query LibrePanelSensors
```

Màn hình mục tiêu có VID/PID 33C3:7792, cổng COM có thể thay đổi. `reachable` hoặc service chạy chỉ xác nhận nguồn dữ liệu liên lạc được, không bảo đảm mọi cảm biến đều có số liệu. Xác nhận từng trường thật trong Start, Design và trên panel.

## Sao lưu và khôi phục

Thoát app trước khi sao lưu. Sao chép riêng `%APPDATA%\DuyHaiAIMonitor` sang nơi lưu trữ cá nhân có kiểm soát truy cập. Export theme HUY BAO từ app hoặc lưu riêng thư mục theme để giữ hình/video gốc. Sao lưu hồ sơ CLI chỉ bằng cơ chế bảo mật phù hợp của nhà cung cấp; chúng có thể chứa credential, không đưa lên GitHub hay nhúng bộ cài. Nếu khôi phục backup, giữ lại một bản cấu hình hiện hành, dùng đúng phiên bản app tương ứng rồi đăng nhập lại CLI nếu cần. Không sao chép token qua máy khác tùy tiện.

## Gỡ cài đặt và quay lui

Dùng **Settings → Apps → Installed apps / Apps & features → DH 17.03 → Uninstall** nếu cài bằng Setup. Với bản cài bằng script cũ, dùng công cụ gỡ tương ứng của bản đó; không xóa file khi app còn chạy. Bộ cài thiết kế giữ lại cấu hình người dùng, tắt autostart và không tự gỡ service/PawnIO dùng chung. Kiểm tra ứng dụng khác có sử dụng chúng trước khi quản lý/gỡ riêng. Khôi phục bản EXE trước từ bộ cài đáng tin cậy và backup nếu bản mới lỗi. Không xóa driver/registry hàng loạt.

**English summary:** verify the installer hash, close competing panel apps, install per-user, enable only the system components you need, keep personal state outside Git, and verify sensors and autostart. Clean-machine setup and uninstall have not yet been accepted for the consolidated release.
