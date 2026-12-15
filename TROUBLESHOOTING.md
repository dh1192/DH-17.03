# Xử lý sự cố / Troubleshooting

[Trang chủ](README.vi.md) · [Hướng dẫn sử dụng](USER_GUIDE.md) · [Build](BUILD.md)

Dùng CMD thông thường. Đóng app từ khay hệ thống nếu cần cập nhật; không dừng tiến trình/driver khác không liên quan. Trước khi gửi log, che email, địa chỉ thư mục cá nhân, token URL của editor, thông tin đăng nhập và định danh máy. Không đăng toàn bộ config, auth.json, credentials.json hoặc thư mục AppData lên issue.

## Bảng chẩn đoán nhanh

| Hiện tượng | Kiểm tra đầu tiên |
| --- | --- |
| Không tìm thấy panel | `devices`, cáp/cổng USB, model đúng và phần mềm điều khiển trùng |
| Preview trống; FreeType lỗi | DLL render có cạnh EXE; đường dẫn dữ liệu đúng |
| Design có số nhưng Start thiếu | Live values, Sensor service, tình trạng nguồn đọc |
| Đã đổi nền nhưng nền cũ còn | Layer `background-media` có che ảnh/video không |
| MP4 lỗi hoặc màn hình đen | FFmpeg, EXE đúng build, asset hợp lệ |
| MP4 đứng hình | Full motion, FPS tổng và FPS nền, chuyển động thật trên panel |
| Không có quota | CLI login/version, hồ sơ/email/thư mục đúng, tùy chọn poll |
| ISCC.exe NOT FOUND | Cài compiler đầy đủ; dùng `-InnoCompiler` |
| Manifest hoặc patch mismatch | Kiểm tra source chuẩn, LF/CRLF, không ghi đè sửa đổi cá nhân |
| Có tiếng tít tít | Kiểm tra USB re-enumeration, app xung đột, không tắt âm báo để che lỗi |

## 1. Màn hình USB không nhận hoặc tiếng tít tít

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" devices
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" doctor
```

Nếu MAJESTY 9.16 với VID/PID 33C3:7792 xuất hiện, cổng COM có thể khác lần trước; không cố định COM3. Không chọn Lian Li HydroShift II OLED nếu mục tiêu là MAJESTY. Kiểm tra cáp, cổng USB trực tiếp phù hợp, trạng thái thiết bị và thoát phần mềm vendor đang nắm panel. Không thay firmware, reset toàn bộ USB hoặc gỡ driver nếu chưa xác định nguyên nhân.

Công cụ read-only đi kèm bộ cài mới lấy trạng thái PnP trong 60 giây và log sự kiện liên quan:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\CHECK_USB.ps1" -Seconds 60
```

Nếu bản cài cũ chưa có script, chạy `packaging\dh1703\CHECK_USB.ps1` từ source. Xem `STATE_TRANSITIONS`, `QUERY_ERRORS`, thời điểm tiếng kêu. Mất/nhận lại khi dây vẫn cắm gợi ý USB reset; không có transition không loại trừ reset ngắn hoặc âm phát từ phần cứng. Duy trì keepalive không phải bằng chứng đã hết tiếng kêu. Ghi nhận khi idle, khi Full motion và khi sleep/resume. Không tắt âm thanh Windows để che vấn đề.

## 2. Preview trống, FreeType / đường dẫn sai

`FreeType: LoadLibraryExW failed` là lỗi nạp thư viện, không phải lỗi format theme. Cần có `freetype.dll`, `jpeg62.dll`, `libwebp.dll`, `libwebpdemux.dll`, `libwebpmux.dll` đúng kiến trúc trong app. Build Rust riêng chưa đủ. Dùng bộ cài đầy đủ hoặc quy trình build native trong [BUILD.md](BUILD.md); không chép DLL từ website lạ.

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" preview libre-default -o "%TEMP%\DH-default.png"
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" preview duyhai-majesty-1920x462 -o "%TEMP%\DH-majesty.png"
```

Nếu đang chạy từ source, kiểm tra `LIBRE_PANEL_DATA` phải là đường dẫn tuyệt đối tới `data` chứa themes/fonts; không nối `cd ... && set ...%CD%` trong một dòng CMD (biến có thể được expand trước). Khi chạy app cài đặt nên dùng CMD mới không có biến môi trường thử nghiệm. Không tự sửa cấu hình đang dùng để render mẫu; `preview` là mẫu, không chứng minh frame thật đã truyền qua USB.

## 3. CPU/GPU thiếu nhiệt độ, công suất hoặc clock

**Settings → Sensors → Advanced → Sensor service**, kiểm tra reachable. Không suy ra số thật từ preview demo. Chọn Live values khi kiểm tra Design, bấm To the panel, so sánh Start.

```cmd
sc query LibrePanelSensors
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" sensors --check-service
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" sensors | findstr /B /L /C:"cpu." /C:"gpu."
```

Nếu service chưa cài, kiểm tra gói sensorhost và dùng script đi kèm (sẽ yêu cầu UAC nếu cần):

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\ENABLE_SENSORS.ps1"
```

