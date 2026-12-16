# Changelog — DH 17.03

Các mốc dưới đây được tổng hợp theo chuỗi bản vá đã đóng gói; không phải Git history upstream. Lịch sử gốc giữ tại [CHANGELOG.upstream.md](CHANGELOG.upstream.md). Không đổi số phiên bản trong Cargo/Inno chỉ vì bổ sung tài liệu.

## 0.1.0 — development snapshot, 2026-12-15

### Documentation & repository preparation

- README English/Vietnamese; hướng dẫn cài, sử dụng, build, chẩn đoán, GitHub và release checklist.
- Kiểm tra manifest 71 file, bảo toàn line ending các path đã khóa hash, bổ sung quy tắc không commit credential và file build.
- Đưa mẫu issue dẫn về upstream vào kho tham chiếu; mẫu issue riêng không gửi dữ liệu sang dự án khác.
- Không thay đổi mã chạy, lockfile, binary version hay mặc định runtime trong đợt tài liệu này. Không tạo GitHub Actions chạy tự động.

### Video Fix (2026-12-15)

- Nối đường dẫn MP4 qua FFmpeg, sửa nhận dạng media và bổ sung kiểm tra render CLI/windowed trong quy trình đóng gói.
- Build mới, xác minh runtime data/hash EXE khi cập nhật. Máy phát triển đã báo preview video có hình thay vì lỗi format. Chuyển động video liên tục trên MAJESTY chưa được nghiệm thu; Design chỉ khung tĩnh.
- Tạo script Inno single installer từ local binary hoặc source. Lần chạy đóng gói được báo còn vướng thiếu ISCC.exe; chưa có gate setup thành công được xác nhận.

### Video & Branding (2026-12-15 local time)

- Background nhận video, Fit, Speed và FPS; thương hiệu DH 17.03 trên giao diện.
- Giữ kỹ thuật/attribution tương thích. GPU acceleration chưa triển khai.

### Native Sensor Update (2026-12-15 local time)

- Tích hợp sensorhost C# và LibreHardwareMonitorLib; service chạy nền với tùy chọn PawnIO. Đồng bộ live snapshot, không lấp dữ liệu thiếu bằng demo khi Live values bật.
- Đã quan sát sensor service reachable và dữ liệu CPU/GPU trong UI ở máy phát triển; chưa chứng nhận mọi cảm biến/hardware.

### DH 17.03 Update (2026-12-14/15)

- Thương hiệu DH 17.03, bộ chọn 0/90/180/270 độ, UI quản lý hồ sơ và theme Multi Accounts.
- Tối đa 4 Codex + 4 Claude, một agy hiện hành; không hỗ trợ đa tài khoản agy hoặc phân biệt workspace chung email.

### Personal Edition + native runtime (2026-12-14)

- Duy Hải AI Monitor v0.1, theme MAJESTY 1920 × 462, giữ bản 1920 × 480.
- Native DLL render, portable package, cài per-user và autostart. Sửa lỗi PowerShell manifest/Registry giá trị không tồn tại.
- Đã báo `RUNTIME_RENDER_GATE_PASS` cho ba theme; đã quan sát app chạy sau install fix. Tiếng USB beep chưa được xác nhận đã hết.

### AI platform stages (2026-12-14)

- Stage 1: hạn chế lộ cấu hình/hook token, quyền CLI và xử lý hook; build gate đã báo pass.
- Stage 2A: vô hiệu updater upstream, xử lý quota hết hiệu lực; 25 service tests pass.
- Stage 2B1: profile Codex riêng và kiểm tra danh tính; 30 tests pass.
- Stage 2B2A: profile Claude riêng; 34 tests pass.
- Stage 2B2B: quota nhiều hồ sơ và sensor riêng; 39 tests pass.
- Stage 3A: Antigravity CLI quota, phân nhóm Gemini/Claude-GPT; 45 tests pass. CLI `agy usage --json` đã trả dữ liệu thật ở máy phát triển.

### Base

Libre Panel v0.9.9, commit `426db4f00877979ea2b6d8e1006ac276e45f093e`. Xem [PROVENANCE.md](PROVENANCE.md) và [verification](docs/dh1703/VERIFICATION.md) để phân biệt evidence đã có với chức năng mới chỉ ở mức source.
