# Notices and credits

**turing-smart-screen-python** — Copyright (C) 2021 Matthieu Houdebine and
contributors, GPL-3.0-or-later. <https://github.com/mathoudebine/turing-smart-screen-python>.
The Turing/TURZX protocol knowledge (command packet format, DES key, command
ids, USB ids, panel resolutions) comes from this project. The serial drivers
follow its protocol implementations (`library/lcd/lcd_comm_rev_*.py`,
`lcd_comm_weact_*.py`): command
numbers and layouts, the bitmap formats and the commands it never needs.
Libre Panel's implementation is its own code, released under the same license.

**SPUR II** — the private project that verified the V1.x USB protocol on a 9.2"
panel, found the zero-length-packet fix, the RGBA requirement, the 480×1920
resolution and the video-mode init, and whose report after a game is the
`round-report` theme. Its light layers (`data/assets/light3d/`: fan
rotors, rendered once in Blender, without colour) are its author's work, given to
Libre Panel under GPL-3.0-or-later.

**Meteocons** — Copyright (c) 2020-present Bas Milius, MIT.
<https://github.com/basmilius/meteocons>, <https://meteocons.com/>. The outlines of the
weather symbols' cloud, the cloud behind it, the bolt and the moon's crescents are its
"fill" icons' paths, and the sun, its rays and the drops keep its measures
(`render/weather_art.py`); the frosted glass, the light through the clouds and the motion are
Libre Panel's. Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal in the
Software without restriction, including without limitation the rights to use, copy, modify,
merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions: The
above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR
THE USE OR OTHER DEALINGS IN THE SOFTWARE.

**jonsbo-zc360-linux-driver** — Copyright (c) 2026 Lucille Hon and the earlier
work it builds on, MIT. <https://github.com/RimuruNava/jonsbo-zc360-linux-driver>.
The JONSBO ZC-360 protocol (the command and frame packets, their DES key, the
commands, the first frame's commit, the order the screens are written in and why)
comes from its notes, made from USB captures and the vendor's Windows
application. Libre Panel's driver (`devices/jonsbo_zc360.py`) is its own code.

**jonsbo-tf3-linux-driver** — purplebrain23, MIT.
<https://github.com/purplebrain23/jonsbo-tf3-linux-driver>. That the pump's screen of the
JONSBO TF3-360SC is a TURZX USB panel (`1cbe:0035`), and that its fans carry the ZC-360's
screens, comes from its notes.

**InfoPanel** — habibrehmansg/infopanel and its contributors, GPL-3.0.
<https://github.com/habibrehmansg/infopanel>. The protocols of the JONSBO DS916 (its
handshake and the JPEG pictures) and DS339 (the MS9132 chip's start, its EDID, the mode
numbers, the frame header and when its output is turned on) come from its JONSBO drivers,
made from the vendor's application and USB captures; so do those of the Hongtai / Jungle
Leopard screens (JL-PROTOCOL.md: the command frame, the picture's envelope, the keep-alive) and
of Lian Li's TURZX-like screens (from the MIT-licensed lian-li-linux driver: the JPEG layer,
the cleared PNG layer, the picture queue), and of Thermalright's Trofeo Vision as far as its
notes from the vendor's application go (the bars' 462 rows, the 4:2:0 JPEG and its size, the
packet count), of BeadaPanel's (the Status-Link and Panel-Link messages, the start and end
tags by the panel's version, the reset before a stream) and of Thermaltake's 6" LCD (from TT RGB
Plus's packets: the framed text commands, their checksum, the picture's pieces). Libre Panel's
drivers (`devices/jonsbo_ds916.py`, `devices/ms9132.py`, `devices/hongtai.py`,
`devices/lianli_usb.py`, `devices/thermalright.py`, `devices/beadapanel.py`,
`devices/thermaltake.py`) are its own code.

**xfz1986 USB display drivers** — chuanjinpang, GPL-2.0.
<https://github.com/chuanjinpang/win10_idd_xfz1986_usb_graphic_driver_display>. The udisp
protocol of the USB displays that Waveshare's udisp card image makes of its USB monitors (the
product string's fields, the frame header, a picture as one bulk transfer, the pixel formats)
comes from its Linux driver and ESP32 firmware. Libre Panel's driver (`devices/udisp.py`) is its
own code.

