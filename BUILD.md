# Biên dịch và đóng gói / Build & packaging

[Trang chủ](README.vi.md) · [Release checklist](RELEASE_CHECKLIST.md)

## Hai cách tạo EXE

| Cách | Dùng khi | Giới hạn |
| --- | --- | --- |
| `BUILD_SETUP.ps1` | Lưu bản đã cài đang hoạt động | Không compile Rust; kiểm tra runtime data và render MP4, không chứng minh toàn bộ binary khớp source |
| `BUILD_FROM_SOURCE.ps1` | Tạo bộ cài từ snapshot mã nguồn | Cần toolchain đầy đủ; pipeline hợp nhất chưa được chạy xác minh trên Windows |

Không cần upload binary hoặc ZIP source vào lịch sử Git. Giữ bản cài private riêng; dùng GitHub Releases cho bản công khai đã nghiệm thu và đáp ứng điều kiện giấy phép.

## Công cụ phát triển (Windows x64)

- [Rust](https://rustup.rs/), host `x86_64-pc-windows-msvc`, tối thiểu 1.87 theo `rust/Cargo.toml`.
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) với Desktop development with C++, Windows SDK, CMake (MSVC); NASM tùy chọn theo bộ build thư viện JPEG.
- [Python](https://www.python.org/downloads/windows/) 3.10+, có `py` hoặc `python` trên PATH.
- [.NET SDK](https://dotnet.microsoft.com/download) 8+, hỗ trợ restore/build target .NET Framework của sensorhost (xem csproj/lock).
- [Inno Setup](https://jrsoftware.org/isinfo.php) 6/7, cài đầy đủ compiler `ISCC.exe`. [Git](https://git-scm.com/download/win) cho quản lý source.
- Internet đến các nguồn dependency đã pin; đủ dung lượng ổ đĩa. Không bỏ bước kiểm tra hash vì tải lỗi. Dùng CMD thường; chỉ setup service/PawnIO cần quyền nâng cao.

Kiểm tra công cụ:

```cmd
rustc -vV
cargo --version
cmake --version
py -3 --version
dotnet --info
where ISCC.exe
```

Nếu `py` không có, kiểm tra `python --version`. ISCC không nhất thiết nằm trên PATH; xác nhận trực tiếp đường dẫn cài. `winget list` báo Installed không chứng minh compiler còn tồn tại. Nếu `where /r C:\ ISCC.exe` không thấy, kiểm tra ổ cài khác hoặc repair/cài đầy đủ từ trang chính thức. Không tải ISCC rời từ nguồn không rõ.

## Kiểm tra source trước khi build

Từ thư mục repo chứa README:

```cmd
py -3 packaging\dh1703\VERIFY_SOURCE.py
```

Nếu không có py launcher: `python packaging\dh1703\VERIFY_SOURCE.py`. Công cụ mới xác minh 71 file trong manifest, phát hiện file có tên nhạy cảm thường gặp, và liệt kê giới hạn kích thước Git. Không phải kiểm toán bảo mật đầy đủ. Manifest `source-overlay-final.json` khóa bytes của source; `.gitattributes` bảo toàn LF/CRLF cho các file đó. Sau khi clone, chạy lại. Không tự tạo hash mới cho lỗi chưa rõ nguyên nhân.

## A. Đóng gói từ app đã cài

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_SETUP.ps1
```

Chỉ định compiler nếu auto-detection không tìm thấy (thay đường dẫn ví dụ bằng đường dẫn ISCC thực tế):

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_SETUP.ps1 -InnoCompiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

Script lấy mặc định từ `%LOCALAPPDATA%\Programs\DuyHaiAIMonitor`, xác minh các file runtime data theo manifest, tạo video fixture, thử render MP4 bằng CLI và EXE windowed, rồi dùng Inno Setup. Không cài hoặc dừng app đang chạy. `-AppDir` và `-OutputDir` cho phép chọn đường dẫn khác. `-SkipInstalledDataCheck` là tùy chọn có rủi ro; không dùng để vượt lỗi khi làm bản phát hành từ snapshot. Nếu local runtime đã sửa, ưu tiên build đúng source hoặc lưu riêng bản private có ghi chú sai khác.

Đóng gói theme riêng HUY BAO nếu thực sự muốn lưu bản cá nhân:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_SETUP.ps1 -IncludePersonalTheme
```

Script yêu cầu đúng một theme có tên `HUY BAO` ở `%APPDATA%\DuyHaiAIMonitor\themes`. Nếu không tìm thấy, export theme riêng hoặc bỏ tùy chọn này. Không ghép toàn bộ AppData hoặc hồ sơ CLI vào bộ cài; rà soát quyền đối với media, font và nội dung riêng trước khi chia sẻ.

## B. Build từ source

Thoát DH 17.03 và các tiến trình cũ khỏi tray. Từ root repo:

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -File packaging\dh1703\BUILD_FROM_SOURCE.ps1
```

Có thể truyền `-InnoCompiler "<đường dẫn ISCC thực tế>"`. Script kiểm tra manifest, Rust host, Python; test Rust và build Release theo Cargo.lock; build DLL native qua `BUILD_NATIVE_DLLS.ps1`; lấy LHM/PawnIO/FFmpeg theo script đã khóa; build C# với packages.lock.json; copy runtime data, tạo báo cáo license và chuyển cho BUILD_SETUP. Thư mục work: `%LOCALAPPDATA%\DH1703SourceBuild\...`; giai đoạn đóng gói: `%LOCALAPPDATA%\DH1703Release\...`.

Nếu sửa code: chạy các test liên quan, cập nhật release manifest có chủ đích sau review, lưu phiên bản mới, đối chiếu runtime manifest. Không bỏ qua mismatch. Các script/hằng số của upstream còn được dùng như thành phần build nhưng không chạy workflow release gốc.

### Test Rust thủ công

```cmd
cd rust
cargo test --locked -p lp-services -p libre-panel -p lp-theme -p lp-render
cargo build --locked --release -p libre-panel -p libre-panel-desktop --bins
cd ..
```

Cargo build riêng không đóng gói đủ DLL đồ họa/FFmpeg/sensorhost. Dùng pipeline B cho bộ cài đầy đủ. Chạy các test trong repo theo phạm vi thay đổi; không ghi lại golden fixture để làm cho lỗi tự pass.

## Output và tiêu chí

- `DH1703_SOURCE_BUILD_PASS` khi bước build từ source hoàn thành.
- `DH1703_SINGLE_INSTALLER_PASS` khi compiler tạo được file. Đây chưa phải clean install PASS.
- `%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe` và `.sha256` tương ứng.

```cmd
explorer "%USERPROFILE%\Downloads\DH_17.03_Release"
certutil -hashfile "%USERPROFILE%\Downloads\DH_17.03_Release\DH_17.03_Setup.exe" SHA256
```

Cài thử trên máy/VM sạch phù hợp, kiểm tra UAC, autostart, uninstall, native sensors, video chuyển động thật và nhiều tài khoản. Không phát hành file bị lỗi/chưa kiểm thử với nhãn stable. Xem [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md).

**English summary:** route A archives verified local binaries; route B builds source plus runtime dependencies. Both require a working ISCC compiler and finish with a setup EXE and SHA-256. Do not claim reproducibility or clean-install support until the gates have actually passed.
