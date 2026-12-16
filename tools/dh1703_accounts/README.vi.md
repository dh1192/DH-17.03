# DH 17.03 – AI Account Manager v2.0 (AGY multi-account preview)

Giới hạn: 4 Codex, 4 Claude và 5 Google AI/Antigravity **tổng cộng** (13 hồ sơ). Giữ lại công cụ v1 để thêm Codex/Claude; menu 3 có thêm chế độ 5 Google.

## Quan trọng: cách ly đúng tài khoản

Tài liệu Google cho biết AGY dùng keyring hệ điều hành (Windows Credential Manager) và hỗ trợ `agy login`, `agy login --status`, `agy usage --json`. Chưa có tham số hồ sơ OAuth độc lập được công bố cho lệnh usage. Không dùng `agy logout` hay sao chép token trên Windows user chính. Không đặt `HOME` giả để coi đó là cách ly keyring.

Mỗi hồ sơ Google phải chạy trong **một Windows user tiêu chuẩn khác nhau**. Có thể dùng Windows user hiện tại cho một slot; bốn slot còn lại cần bốn Windows user riêng. Hãy sử dụng các tài khoản Google mà bạn được phép truy cập; mục đích của tool chỉ là theo dõi quota, không tự chuyển tài khoản để gửi prompt hoặc né giới hạn của dịch vụ. Tool không xác minh được email Google từ CLI; tên là do người dùng xác nhận. Không đổi phiên Google trong lúc worker đang chạy. Nếu đổi tài khoản, dừng worker và cấp mã ghép cặp lại; đặt đúng tên slot. Hai Windows user vẫn có thể vô tình đăng nhập cùng email, nên người dùng phải đối chiếu thủ công.

## 1. Chuẩn bị

- Windows 10/11 x64, Python 3.10+ và Antigravity CLI 1.5.28+ trên mỗi Windows user muốn dùng. Cài CLI chính thức, mở CMD mới, kiểm tra `agy --version`.
- Tạo các Windows user cục bộ tiêu chuẩn trong Settings > Accounts > Family & other users > Add someone else to this PC > I don't have this person's sign-in information > Add a user without a Microsoft account. Tùy phiên bản Windows, nhãn có thể khác. Không cần quyền Administrator khi chạy manager/worker. Không cung cấp mật khẩu Windows cho tool.
- Có thể giải nén gói phần tool vào `C:\Users\Public\Documents\DH_AI_Accounts_v2` để các Windows user mở được launcher. Chỉ chia sẻ **file chương trình**, không chép `worker.json`, `registry.json`, `receipt-*.json`, hoặc thư mục AI-Profiles vào Public/GitHub. Thư mục mã dùng chung cần được bảo vệ khỏi sửa bởi người không tin cậy; tốt nhất mỗi user dùng bản ZIP gốc của mình. Nếu tạo thư mục dùng chung bằng tài khoản quản trị, chỉ cấp quyền đọc/chạy cho user khác. Không chạy mã trong thư mục dùng chung có thể bị người không tin cậy sửa.

## 2. Thêm 5 slot

1. Mở DH 17.03 dưới Windows user chính. Nhấp `DH_ACCOUNTS.cmd` > `3` > `1` để chạy quota relay. Giữ cửa sổ relay mở. Cổng chỉ lắng nghe `127.0.0.1:17653` trên máy này. Nếu relay không chạy, không gửi dữ liệu cho máy khác.
2. Chọn `2` để tạo một slot, đặt ID chữ không dấu/số/`-`/`_` dài 1–32 ký tự, ví dụ Google-Ultra-01. Tool hiển thị slot (1–5) và mã ghép cặp ngẫu nhiên 32 ký tự. Đây **không phải** token Google; giữ bí mật và nhập một lần dưới đúng Windows user. Tạo các slot tiếp theo nếu muốn (tối đa 5).
3. Ở Windows user tương ứng, mở `DH_ACCOUNTS.cmd worker`. Nhập slot và mã ghép cặp. Nếu chưa đăng nhập, công cụ mở `agy login`. Kiểm tra email thật trong trang đăng nhập hoặc AGY CLI và xác nhận rằng đúng với tên slot. `DH_AGY_PAIR_PASS` chỉ xuất hiện khi có quota thật và relay đã xác nhận nhận mẫu. Nếu đã đăng nhập, công cụ không tự đăng xuất. Worker cập nhật khoảng 180 giây một lần.
4. Để thêm các tài khoản khác, dùng Start > biểu tượng tài khoản > Switch user (hoặc Win+L rồi chọn user khác). Không Sign out, không đóng cửa sổ worker. Windows user riêng cần có AGY và Python riêng/khả dụng. Có thể chạy worker cho một slot ngay dưới user chính.
5. Quay lại Windows user chính, menu `3` > `3` xem bảng quota. Cần đủ 5 slot `current` với đúng 5 tài khoản đã tự đối chiếu. Khi relay hoặc worker dừng, dữ liệu tự mất hiệu lực; `--` không phải 0%.

Menu 4 của Google: cấp mã mới và hủy ghép cặp cũ. Chạy `DH_ACCOUNTS.cmd repair` bên user tương ứng để ghép lại. Menu 5: xóa slot, không xóa credentials hay đăng xuất Google. Menu 7: chế độ một tài khoản cũ. Mỗi lần mở lại worker, xác nhận đúng tài khoản.

