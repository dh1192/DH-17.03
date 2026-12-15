# Hướng dẫn sử dụng / User guide

[Trang chủ](README.vi.md) · [Cài đặt](INSTALL.md) · [Xử lý lỗi](TROUBLESHOOTING.md)

## 1. Màn hình MAJESTY và giao diện

| Mục | Chức năng |
| --- | --- |
| Start | Theme đang chạy, ảnh render, trạng thái panel, chỉnh sáng, xoay, pause/refresh |
| Design | Chỉnh theme, layer, background, widget và Live values |
| Look / Status / Player / Screen | Tùy chỉnh giao diện, trạng thái và các tính năng màn hình kế thừa |
| Settings | Panel, cảm biến, AI activity, khởi động và hệ thống |

Kết nối panel qua USB. Chọn MAJESTY 9.16 (1920 × 462) nếu thiết bị khớp. Nếu app nhận thêm Lian Li OLED, không tự chuyển sang model đó. Start → Themes → chọn `Chánh Huy Bảo - Duy Hải AI Monitor (MAJESTY 1920 × 462)` hoặc `DH 17.03 - Multi Accounts`. Tên theme có thể đã được người dùng đổi. `On the panel` cho biết theme đã được chọn/lưu, không bảo đảm cáp USB luôn ổn định.

**Hướng xoay** dưới preview ở Start: 0°, 90°, 180°, 270° theo vị trí lắp. Preview có thể vẫn đứng đúng chiều trong editor; xác nhận trên panel thật. Nếu ngược đầu, thử 180°. Lưu cấu hình và kiểm tra lại sau restart. Chọn độ sáng phù hợp, bắt đầu khoảng 60%; không dùng 100% như một cách sửa dữ liệu cảm biến.

## 2. CPU/GPU và cảm biến

Vào **Settings → Sensors → Advanced → How it is read → Sensor service**. Reading interval để Automatic lúc đầu. Kiểm tra Mode = sensor service, CPU sensors = reachable và trạng thái PawnIO nếu có. Không cần mở LibreHardwareMonitor riêng khi dùng service. Từng cảm biến phụ thuộc driver/hardware; thiếu dữ liệu phải hiển thị thiếu, không thay bằng số mẫu. Web server là phương án khác cho người tự chạy LibreHardwareMonitor; ưu tiên kết nối cục bộ, không mở ra LAN.

![Trích ảnh kiểm tra Sensor service từ máy phát triển](docs/dh1703/sensor-service.png)

Trong Design, bật **Live values**; khi tắt, preview có thể là dữ liệu minh họa. Sau khi cập nhật theme, bấm **To the panel**, so sánh với Start và panel theo cùng thời điểm. Sensor service đã được báo `reachable` trên máy phát triển; không coi mọi model phần cứng đã được xác nhận.

## 3. Chuẩn bị CLI AI

Cài từ tài liệu chính thức của nhà cung cấp, kiểm tra trong CMD:

```cmd
codex --version
claude --version
agy --version
```

Codex 0.174.0 đã được dùng trên máy phát triển. Claude Code cần ≥ 2.1.293 cho usage request; agy cần ≥ 1.5.28. Không cần cài lại nếu phiên bản/command đáp ứng. Đăng nhập qua CLI, không nhập token vào DH. Quota là quota subscription mà CLI trả về; có thể thay đổi theo gói và phiên bản CLI. API key không được dùng như một hồ sơ subscription.

### 3.1 Codex — 1 đến 4 hồ sơ

Mở CMD bình thường, tạo thư mục riêng và đăng nhập hồ sơ thứ nhất:

```cmd
set "CODEX_HOME=%LOCALAPPDATA%\DH1703\AI-Profiles\codex-01"
if not exist "%CODEX_HOME%" mkdir "%CODEX_HOME%"
codex login
codex login status
echo %CODEX_HOME%
```

Dùng đúng tài khoản trên trang đăng nhập. Thêm hồ sơ thứ hai bằng cách đổi `codex-01` thành `codex-02`, rồi chạy lại tất cả lệnh trong CMD; tương tự 03, 04. Không ghi đè thư mục đăng nhập của dự án đang dùng. Đóng CMD khi xong để biến môi trường chỉ tồn tại trong phiên đó. Không dùng `setx` làm mặc định toàn máy.

### 3.2 Claude Code — 1 đến 4 hồ sơ

Mở CMD mới:

```cmd
set "CLAUDE_CONFIG_DIR=%LOCALAPPDATA%\DH1703\AI-Profiles\claude-01"
if not exist "%CLAUDE_CONFIG_DIR%" mkdir "%CLAUDE_CONFIG_DIR%"
claude auth login
claude auth status
echo %CLAUDE_CONFIG_DIR%
```

Dùng hồ sơ Claude.ai đúng email. Lặp với `claude-02`, `claude-03`, `claude-04`. Đóng CMD sau khi hoàn tất. Không đăng công khai output auth status vì có thông tin tài khoản. Hồ sơ Console/API key hoặc danh tính/thư mục không khớp không được dùng cho quota subscription.

### 3.3 Đăng ký hồ sơ vào app

