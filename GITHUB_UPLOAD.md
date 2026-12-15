# Đưa source DH 17.03 lên GitHub

Hướng dẫn cho CMD Windows; không cần upload ZIP lớn qua trình duyệt. Bạn đang tạo repository mới lưu source, không ghi đè dự án của người khác. Khuyến nghị chọn **Private** trước vì bản combined setup và quyền phân phối media/dependency chưa được nghiệm thu đầy đủ. Có thể đổi Public sau khi hoàn thành [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md).

## 1. Giải nén source

Lưu `DH_17.03_Source_GitHub_Complete.zip` vào Downloads. Chọn thư mục mới, không giải nén đè lên cây dự án đã chỉnh sửa:

```cmd
powershell -NoProfile -Command "$ErrorActionPreference='Stop'; $d=Join-Path $env:USERPROFILE 'Downloads'; $out=Join-Path $d 'DH_17.03_GitHub_Ready'; if(Test-Path -LiteralPath $out){throw 'Folder already exists. Choose a new destination; do not overwrite.'}; Expand-Archive -LiteralPath (Join-Path $d 'DH_17.03_Source_GitHub_Complete.zip') -DestinationPath $out"
```

```cmd
cd /d "%USERPROFILE%\Downloads\DH_17.03_GitHub_Ready\DH-17.03"
dir README.md
py -3 packaging\dh1703\VERIFY_SOURCE.py
```

Nếu thiếu `py`, dùng `python packaging\dh1703\VERIFY_SOURCE.py`. Chỉ tiếp tục nếu đang ở đúng root và verifier pass. Không tạo Git repo trong AppData, thư mục Downloads chung, thư mục build hoặc thư mục AI-Profiles.

## 2. Tạo repository rỗng

1. Đăng nhập https://github.com/new.
2. Owner: tài khoản GitHub của bạn. Repository name: `DH-17.03`.
3. Description gợi ý: `Windows hardware and AI quota monitor for USB displays, with custom themes and multi-account CLI profiles.`
4. Visibility: **Private** (khuyến nghị ban đầu).
5. Không thêm README, .gitignore, License từ giao diện tạo repo; archive đã có các file này và giấy phép phù hợp.
6. Create repository. Sao chép URL HTTPS trong Quick Setup, dạng `https://github.com/TEN_GITHUB/DH-17.03.git`.

## 3. Khởi tạo Git local

Kiểm tra Git đã cài:

```cmd
git --version
```

Nếu không có, tải Git for Windows từ https://git-scm.com/download/win và mở CMD mới. Không đăng nhập bằng mật khẩu/token trong lệnh. Từ root source:

```cmd
git init -b main
git config core.autocrlf false
git add .
git status --short
git diff --cached --stat
```

Review danh sách staged trước khi commit. `.gitattributes` giữ nguyên bytes của 71 file đã khóa hash; `core.autocrlf false` đặt **chỉ repo này**. Đừng đưa thêm config, auth, file build, installer, ZIP gốc hoặc theme riêng vào thư mục này. Nếu lệnh báo đường dẫn bị ignore hoặc thiếu source, xem `git check-ignore -v <file>` và xác minh trước khi thêm; không dùng `git add -f .`.

```cmd
git commit -m "Initial DH 17.03 source snapshot and documentation"
```

Nếu Git yêu cầu identity, dùng tên và email GitHub của bạn (có thể dùng noreply email do GitHub cung cấp), đặt local với `git config user.name "TEN_CUA_BAN"` và `git config user.email "EMAIL_CUA_BAN"`, sau đó chạy lại commit. Đây là metadata commit, không phải thông tin đăng nhập; không đưa token vào lệnh.

## 4. Push lên GitHub

Thay `TEN_GITHUB` bằng username/owner thực tế hoặc dán URL HTTPS vừa sao chép. Không chạy nguyên placeholder.

```cmd
git remote add origin https://github.com/TEN_GITHUB/DH-17.03.git
git remote -v
git push -u origin main
```

Xác thực GitHub qua trình duyệt/Git Credential Manager nếu được hỏi. Không chia sẻ mật khẩu/token. Nếu origin đã tồn tại, xem `git remote -v` và sửa bằng `git remote set-url origin URL_DUNG` chỉ sau khi xác nhận repo đích. Nếu remote không rỗng hoặc push bị từ chối, dừng và kiểm tra lịch sử; không `git push --force`.

## 5. Kiểm tra sau khi push

Mở trang repo: README tự hiển thị, chọn `Tiếng Việt` để đọc bản Việt. Kiểm tra `rust/`, `data/`, `sensorhost/`, `packaging/dh1703/`, LICENSE, NOTICE và docs. Xác minh `git status` sạch và `git log -1 --oneline`. Clone sang thư mục khác nếu cần rồi chạy verifier để kiểm tra checksum sau roundtrip Git. Repo có thể chứa tài liệu upstream được đánh dấu lưu trữ; không bật GitHub Pages/Actions gốc.

Gợi ý topics (Repo About): `windows`, `hardware-monitor`, `ai-quota`, `rust`, `usb-display`, `majesty`, `ffmpeg`.

## 6. Lưu bản phát hành EXE riêng

File `DH_17.03_Setup.exe` không commit vào source. Sau khi tạo thành công và nghiệm thu, tạo **Releases → Draft a new release**, chọn tag mới gắn đúng commit, ghi rõ bản development/prerelease nếu còn test pending, upload EXE và `.sha256`; kèm corresponding source/license theo điều kiện phân phối. Nếu là installer có theme HUY BAO cá nhân, giữ riêng, không đưa vào public release. Bản ZIP source lớn cũng không `git add`: giải nén nội dung như trên. GitHub giới hạn kích thước từng file; tham khảo nguồn chính thức bên dưới.

## 7. Cập nhật lần sau

Trong clone của mình, dùng branch mới để sửa, test và review diff, cập nhật docs/manifest thích hợp. Sau khi merge hoặc nếu làm trực tiếp trên main với quyền phù hợp:

```cmd
git status
git add .
git diff --cached --stat
git commit -m "Describe the verified change"
git push
```

Luôn kiểm tra repo đích và file staged; đừng đưa cấu hình tài khoản hoặc binary vào. Không ghi đè Git history để sửa bản cũ. Khi phát hành mới, dùng tag/version mới, không thay hash của artifact đã công bố.

## Tham khảo chính thức

- [Adding locally hosted code to GitHub](https://docs.github.com/en/migrations/importing-source-code/using-the-command-line-to-import-source-code/adding-locally-hosted-code-to-github?platform=windows)
- [About large files on GitHub](https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github)
- [Managing releases in a repository](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository)