Sau khi reboot: mở relay trên Windows user chính, đăng nhập các Windows user cần dùng, mở worker và xác nhận tài khoản. Bản này chưa tự tạo Windows user, không tự đăng nhập Windows, chưa tạo task/service hay chạy ẩn lúc startup. Không cần giữ các cửa sổ app AI, chỉ cần phiên Windows và worker hoạt động. Windows có thể tạm dừng hoặc ngắt phiên khi sleep/logoff.

## 3. Nâng cấp ứng dụng DH 17.03 để hiển thị 5 Google

Tool xem quota ngay trên CMD mà không cần build. Để hiện trong **Settings và màn hình MAJESTY**, cần áp dụng app update. EXE cũ không nhận các sensor mới. Dữ liệu cũ, theme HUY BAO, hướng xoay, PawnIO, sensorhost, FFmpeg và thiết lập tự khởi động không bị ghi đè.

Yêu cầu source DH 17.03 GitHub Complete tại snapshot trước AGY multi (71 file manifest), Rust MSVC x64 và các dependency đã build trước, app Video Fix cài tại `%LOCALAPPDATA%\Programs\DuyHaiAIMonitor`. Nếu đã xóa source, clone repository của mình với `git -c core.autocrlf=false clone https://github.com/dh1192/DH-17.03.git "%USERPROFILE%\Downloads\DH_17.03_GitHub_Ready\DH-17.03"` (xác thực nếu Private). Chỉ clone nếu thư mục chưa tồn tại. Nếu repo đã có thay đổi khác, script sẽ dừng tại checksum thay vì ghi đè.

Thoát DH từ khay hệ thống. Chạy CMD thường, thay đường dẫn nếu giải nén chỗ khác:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File "%USERPROFILE%\Downloads\DH_AI_Accounts_v2\app-update\UPDATE_AGY_APP.ps1"
```

Script tự xác minh 71 file nền, áp dụng overlay mã nguồn vào local repo, build Rust trong target mới, chạy test, kiểm tra render theme mới, sao lưu và thay binary/assets riêng. Không có quyền admin, không cài driver, không chạy `git push`. Nếu build không thành công, source overlay vẫn còn để sửa/retry, ứng dụng cũ không bị thay thế trước khi các kiểm tra build/preview đạt. Tùy chỉnh `-SourceRoot` nếu source ở vị trí khác. Sau khi `DH_AGY_APP_UPDATE_PASS`, mở app, menu Settings > Game mode and more > AI activity > Options > **Google AI: theo dõi 5 hồ sơ**. Bật AI activity và nút này. Hoặc manager menu Google 6. Giữ nút Antigravity một phiên cũ nếu theme HUY BAO cần nó; có thể tắt để tránh gọi dư khi dùng theme mới. Theme mới: Start > Themes > **DH 17.03 - All Accounts 13**. Settings hiển thị từng nhóm Gemini, Claude/GPT và Claude riêng (nếu có), thời gian reset. Theme 13 chỉ hiển thị Gemini và Claude/GPT 5h/7d để dễ đọc, không hiển thị reset trực tiếp; các trường reset có thể dùng trong Design. Theme cũ không tự mở rộng layout.

Để lưu source lên GitHub sau khi test Windows: chạy `py -3 packaging\dh1703\VERIFY_SOURCE.py`, kiểm tra `git status`, `git diff` và nội dung thay đổi, sau đó commit/push. Manifest mới kiểm tra toàn bộ các file đã khóa. Không commit state dưới AppData; nó nằm ngoài repo. Không phát hành EXE cập nhật cho tới khi đã test 5 phiên thật, sensor, video và MAJESTY.

## 4. Bảo mật và hạn chế

- Kết quả quota chuẩn hóa gồm phần trăm đã dùng và mốc reset; không lưu JSON CLI thô, mật khẩu hoặc OAuth token. Không gọi prompt/model. HMAC-SHA256 xác thực các mẫu giữa worker và relay với khóa riêng từng slot; khóa lưu trong profile Windows của hai đầu, không truyền trực tiếp qua HTTP. Chỉ loopback. Không có cơ chế xác minh email từ Google; ghép slot ràng buộc SID của Windows user do worker báo, không phải chứng minh danh tính Google hay bảo vệ khỏi một worker cục bộ đã bị sửa có chủ đích.
- State chính: `%LOCALAPPDATA%\DH1703\AGYMulti\registry.json`, `receipt-*.json`, `public.json`; mỗi worker có `worker.json` riêng. Giữ thư mục riêng trong profile Windows, không dùng folder đồng bộ hoặc Public. Không chạy mã từ user không tin cậy. `public.json` chỉ chứa slot, alias, quota, thời điểm và trạng thái; không chứa SID hoặc pairing key. App từ chối đọc dữ liệu stale/relay chết, không thay giá trị trống bằng 0. Worker refresh mỗi 180 giây; mẫu hết hạn sau 300 giây hoặc reset; app kiểm tra heartbeat 20 giây.
- Chưa nghiệm thu Windows, AGY trong các phiên Fast User Switching thật, đồng thời 5 tài khoản, hay MAJESTY. Các test Python dùng fixture JSON/loopback, không truy cập Google. Rust test và build phải chạy trên Windows. Google có thể thay đổi giao diện CLI, chính sách và tính khả dụng của quota.

Tài liệu chính thức: https://antigravity.google/docs/install/?tab=cli và https://antigravity.google/docs/cli/reference/?app=antigravity.