**Settings → Game mode and more → AI activity**: bật dịch vụ và các tùy chọn hỏi quota của Codex/Claude. Tìm **Tài khoản ChatGPT / Codex** hoặc **Tài khoản Claude Code**, nhập:

| Trường | Ví dụ minh họa (không phải thông tin đăng nhập thật) |
| --- | --- |
| Tên hiển thị (ID) | `codex-01` |
| Thư mục cấu hình CLI | đường dẫn tuyệt đối in từ `echo %CODEX_HOME%`, không nhập nguyên biến `%LOCALAPPDATA%` |
| Email đã đăng nhập | email đúng của phiên CLI đó (không phải password/token) |

Bấm **Thêm tài khoản**. ID dài 1–32 ký tự, chỉ chữ ASCII, số, `_`, `-`. Các ID, email và thư mục trong cùng nhà cung cấp phải khác nhau. Tối đa 4 hồ sơ mỗi nhà cung cấp; không hỗ trợ phân biệt workspace dùng chung email. Bật **Theo dõi đồng thời nhiều tài khoản**. Chọn/Sửa/Xóa hồ sơ để quản lý; xóa chỉ xóa khai báo trong app, không xóa thư mục đăng nhập hay tự đăng xuất CLI.

### 3.4 Google AI / Antigravity

```cmd
agy login --status
agy usage --json
```

Nếu phiên đã đăng nhập, không cần login lại. Nếu CLI báo chưa đăng nhập, dùng `agy login` theo hướng dẫn nhà cung cấp. Bật **Monitor Antigravity CLI quota** trong AI activity → Options. Phiên bản DH hiện theo dõi **một phiên CLI agy hiện hành**, không tự chuyển hoặc hỗ trợ nhiều hồ sơ Google. Nhóm Gemini và Claude/GPT trong agy là quota dùng chung do Google báo, không phải quota Codex hoặc Claude độc lập. Không đưa JSON quota đầy đủ hay email lên issue công khai khi không cần thiết.

### 3.5 Hiển thị đồng thời

Vào **Start → Themes → DH 17.03 - Multi Accounts**, chọn theme. Theme HUY BAO/Chánh Huy Bảo cũ thường chỉ lấy sensor của hồ sơ được chọn cho từng nhà cung cấp. Muốn giữ bố cục đó và có nhiều hồ sơ, dùng Design bổ sung widget từ sensor `agents` theo catalog hoặc tùy biến bản sao Multi Accounts; không dùng ID tự đoán. Settings cũng hiển thị bảng quota. Poll hồ sơ tuần tự, nên nhiều tài khoản có thể cập nhật chậm hơn một tài khoản. Dữ liệu hết tuổi hoặc không xác minh được phải hiển thị thiếu. Không coi `--` là 0%; chú ý thanh theme có thể hiển thị **đã dùng**, không phải **còn lại**.

## 4. Theme, ảnh và video nền

1. Export/sao lưu theme trước khi sửa. Design → chọn toàn bộ theme → Background → Picture or video → chọn hoặc import file.
2. Ảnh PNG/JPEG/WebP/GIF được hỗ trợ; video MP4/WebM/MOV/M4V/MKV cần FFmpeg và codec tương thích. GIF động/hiệu ứng cũng phụ thuộc chế độ motion.
3. Nếu nền mới không hiện, kiểm tra Layers cuối danh sách: theme cũ có thể có layer Image `background-media` che nền. Chọn và ẩn layer cũ trước khi xóa; không xóa các widget cảm biến.
4. Với video: Cover (lấp đầy, có thể cắt), Contain (giữ trọn khung), Stretch (kéo dãn); Playback speed 1 để chạy tốc độ gốc, Background FPS 5 để khởi đầu. 1 là khung tĩnh; mức cao chỉ thử khi USB ổn định.
5. **To the panel** để lưu. Vào **Settings → Panel → Motion on the panel → Full motion**. Kiểm tra Start và panel; Design vẫn là khung tĩnh trong bản này. Mục Full motion không phải Smooth motion của TURZX. Chuyển động thật chưa nghiệm thu; nếu đứng hình, xem [TROUBLESHOOTING.md](TROUBLESHOOTING.md).

## 5. Tự chạy nền và lưu theme

Autostart chạy khi người dùng đăng nhập Windows. Dùng lựa chọn của Setup hoặc Settings → Start and system; nếu cần CLI:

```cmd
"%LOCALAPPDATA%\Programs\DuyHaiAIMonitor\libre-panel.exe" autostart enable
```

Tắt bằng `autostart disable`. Không chọn chế độ elevated cho app/AI. Thoát từ khay hệ thống trước khi nâng cấp. Dịch vụ cảm biến được quản lý riêng, không cần mở app cảm biến thứ hai.

Export theme qua card theme (Start → Themes). Giữ video/ảnh cá nhân ngoài repo. Khi chia sẻ theme, kiểm tra quyền phân phối của mọi tài nguyên và không bao gồm cấu hình/tài khoản.

**English summary:** use separate CLI homes and matching emails for Codex/Claude profiles, enable simultaneous polling, select Multi Accounts, and use Full motion for physical video playback. Keep credential-bearing CLI homes private. The still preview is not proof of animated panel output.
