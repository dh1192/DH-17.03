# Roadmap — DH 17.03

Đây là kế hoạch đề xuất, không phải cam kết ngày phát hành. Ưu tiên độ ổn định và dữ liệu thật trước thêm chức năng. Xem [verification](docs/dh1703/VERIFICATION.md) và [release checklist](RELEASE_CHECKLIST.md).

## P0 — Hoàn tất nền tảng 0.1.0

- [ ] Tạo single installer từ source hợp nhất, lưu SHA-256 và build log.
- [ ] Kiểm thử cài mới/upgrade/uninstall trên Windows x64, sensor UAC và autostart, preserve theme.
- [ ] Nghiệm thu video 1920 × 462 trên MAJESTY: khung hình thay đổi liên tục, loop, Full motion, latency, tải CPU, USB disconnect, sleep/resume.
- [ ] Đo và xác định nguồn tiếng tít USB, chỉ sửa nguyên nhân được chứng minh.
- [ ] Nghiệm thu 2–4 hồ sơ mỗi provider trên tài khoản thật: đúng danh tính, đổi hồ sơ, stale/missing/reset, không lộ credential.
- [ ] Rà soát quyền asset, license/source tương ứng cho dependency và binary phát hành.

## P1 — Trải nghiệm người dùng

- [ ] Preview video chuyển động trong Design với throttle và pause hợp lý.
- [ ] Tối ưu bố cục chữ và độ tương phản trên màn hình 9.16 inch; thêm template đa tài khoản dễ đọc.
- [ ] Việt hóa/English nhất quán hơn, bao gồm thông báo lỗi; giữ tên kỹ thuật và bản quyền.
- [ ] Giám sát/điều chỉnh FPS thực tế, ghi lại nguyên nhân mất frame và reconnect.
- [ ] Hướng dẫn onboarding rõ ràng, cải tiến status/diagnostic cho sensor và AI.

## P2 — Mở rộng có điều kiện

- [ ] Nghiên cứu GPU video decode khi benchmark chứng minh lợi ích và không tăng tải truyền USB; fallback CPU.
- [ ] Nghiên cứu đa hồ sơ Antigravity chỉ khi CLI chính thức hỗ trợ isolation/identity.
- [ ] Workspace/tenant ID cho Codex/Claude nếu provider công bố cơ chế xác thực phù hợp.
- [ ] CI Windows riêng, reproducibility, SBOM, ký số và quy trình update an toàn. Không bật workflow upstream hay phát hành tự động trước khi thiết kế/kiểm tra quyền.
- [ ] Thêm model panel sau khi có thiết bị thật và kiểm thử driver, không suy diễn từ model tương tự.

## Quy tắc nghiệm thu

Mỗi thay đổi phải có issue/mô tả, test hoặc bằng chứng phần cứng, cập nhật CHANGELOG và tài liệu. Không dùng dữ liệu mock làm bằng chứng runtime. Không bỏ khóa hash để làm build pass, không thu thập credential, không biến mục kế hoạch thành tính năng đã hoàn thành.