Bản cũ có thể không chứa helper; chạy lại bộ cài hoặc liên hệ maintainer thay vì copy một EXE vào Program Files. Không chạy cả app elevated. Nếu nguồn vẫn không reachable, kiểm tra Windows service, phiên bản PawnIO, lỗi UAC và xung đột app standalone. Không dùng `-EnablePawnIO` nếu chưa xác định cần driver và đã kiểm tra chữ ký/phiên bản. Một số cảm biến GPU/CPU có thể không được phần cứng cung cấp. Web server mode chỉ dùng khi tự chạy LHM server; ưu tiên loopback.

## 4. Nền MP4 lỗi, đen, hoặc đứng hình

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\tools\ffmpeg.exe" -version
```

FFmpeg chạy thành công không bảo đảm đúng EXE renderer. Kiểm tra đang chạy từ thư mục cài, xem ngày/hash file và log build. Nếu theme cũ có layer `background-media`, thử ẩn layer đó, chọn lại file. Dùng một MP4 H.264 ngắn, không DRM, từ file local làm kiểm thử trước. Với lỗi nền đen, kiểm tra file thực sự có khung hình giải mã được; có thể tạo bản thử H.264 yuv420p từ video của mình bằng FFmpeg, giữ nguyên file gốc:

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\tools\ffmpeg.exe" -i "input.mp4" -an -c:v libx264 -pix_fmt yuv420p -vf "scale=1920:462:force_original_aspect_ratio=decrease,pad=1920:462:(ow-iw)/2:(oh-ih)/2,fps=5" "test-dh1703.mp4"
```

Chọn Cover, Speed 1, Background FPS 5, To the panel. Trong Settings → Panel → Motion on the panel chọn **Full motion**. Bản cài cũ có thể còn fps=1/calm vì giữ config; kiểm tra tùy chọn tốc độ gửi panel, đừng tăng quá mức. Design chỉ xem một khung tĩnh; kiểm tra thời gian và các khung video thật ở Start/panel. Nếu vẫn đứng, thử video hai cảnh màu khác nhau và ghi nhận sau vài chu kỳ, đo tải CPU và theo dõi USB. Chưa nghiệm thu playback liên tục; không hứa Full motion sẽ chữa mọi lỗi. Quay về ảnh tĩnh hoặc FPS thấp nếu kết nối mất ổn định.

## 5. Quota AI trống hoặc sai tài khoản

- Chạy `codex login status`, `claude auth status` trong CMD có biến HOME/config đúng hồ sơ; đăng nhập lại CLI khi cần.
- `agy login --status` và `agy usage --json` (yêu cầu phiên bản hỗ trợ). Mã thoát khác 0 cần đọc thông báo thực, không mặc định là chưa login. Đừng công khai JSON có dữ liệu riêng.
- Kiểm tra AI activity bật, toggle Usage tương ứng bật và hồ sơ có ID, thư mục tuyệt đối, email đúng. Bật multi-profile và dùng theme Multi Accounts nếu muốn nhiều hàng.
- Profile bị mismatch phải trả trạng thái lỗi/thiếu, không ghép quota từ hồ sơ khác. Các hồ sơ được lấy tuần tự, một vòng có thể lâu hơn một tài khoản. Quota đã dùng và còn lại là hai cách trình bày khác nhau; `--` không đồng nghĩa 0.
- Không đọc/sửa file token thủ công, không tạo request model để ép lấy quota. CLI hoặc dịch vụ có thể thay đổi định dạng và giới hạn; cần review adapter trước khi kết luận lỗi renderer.

## 6. Lỗi cập nhật/build/installer

| Thông báo | Cách xử lý |
| --- | --- |
| `ISCC.exe NOT FOUND` | `where /r C:\ ISCC.exe`, kiểm tra ổ khác, cài/repair Inno đầy đủ; truyền đường dẫn đúng vào `-InnoCompiler` |
| `Snapshot source changed` | Chạy VERIFY_SOURCE.py; dùng archive nguyên bản; không bỏ qua hash |
| `Installed data differs ...` | App local khác snapshot; ưu tiên build source đúng hoặc backup private có ghi nhận sai khác |
| `PATCH CHECK FAILED` | Dừng, kiểm tra commit/line ending/thay đổi local; dùng source hợp nhất thay vì apply lại các patch cũ |
| `Missing file` / `LoadLibraryExW` | Kiểm tra thư mục build, DLL, dependency pin; không tải binary tùy tiện |
| App still running | Thoát tray, kiểm tra Task Manager; lưu theme trước |
| `PERSONAL_THEME ... found 0/2` | Chọn đúng một theme HUY BAO hoặc bỏ -IncludePersonalTheme |
| Script không tìm thấy | Mở đúng thư mục source có packaging/dh1703, giải nén ZIP trước |

## 7. Báo lỗi có thể tái hiện

Ghi phiên bản source/tag, Windows, model panel, các bước, expected/actual, ảnh đã che thông tin riêng, đoạn log cuối, hash artifact nếu liên quan. Không gửi bí mật, key, URL editor mang token, serial hoặc dữ liệu auth. Vấn đề bảo mật dùng kênh riêng theo [SECURITY.md](SECURITY.md).