**turing-smart-screen** (.NET) — Copyright (c) 2021 machi_pon, MIT.
<https://github.com/usausa/turing-smart-screen>. The protocol of Thermalright's Trofeo Vision
screens (the question and its answer, the picture's header and packets, the turn for each
variant, how often a picture goes) comes from its `LcdDriver.TrofeoVision` and
`LcdDriver.TrofeoVisionLy`. Libre Panel's driver (`devices/thermalright.py`) is its own code.

**BeadaPanel's own sources** — NXElec's beadapanelDaemon, panelLink and BeadaTools (GPL-3.0,
<https://github.com/NXElec>) and JT365's beada Linux driver (GPL-2.0-or-later,
<https://github.com/JT365/beada>). The BeadaPanel protocol (the Status-Link and Panel-Link
messages and their checksum, the panel's information, the model codes, the stream's format,
the backlight's range) comes from them. Libre Panel's driver (`devices/beadapanel.py`) is its
own code.

**liquidctl** — Copyright Tom Frey, Jonas Malaco, Shady Nawara and contributors,
GPL-3.0-or-later. <https://github.com/liquidctl/liquidctl>. The protocol of the NZXT Krakens'
LCD (the screen's reports, the brightness and the turn, the picture memory's buckets, the
picture's header, the Kraken 2023's firmware 2) comes from its `kraken3.py`. **krakenlcd** —
ossini, GPL-3.0-or-later. <https://github.com/ossini/krakenlcd>. Its notes, made on a Kraken
Z53, add the header's own transfer, the two buckets in turn and the hidraw node. Libre Panel's
driver (`devices/nzxt_kraken.py`) is its own code.

**wsmonitor** — Derik-for-real24 (<https://github.com/Derik-for-real24>). The protocol of
Waveshare's USB monitors (the frame's head and its CRC, the map of values as Qt writes it, the
commands and their answers, the keys the vendor's themes use, the placeholder ids `1234:5678`
and the usbtouchscreen driver that takes them on Linux) comes from its `docs/PROTOCOL.md`, made
from the display's own program and the vendor's Windows application and shared in #21. Libre
Panel's driver (`devices/waveshare.py`, `services/waveshare.py`) is its own code.

**LibreHardwareMonitor** (MPL-2.0) — the sensor source for the GPU,
temperatures, power and fans on Windows. The Windows downloads carry its
library and read it inside Libre Panel (see "Windows downloads" below); a
LibreHardwareMonitor that you run yourself can still be read through its web
server. <https://github.com/LibreHardwareMonitor/LibreHardwareMonitor>.

**Barlow** (Jeremy Tribby), **JetBrains Mono** (JetBrains) and **Liberation
Sans** (Red Hat, Google) — bundled fonts under the SIL Open Font License 1.1,
see `data/fonts/`. The app shows its own text in them too.

**Preact** (MIT, Copyright (c) 2015-present Jason Miller) and **htm** (Apache-2.0,
Copyright 2018 Google Inc.) — the app's front-end is built with them. The files
are those npm publishes, unchanged but for one import in Preact's hooks; their
versions, addresses and SHA-256 are in `data/editor/app/vendor/SOURCES.txt`,
their licence texts beside them.

**librehardwaremonitor-api** (Sab44, MIT) — the real LibreHardwareMonitor
output in `tests/data/` comes from its test fixtures.

**Open-Meteo** — weather data from <https://open-meteo.com>, CC BY 4.0.

**NASA's Blue Marble and Black Marble** — the maps of the earth's globe
(`data/assets/earth/`, made by `tools/earth_maps.py`): the land and the sea by
day from Blue Marble Next Generation (August 2004, NASA Earth Observatory, Reto Stöckli), the
earth at night from Black Marble 2016 (NASA Earth Observatory images by Joshua Stevens, using
Suomi NPP VIIRS data from Miguel Román, NASA's Goddard Space Flight Center), the clouds and
where the water is from Blue Marble (2002, NASA Goddard Space Flight Center). NASA's pictures
are not protected by copyright in the United States; NASA asks to be named as their source
(<https://www.nasa.gov/nasa-brand-center/images-and-media/>). They are reduced to 2048×1024
px; nothing else is changed but the clouds made grey and the water a mask. The globe is drawn
by Libre Panel's own code; the idea came from Earth3D (mitchcamza, MIT,
<https://github.com/mitchcamza/Earth3D>), none of whose code, shaders or maps are used.

**FreeType** and **libjpeg-turbo**, in the website's live panel — the program the website
loads to draw its panel (`site/live/panel.wasm.gz`, docs/WEBSITE.md) has FreeType 2.14.3 and the
decoder of libjpeg-turbo 3.2.0 compiled into it, of their unchanged sources, where the app
loads them as libraries. Portions of this software are copyright © 2026 The FreeType Project
(www.freetype.org). All rights reserved; used under the FreeType Project License. This software
is based in part on the work of the Independent JPEG Group; libjpeg-turbo is Copyright ©
2009-2026 D. R. Commander and others, under the IJG License and the Modified (3-clause) BSD
License. Their licences are beside the program on the website and in the repository
(`site/live/licenses`), as the app's downloads carry them in `licenses`.

**Pillow** — the Python Imaging Library (PIL) is Copyright © 1997-2011 by Secret Labs AB and
Copyright © 1995-2011 by Fredrik Lundh and contributors; Pillow, the friendly PIL fork, is
Copyright © 2010 by Jeffrey 'Alex' Clark and contributors; MIT-CMU.
<https://python-pillow.github.io>. Libre Panel's Rust crates (`rust/`, docs/RUST.md) make what
the Python app makes with Pillow, to the same bytes, and carry parts of Pillow's code
(`PIL/*.py` and libImaging's C) in their own words: its image operations (`rust/pixels`), how it
decodes pictures (`rust/decode`), and how it lays out and draws letters with FreeType
(`rust/text`). The panel test's cards (`rust/render`) are drawn in the font Pillow carries as its
default, Aileron Regular by Sora Sagano (dotcolon.net), dedicated to the public domain (CC0 1.0).
By obtaining, using, and/or copying this software and/or its associated
documentation, you agree that you have read, understood, and will comply with the following
terms and conditions: Permission to use, copy, modify and distribute this software and its
documentation for any purpose and without fee is hereby granted, provided that the above
copyright notice appears in all copies, and that both that copyright notice and this permission
notice appear in supporting documentation, and that the name of Secret Labs AB or the author not
be used in advertising or publicity pertaining to distribution of the software without specific,
written prior permission. SECRET LABS AB AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO
THIS SOFTWARE, INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT
SHALL SECRET LABS AB OR THE AUTHOR BE LIABLE FOR ANY SPECIAL, INDIRECT OR CONSEQUENTIAL DAMAGES
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF
CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
PERFORMANCE OF THIS SOFTWARE.

**Python** — Copyright (c) 2001, 2002, 2003, 2004, 2005, 2006, 2007, 2008, 2009, 2010, 2011,
2012, 2013, 2014, 2015, 2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023 Python Software
Foundation; All Rights Reserved; the PSF License Agreement for Python, version 2.
<https://www.python.org>. Libre Panel's Rust crates do what Python 3.12 does where the app's
files and messages depend on it, and carry parts of CPython's code in their own words
(`rust/py`): str's repr, white space, digits and cases, rounding and the division of numbers,
float() and int() of a str, format() and str.format (`Python/formatter_unicode.c`,
`Python/pystrtod.c`), json (`Modules/_json.c`), math.hypot's vector_norm
(`Modules/mathmodule.c`), the order of a set (`Objects/setobject.c`), dates and their strftime
(`Modules/_datetimemodule.c`, `Modules/timemodule.c`), the zones zoneinfo finds, fnmatch's
patterns (`Lib/fnmatch.py`) and, in `rust/render`, pathlib's glob (`Lib/pathlib.py`). The
changes made to them, as the licence asks: they are rewritten in Rust, only as far as the app
needs them. 1. This LICENSE AGREEMENT is between the Python Software Foundation ("PSF"), and the
Individual or Organization ("Licensee") accessing and otherwise using this software ("Python")
in source or binary form and its associated documentation. 2. Subject to the terms and
conditions of this License Agreement, PSF hereby grants Licensee a nonexclusive, royalty-free,
world-wide license to reproduce, analyze, test, perform and/or display publicly, prepare
derivative works, distribute, and otherwise use Python alone or in any derivative version,
provided, however, that PSF's License Agreement and PSF's notice of copyright, i.e., "Copyright
(c) 2001, 2002, 2003, 2004, 2005, 2006, 2007, 2008, 2009, 2010, 2011, 2012, 2013, 2014, 2015,
2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023 Python Software Foundation; All Rights Reserved"
are retained in Python alone or in any derivative version prepared by Licensee. 3. In the event
Licensee prepares a derivative work that is based on or incorporates Python or any part thereof,
and wants to make the derivative work available to others as provided herein, then Licensee
hereby agrees to include in any such work a brief summary of the changes made to Python. 4. PSF
is making Python available to Licensee on an "AS IS" basis. PSF MAKES NO REPRESENTATIONS OR
WARRANTIES, EXPRESS OR IMPLIED. BY WAY OF EXAMPLE, BUT NOT LIMITATION, PSF MAKES NO AND
DISCLAIMS ANY REPRESENTATION OR WARRANTY OF MERCHANTABILITY OR FITNESS FOR ANY PARTICULAR
PURPOSE OR THAT THE USE OF PYTHON WILL NOT INFRINGE ANY THIRD PARTY RIGHTS. 5. PSF SHALL NOT BE
LIABLE TO LICENSEE OR ANY OTHER USERS OF PYTHON FOR ANY INCIDENTAL, SPECIAL, OR CONSEQUENTIAL
DAMAGES OR LOSS AS A RESULT OF MODIFYING, DISTRIBUTING, OR OTHERWISE USING PYTHON, OR ANY
DERIVATIVE THEREOF, EVEN IF ADVISED OF THE POSSIBILITY THEREOF. 6. This License Agreement will
automatically terminate upon a material breach of its terms and conditions. 7. Nothing in this
License Agreement shall be deemed to create any relationship of agency, partnership, or joint
venture between PSF and Licensee. This License Agreement does not grant permission to use PSF
trademarks or trade name in a trademark sense to endorse or promote products or services of
Licensee, or any third party. 8. By copying, installing or otherwise using Python, Licensee
agrees to be bound by the terms and conditions of this License Agreement.

**The GNU C Library** — the Free Software Foundation and the GNU C Library's authors,
LGPL-2.1-or-later. <https://www.gnu.org/software/libc/>. `rust/py`'s strftime writes a date's
codes in the C locale as glibc's `time/strftime_l.c` does (Python's strftime on Linux is
glibc's); used under the GNU GPL, as the LGPL allows.

**NumPy** — Copyright (c) 2005-2025, NumPy Developers, BSD-3-Clause.
<https://numpy.org>. Libre Panel's Rust crates (`rust/`, docs/RUST.md) compute what the Python
app computes with numpy to the same numbers, and carry parts of numpy's code in their own
words: its random Generator (`numpy/random`: SeedSequence, the PCG64 bit generator, the
normal and exponential distributions by the ziggurat with their tables, the power and the
uniform distribution; `rust/pixels/src/random.rs` and `ziggurat.rs`) and its own float32 exp
and tanh (`numpy/_core/src/umath`, the tanh's table as numpy converted it from Intel's SVML;
`rust/render/src/np.rs`). Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met: Redistributions
of source code must retain the above copyright notice, this list of conditions and the
following disclaimer. Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the documentation and/or other
materials provided with the distribution. Neither the name of the NumPy Developers nor the
names of any contributors may be used to endorse or promote products derived from this
software without specific prior written permission. THIS SOFTWARE IS PROVIDED BY THE
COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING,
BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT
NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR
BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

Within it: **PCG64**, PCG Random Number Generation for C — Copyright 2014 Melissa O'Neill
<oneill@pcg-random.org>, MIT; and **the ziggurat methods**, which numpy derived from
**Julia** — Copyright (c) 2009-2019: Jeff Bezanson, Stefan Karpinski, Viral B. Shah, and
other contributors (<https://github.com/JuliaLang/julia/contributors>), MIT. For each:
Permission is hereby granted, free of charge, to any person obtaining a copy of this software
and associated documentation files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions: The above copyright
notice and this permission notice shall be included in all copies or substantial portions of
the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.

**lian-li-linux** (MIT) — reference for Lian Li LCD protocols (not used yet).

**Pillow**, **psutil**, **pyusb**, **pycryptodome**, **pyserial**,
**libusb-package** — runtime dependencies under their own licenses. The Windows
downloads also carry **pythonnet** (MIT, Copyright (c) 2006-2021 the contributors of
the Python.NET project), **clr-loader** (MIT, Copyright (c) 2019-2026 Benedikt
Reinartz) and **cffi** (MIT-0), which start the .NET Framework for
LibreHardwareMonitor; their licence texts are in the `*.dist-info` folders of the
download.

## Windows downloads: LibreHardwareMonitor and its libraries

The Windows downloads (setup and portable zip) carry LibreHardwareMonitor's .NET
library and the libraries it needs in the folder `_internal\lhm` (and once more in
`sensors\lhm`, for the sensor service), so that nothing else has to be
installed to read the GPU, temperatures, power and fans. They are
the files that NuGet publishes, unchanged, for the .NET Framework. They are not in
this repository: `packaging/windows/fetch_lhm.py` fetches them when a download is
built and checks every package against a SHA-256 written into the script. The
licence of each was read before the version was pinned (2026-10-10).

| Library | Version | Licence | Copyright | Source code |
|---|---|---|---|---|
| LibreHardwareMonitorLib | 0.9.7-pre769 (a preview build of 0.9.7) | MPL-2.0 | LibreHardwareMonitor and Contributors; in part Michael Möller and Contributors (OpenHardwareMonitor) | <https://github.com/LibreHardwareMonitor/LibreHardwareMonitor>, commit `a8381734697f901ed3a99706bab62c867c4bb62e` |
| RAMSPDToolkit-NDD | 1.6.3 | MPL-2.0 | Florian K. | <https://github.com/Blacktempel/RAMSPDToolkit>, commit `69aab150784385dc2733a31f3332f646ab3c2e16` |
| DiskInfoToolkit | 2.2.1 | MPL-2.0 | Florian K. | <https://github.com/Blacktempel/DiskInfoToolkit>, commit `87ffc498301c92ef61d2b8c3066928bf4cf51409` |
| BlackSharp.Core | 1.2.2 | MPL-2.0 | Florian K. | <https://github.com/Blacktempel/BlackSharp>, commit `ee9cdfeefcfee0f5c4c9fb8919dcce5f89bce7cc` |
| HidSharp | 2.6.4 | Apache-2.0 | James F. Bellinger | <https://software.seekye.com/hidsharp> |
| System.Memory, System.Runtime.CompilerServices.Unsafe | 4.6.3, 6.1.2 | MIT | .NET Foundation and Contributors | <https://github.com/dotnet/maintenance-packages>, commit `f62ca0009b038cab4725a720f386623a969d73ad` |
| System.Buffers, System.Numerics.Vectors | 4.6.1, 4.6.1 | MIT | .NET Foundation and Contributors | <https://github.com/dotnet/maintenance-packages>, commit `6b84308c9ad012f53240d72c1d716d7e42546483` |

The commits are the ones the packages name as their source. The licence texts are
in `_internal\lhm\licenses`, the same list with each file's SHA-256 in
`_internal\lhm\SOURCES.txt`.

- **MPL-2.0** (LibreHardwareMonitorLib, RAMSPDToolkit-NDD, DiskInfoToolkit,
  BlackSharp.Core). The libraries are passed on unchanged, in executable form. Their
  source code is at the addresses above; the text of the licence is
  `licenses\MPL-2.0.txt`. No file of the four carries the "Incompatible With Secondary
  Licenses" notice, so section 3.3 of the MPL lets them be combined with a program
  under the GPL, as Libre Panel is.
- **Apache-2.0** (HidSharp). Its licence text, with the copyright line, is
  `licenses\HidSharp-LICENSE.txt`, as the package has it.
- **MIT** (the four System libraries): `licenses\MIT-dotnet-foundation.txt`.
- **PawnIO modules inside LibreHardwareMonitorLib (LGPL-2.1-or-later).**
  LibreHardwareMonitorLib.dll embeds fourteen modules of
  [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) (Copyright (C)
  namazso and contributors; signed builds): AMDFamily0F, AMDFamily10,
  AMDFamily17, IntelMSR, IsaBridgeEC, LpcACPIEC, LpcCrOSEC, LpcIO, Nvidia,
  RyzenSMU, SmbusI801, SmbusIntelSkylakeIMC, SmbusNCT6793 and SmbusPIIX4.
  LibreHardwareMonitor names them in its own list of third-party notices. Their
  licence is the GNU Lesser General Public License, version 2.1 or (at your option)
  any later version (`licenses\LGPL-2.1.txt`); their source code is in the
  repository named above. The
  modules are data that LibreHardwareMonitor hands to the PawnIO driver; Libre
  Panel does not change or use them otherwise.
- **The PawnIO driver is a program of its own** (GPL-2.0-or-later, with an
  exception for modules; <https://pawnio.eu>) that LibreHardwareMonitor uses to
  read the CPU's temperature, power and clock, the RAM temperature and the
  mainboard's fans. The Windows downloads carry its installer, not the driver
  (next section); the setup, or `libre-panel system-setup` from the portable zip,
  runs it. Uninstalling Libre Panel leaves the driver on the PC, as other programs
  may use it.
- **Not included:** the System.Management and System.Threading.AccessControl
  packages that LibreHardwareMonitorLib's package lists, which the .NET Framework
  build does not use (the .NET Framework has its own System.Management).

## Downloads: ffmpeg, Libre Panel's engine, PresentMon and PawnIO's installer

The downloads carry the programs that Libre Panel's features run, in the folder
`tools` next to the program, so that nothing else has to be installed: **ffmpeg**
(Windows and Linux) for the video mode, **PresentMon** (Windows) for the frame
rates of games and the installer of the **PawnIO** driver (Windows) for the CPU's
sensors. They are the files their projects publish, unchanged; of ffmpeg's release
only the program itself. They are not in this repository:
`packaging/fetch_tools.py` fetches them when a download is built and checks every
file against a SHA-256 written into the script. It also checks that ffmpeg is the
GPL build with libx264 and without the non-free parts, and that the licence text
came with it. `tools\SOURCES.txt` in the download lists the files with their
SHA-256 and says where each one's source code is; the licence texts are in
`tools\licenses`. The licence of each was read before the version was pinned
(2026-10-11).

| Program | Version | Licence | Copyright | Source code |
|---|---|---|---|---|
| ffmpeg | n8.1.3-9-g29e619e767: FFmpeg 8.1.3 and nine more commits of its release branch, as built by FFmpeg-Builds (win64-gpl and linux64-gpl) on 2026-09-30 | GPL-3.0-or-later | the FFmpeg developers; x264: the x264 project (VideoLAN) | <https://github.com/FFmpeg/FFmpeg>, commit `29e619e767cde9045a75c29bc9a8278ae7b3a98b`; more below |
| PresentMon (console program) | 2.6.0 | MIT | Intel Corporation | <https://github.com/GameTechDev/PresentMon>, commit `e13fce6acdb55a808fd8318175a56863e532d95f` (tag `v2.6.0`) |
| PawnIO installer (`PawnIO_setup.exe`) | 2.2.0 | the installer may be redistributed unmodified, as it says itself; the driver it installs: GPL-2.0-or-later with a special exception | namazso | the driver: <https://github.com/namazso/PawnIO>, commit `5cdf470831fdfff3f7f1d06363ca6b230f3bf35a` (tag `2.2.0`) |

- **ffmpeg (GPL-3.0-or-later).** The build is configured `--enable-gpl
  --enable-version3`: libx264, which does the encoding, and the other libraries
  the recipe names are part of the program, and the whole is passed on under the
  GNU General Public License, version 3 or later. The licence text that came with
  the build is `tools\licenses\FFmpeg-LICENSE.txt`. Libre Panel starts ffmpeg as a
  program of its own and talks to it through pipes; it is not linked with it, and
  it is under the same licence. Nothing of the build was changed. Another ffmpeg
  takes its place with `video.ffmpeg` in `config.toml`. The source of what is in
  the program:
  - FFmpeg: <https://github.com/FFmpeg/FFmpeg>, commit
    `29e619e767cde9045a75c29bc9a8278ae7b3a98b` (branch release/8.1).
  - The build recipe, which names every library in the build with its version or
    commit (folder `scripts.d`): <https://github.com/FFmpeg-Builds/FFmpeg-Builds>, commit
    `6c9aec5fc9a72ec3abedd1fa84db141fa18cf52b` (tag `autobuild-2026-09-30-13-08`).
  - x264, which does the encoding: <https://code.videolan.org/videolan/x264>,
    commit `0480cb05fa188d37ae87e8f4fd8f1aea3711f7ee`.

  If one of these addresses stops working, ask for the source in an issue of this
  project.
- **Libre Panel's own engine (`libre-panel-engine`, GPL-3.0-or-later)** is not fetched:
  the build makes it from `engine/` in this repository, at the same commit as the
  download, and links **libx264** into it (GPL-2.0-or-later, the x264 project), so
  that no library of x264's has to be carried beside it. The libx264 is the one of
  the system the download is built on: on Windows MSYS2's package
  `mingw-w64-x86_64-libx264`, on Linux Ubuntu's `libx264-dev`; `tools\SOURCES.txt`
  says which version, and so which commit of x264, and where the recipe of that
  package is. x264's licence text is `tools\licenses\x264-COPYING.txt`; x264's
  source: <https://code.videolan.org/videolan/x264>. The whole program is under the
  GNU General Public License, version 3 or later (x264's "or later" allows it).
  It is built from Rust crates of others too (`nusb` for USB, `des` and `cbc` for the
  panels' command packets, and what they need; MIT or Apache-2.0, and the like): their
  names, versions and licence texts are `tools\licenses\libre-panel-engine-crates.txt`.
  `packaging/add_engine.py` puts it into the tools and says it in SOURCES.txt.
- **PresentMon (MIT).** Its licence text, with the copyright line, is
  `tools\licenses\PresentMon-LICENSE.txt`; the notices of the third-party parts in
  its source (AMD, NVIDIA, Google, Microsoft) are `PresentMon-THIRD_PARTY.txt`.
  Libre Panel starts it as a program of its own.
- **PawnIO's installer.** The official `PawnIO_setup.exe` of the PawnIO project, as
  published on its release page, unmodified (it is signed by its author, and the
  signature stays valid). It says of itself: "This installer can be redistributed
  unmodified." The build checks that the file still says so. The driver it installs
  is free software under the GNU General Public License, version 2 or later, with a
  special exception for programs and modules that talk to it through its device
  interface. Its licence texts are `tools\licenses\PawnIO-COPYING.txt` and
  `PawnIO-NOTICE.txt`; its source code is at the address above. Libre Panel does not
  run the installer unless the user asks for it, and does not remove the driver when
  it is uninstalled itself.

## Windows downloads: the time zones

The Windows downloads (setup, portable zip and wheel) carry the time zones of the **IANA time
zone database** (<https://www.iana.org/time-zones>) in `share\libre-panel\tzdata`, as the
**tzdata** package for Python has them compiled (<https://pypi.org/project/tzdata/>),
unchanged; `SOURCES.txt` there says which release. Windows has none that Libre Panel reads,
and the Python app carried the package for them. The time zone database is in the public
domain. Only the zones are carried, not the package's code (Apache-2.0). They are not in this
repository: `packaging/zones.py` copies them out of the package when a download is built.

## Windows downloads: the app's window

The Windows downloads show the app in a window of its own with **pywebview**
(BSD-3-Clause, Copyright (c) 2014-2017, Roman Sirokov) and what it needs: **bottle**
(MIT), **proxy_tools** (MIT) and **typing_extensions** (PSF-2.0). Their licence texts
are in the `*.dist-info` folders of the download. pywebview brings the libraries of the
**Microsoft Edge WebView2 SDK** (`Microsoft.Web.WebView2.Core.dll`,
`Microsoft.Web.WebView2.WinForms.dll`, `WebView2Loader.dll`), which come with this
licence:

> Copyright (C) Microsoft Corporation. All rights reserved.
>
> Redistribution and use in source and binary forms, with or without modification, are
> permitted provided that the following conditions are met:
>
> - Redistributions of source code must retain the above copyright notice, this list of
>   conditions and the following disclaimer.
> - Redistributions in binary form must reproduce the above copyright notice, this list
>   of conditions and the following disclaimer in the documentation and/or other
>   materials provided with the distribution.
> - The name of Microsoft Corporation, or the names of its contributors may not be used
>   to endorse or promote products derived from this software without specific prior
>   written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY
> EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
> MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL
> THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
> SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
> PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
> INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
> STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF
> THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

The WebView2 runtime that draws the window is not in the downloads: Windows 11 has it,
and Windows 10 gets it with Microsoft Edge.

Product names such as TURZX, Turing Smart Screen, Lian Li, Thermalright, BeadaPanel, NZXT,
Kraken, Thermaltake, WeAct and Noctua (and its fans' model names) are trademarks of their
respective owners; Libre Panel is not affiliated with them. The fan looks named after Noctua's
fans are drawings of Libre Panel's own, made from the blades' shape, without any of Noctua's
pictures or logos.
