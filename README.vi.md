<div align="center">
  <img src="packaging/icons/libre-panel-512.png" width="104" alt="Biểu tượng DH 17.03">
  <h1>DH 17.03</h1>
  <p><strong>Ứng dụng theo dõi phần cứng và tài khoản AI · Windows x64</strong></p>
  <p><a href="README.md">English</a> · <a href="docs/guides/USER_GUIDE.md">Cài đặt &amp; Sử dụng</a> · <a href="docs/guides/BUILD_GUIDE.md">Biên dịch &amp; Kiểm chứng</a></p>
</div>

> **Bản mã nguồn phát triển 0.1.0.** Xem [Hướng dẫn biên dịch &amp; kiểm chứng](docs/guides/BUILD_GUIDE.md).

## Giới thiệu

DH 17.03 tập trung theo dõi CPU/GPU, thông tin sử dụng gói AI và hiển thị theme trên màn hình USB MAJESTY AIO 9.16 inch. Dự án phát triển từ Libre Panel, ưu tiên Windows, dùng một giao diện duy nhất và dịch vụ cảm biến chạy nền khi cần. Không tích hợp mật khẩu/token hoặc gói đăng ký AI; đăng nhập qua CLI chính thức của từng nhà cung cấp.

![Sơ đồ chức năng minh họa DH 17.03](docs/architecture/overview.svg)

## Tính năng

| Nhóm | Phạm vi hỗ trợ |
| --- | --- |
| Phần cứng | Tải CPU/GPU, nhiệt độ, xung nhịp, công suất, quạt khi cảm biến hỗ trợ; dịch vụ LibreHardwareMonitorLib tùy chọn |
| Tài khoản AI | Tối đa 4 Codex, 4 Claude độc lập và tối đa 5 Antigravity (kết nối qua Chrome ngay trong Settings hoặc relay cũ) |
| Quota | 5 giờ / tuần, thời gian reset nếu có; phân biệt số liệu chưa biết hoặc hết hạn, không gán quota Google cho tài khoản Codex/Claude độc lập |
| Màn hình | Theme MAJESTY 1920 × 462, bản gốc 1920 × 480, theme Multi Accounts, xoay bốn hướng, chỉnh sáng và chạy nền |
| Hình nền | PNG/JPEG/WebP/GIF, video MP4/WebM/MOV/M4V/MKV qua FFmpeg; Fit, Speed, FPS. Design hiện chỉ xem khung tĩnh; chuyển động vật lý chưa nghiệm thu |
| Hệ thống | Cài cho người dùng hiện hành, tùy chọn tự chạy lúc đăng nhập, dịch vụ cảm biến riêng và PawnIO tùy chọn |

## Bắt đầu nhanh

1. Dùng file `DH_17.03_Setup.exe` từ nguồn tin cậy và kiểm tra SHA-256. Kho này là source, không chứa EXE cài đặt đã hoàn thiện. Nếu chưa có EXE, làm theo [BUILD_GUIDE.md](docs/guides/BUILD_GUIDE.md).
2. Cài đặt, chọn tự chạy cùng Windows và dịch vụ cảm biến nếu cần. Chỉ xác nhận UAC cho thành phần hệ thống, không chạy toàn bộ app/CLI dưới quyền Administrator.
3. Cắm MAJESTY USB, thoát các phần mềm đang điều khiển cùng màn hình. Chọn theme ở **Start**, chỉnh độ sáng và hướng xoay.
4. Vào **Settings → Sensors → Advanced → Sensor service**, kiểm tra trạng thái cảm biến. Cài và đăng nhập CLI AI riêng nếu muốn theo dõi quota.
5. Vào **Settings → Game mode and more → AI activity** để thêm hồ sơ. Xem hướng dẫn đầy đủ tại [USER_GUIDE.md](docs/guides/USER_GUIDE.md).

## Yêu cầu

- Windows 10/11 x64, WebView2 Runtime, .NET Framework 4.7.2+ cho sensorhost; dùng hệ điều hành được nhà cung cấp hỗ trợ bảo mật.
- MAJESTY 9.16 inch là mục tiêu chính. Các panel kế thừa chưa được dự án DH kiểm thử đầy đủ.
- AI tùy chọn: Codex CLI (máy phát triển dùng 0.174.0), Claude Code ≥ 2.1.293, Antigravity CLI ≥ 1.5.28. Tài khoản phải có quyền truy cập lệnh quota tương ứng.
- Driver PawnIO có thể cần cho một số cảm biến, chỉ cài sau khi xác minh nguồn/chữ ký và đồng ý. Không bắt buộc cài khi cảm biến đã đầy đủ.

## Build và đóng gói

Từ thư mục source trên Windows có đầy đủ Rust MSVC ≥ 1.87, C++ Build Tools, CMake, Python 3.10+, .NET SDK 8+ và Inno Setup 6/7 (`ISCC.exe`):

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\scripts\BUILD_FROM_SOURCE.ps1
```

Nếu máy đã cài đúng bản DH 17.03 đang lưu, có thể đóng gói binary hiện hành bằng:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\scripts\BUILD_SETUP.ps1
```

Hoặc cập nhật nhanh từ mã nguồn vào bản đang cài bằng `UPDATE_DH1703.cmd`. File bộ cài đích: `%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe`.

## Tài liệu đầy đủ

| Tài liệu | Nội dung |
| --- | --- |
| [docs/guides/USER_GUIDE.md](docs/guides/USER_GUIDE.md) | Cài đặt, màn hình, theme, video, cảm biến, đa tài khoản & xử lý lỗi |
| [docs/guides/BUILD_GUIDE.md](docs/guides/BUILD_GUIDE.md) | Môi trường dev, `UPDATE_DH1703.cmd`, tạo EXE & kiểm chứng |
| [docs/architecture/ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md) | Kiến trúc phân tầng & ranh giới nguồn |
| [docs/project/CHANGELOG.md](docs/project/CHANGELOG.md) | Nhật ký phát triển |
| [docs/project/SECURITY.md](docs/project/SECURITY.md) | Bảo mật & quyền riêng tư |
| [docs/project/PROVENANCE.md](docs/project/PROVENANCE.md) | Nguồn gốc, giấy phép, rà soát tài nguyên |

## Bản quyền và quyền riêng tư

Dự án phái sinh GPL-3.0-or-later từ [Libre Panel](https://github.com/syntensa/libre-panel), commit `426db4f00877979ea2b6d8e1006ac276e45f093e`. Giữ [LICENSE](LICENSE), [NOTICE.md](NOTICE.md) và thông báo bên thứ ba. Các tên kỹ thuật cũ được giữ để tương thích, không đại diện cho thương hiệu giao diện DH. Không tự triển khai website/workflow upstream. Không đưa hồ sơ AI, cấu hình người dùng hay bản theme cá nhân HUY BAO lên repo. Kiểm tra quyền với hình ảnh/video và nghĩa vụ phân phối trước khi công khai.
