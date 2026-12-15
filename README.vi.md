<div align="center">
  <img src="packaging/icons/libre-panel-512.png" width="104" alt="Biểu tượng DH 17.03">
  <h1>DH 17.03</h1>
  <p><strong>Ứng dụng theo dõi phần cứng và tài khoản AI · Windows x64</strong></p>
  <p><a href="README.md">English</a> · <a href="INSTALL.md">Cài đặt</a> · <a href="USER_GUIDE.md">Sử dụng</a> · <a href="BUILD.md">Biên dịch</a></p>
</div>

> **Bản lưu mã nguồn phát triển 0.1.0 — 15/12/2026.** Đã hợp nhất đến Video Fix. Chưa phải bản stable: cần nghiệm thu build hợp nhất, bộ cài trên máy sạch và chuyển động video thật trên màn hình USB. Xem [kết quả kiểm chứng](docs/dh1703/VERIFICATION.md).

## Giới thiệu

DH 17.03 tập trung theo dõi CPU/GPU, thông tin sử dụng gói AI và hiển thị theme trên màn hình USB MAJESTY AIO 9.16 inch. Dự án phát triển từ Libre Panel, ưu tiên Windows, dùng một giao diện duy nhất và dịch vụ cảm biến chạy nền khi cần. Không tích hợp mật khẩu/token hoặc gói đăng ký AI; đăng nhập qua CLI chính thức của từng nhà cung cấp.

![Sơ đồ chức năng minh họa DH 17.03](docs/dh1703/overview.svg)

## Tính năng

| Nhóm | Phạm vi hỗ trợ |
| --- | --- |
| Phần cứng | Tải CPU/GPU, nhiệt độ, xung nhịp, công suất, quạt khi cảm biến hỗ trợ; dịch vụ LibreHardwareMonitorLib tùy chọn |
| Tài khoản AI | Tối đa 4 Codex và 4 Claude độc lập; 1 phiên Antigravity CLI hiện hành |
| Quota | 5 giờ / tuần, thời gian reset nếu có; phân biệt số liệu chưa biết hoặc hết hạn, không gán quota Google cho tài khoản Codex/Claude độc lập |
| Màn hình | Theme MAJESTY 1920 × 462, bản gốc 1920 × 480, theme Multi Accounts, xoay bốn hướng, chỉnh sáng và chạy nền |
| Hình nền | PNG/JPEG/WebP/GIF, video MP4/WebM/MOV/M4V/MKV qua FFmpeg; Fit, Speed, FPS. Design hiện chỉ xem khung tĩnh; chuyển động vật lý chưa nghiệm thu |
| Hệ thống | Cài cho người dùng hiện hành, tùy chọn tự chạy lúc đăng nhập, dịch vụ cảm biến riêng và PawnIO tùy chọn |

## Bắt đầu nhanh

1. Dùng file `DH_17.03_Setup.exe` từ nguồn tin cậy và kiểm tra SHA-256. Kho này là source, không chứa EXE cài đặt đã hoàn thiện. Nếu chưa có EXE, làm theo [BUILD.md](BUILD.md).
2. Cài đặt, chọn tự chạy cùng Windows và dịch vụ cảm biến nếu cần. Chỉ xác nhận UAC cho thành phần hệ thống, không chạy toàn bộ app/CLI dưới quyền Administrator.
3. Cắm MAJESTY USB, thoát các phần mềm đang điều khiển cùng màn hình. Chọn theme ở **Start**, chỉnh độ sáng và hướng xoay.
4. Vào **Settings → Sensors → Advanced → Sensor service**, kiểm tra trạng thái cảm biến. Cài và đăng nhập CLI AI riêng nếu muốn theo dõi quota.
5. Vào **Settings → Game mode and more → AI activity** để thêm hồ sơ. Xem hướng dẫn [USER_GUIDE.md](USER_GUIDE.md).

## Yêu cầu

- Windows 10/11 x64, WebView2 Runtime, .NET Framework 4.7.2+ cho sensorhost; dùng hệ điều hành được nhà cung cấp hỗ trợ bảo mật.
- MAJESTY 9.16 inch là mục tiêu chính. Các panel kế thừa chưa được dự án DH kiểm thử đầy đủ.
- AI tùy chọn: Codex CLI (máy phát triển dùng 0.174.0), Claude Code ≥ 2.1.293, Antigravity CLI ≥ 1.5.28. Tài khoản phải có quyền truy cập lệnh quota tương ứng.
- Driver PawnIO có thể cần cho một số cảm biến, chỉ cài sau khi xác minh nguồn/chữ ký và đồng ý. Không bắt buộc cài khi cảm biến đã đầy đủ.

## Build và đóng gói

Từ thư mục source trên Windows có đầy đủ Rust MSVC ≥ 1.87, C++ Build Tools, CMake, Python 3.10+, .NET SDK 8+ và Inno Setup 6/7 (`ISCC.exe`):

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_FROM_SOURCE.ps1
```

Nếu máy đã cài đúng bản DH 17.03 đang lưu, có thể đóng gói binary hiện hành bằng:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_SETUP.ps1
```

File đích: `%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe`. Chỉ coi thành công khi script báo `DH1703_SINGLE_INSTALLER_PASS` và file tồn tại. Lần đóng gói gần nhất còn vướng không tìm thấy ISCC. Bản cài lấy từ app đang chạy chưa chứng minh khớp toàn bộ source; ưu tiên build lại trước khi phát hành công khai.

## Tài liệu đầy đủ

| Tài liệu | Nội dung |
| --- | --- |
| [INSTALL.md](INSTALL.md) | Cài, nâng cấp, sao lưu, gỡ cài đặt |
| [USER_GUIDE.md](USER_GUIDE.md) | Màn hình, theme, video, cảm biến, đa tài khoản |
| [BUILD.md](BUILD.md) | Môi trường dev và tạo EXE |
| [TROUBLESHOOTING.md](TROUBLESHOOTING.md) | Khắc phục lỗi thực tế và CMD |
| [GITHUB_UPLOAD.md](GITHUB_UPLOAD.md) | Đăng source lên GitHub từng bước |
| [CHANGELOG.md](CHANGELOG.md) / [ROADMAP.md](ROADMAP.md) | Nhật ký và kế hoạch |
| [SECURITY.md](SECURITY.md) / [CONTRIBUTING.md](CONTRIBUTING.md) | Bảo mật và đóng góp |
| [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) | Điều kiện phát hành |
| [Kiến trúc](docs/dh1703/ARCHITECTURE.md) / [Kiểm chứng](docs/dh1703/VERIFICATION.md) | Thiết kế, giới hạn và trạng thái nghiệm thu |
| [PROVENANCE.md](PROVENANCE.md) | Nguồn gốc, giấy phép, rà soát tài nguyên |

## Bản quyền và quyền riêng tư

Dự án phái sinh GPL-3.0-or-later từ [Libre Panel](https://github.com/syntensa/libre-panel), commit `426db4f00877979ea2b6d8e1006ac276e45f093e`. Giữ [LICENSE](LICENSE), [NOTICE.md](NOTICE.md) và thông báo bên thứ ba. Các tên kỹ thuật cũ được giữ để tương thích, không đại diện cho thương hiệu giao diện DH. Không tự triển khai website/workflow upstream. Không đưa hồ sơ AI, cấu hình người dùng hay bản theme cá nhân HUY BAO lên repo. Kiểm tra quyền với hình ảnh/video và nghĩa vụ phân phối trước khi công khai.
