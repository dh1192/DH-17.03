# Changelog

## 0.9.9 — 2026-12-08

One more panel: the JONSBO TX360's screen. The picture turns by quarters on every panel, and
one text shows several readings at once, each written as you like. Also fixed: Libre Panel on
Windows knows the time in other places again, the MAJESTY 9.16" rests also when its port
failed, and a broker whose port does not go with its TLS setting is said so in the log.

**New**
- **Several readings in one text.** A text names readings in braces, each as Libre Panel
  writes it by itself (`{cpu.load}` is 45%, `{cpu.temp}` 61°C) or in a format's spec
  (`{mqtt.pve.vms.101.cpu:.0f}`, `{mqtt.pve.vms.101.memory:bytes}`), so a virtual machine's
  name, state and load are one line: `web · running · 12 %`. A list's format names readings
  too, and with a dot first the one beside each entry's:
  `{value} · {.cpu:.0f} % · {.memory:bytes}` shows every machine a pattern finds as one
  entry of three readings. The Dashboard, Temperatures and Drives modules take such a
  `format` of their own. A reading without a value shows `--`. Such a text is drawn anew when
  the text it makes changes, not every frame; a text that names none is drawn as before,
  braces and all. In Design the Text's field and a list's Format say what may go in. Asked
  for in #54.
- **The JONSBO TX360's screen is supported**: `jonsbo-tx360`, 3.95", 480 × 480 on `345f:9132`
  (the MS9132 chip), started as Valkyrie's B360-GT VK with the chip, which its owner found
  running it beside a DS916 with 0.9.8 on Windows. It is listed without "Not yet seen on the
  hardware". Its glass sits a quarter turn the other way on the chip: its model turns each
  picture a quarter clockwise as it goes, where the B360-GT VK's showed it a quarter turn
  anticlockwise (by its owner's description: whether it now stands upright is welcome in
  #82). As with the Valkyrie screens, `auto` does not open it and the WinUSB setup
  with Zadig stays as it is; a serial number that says 480 × 480 under another model names it
  too. Asked for in #82.
- **The picture turns by quarters**, on every panel: `rotate = 90` and `270` beside 0 and 180,
  the four steps in *Settings → Panel → Picture turned*, for the panels beside it and when one
  is added. The panel gets frames of the same size whatever `rotate` says. On a square panel a
  quarter turn turns the picture alone; on a bar it puts it across: drawn the other way round
  (480 × 1920 on a 9.2" lying on its side), each theme in its version for that way, then turned
  into the panel's way. Design, the app's pictures of the panel and the PNG file show it
  upright, and a TURZX panel's own start screen is drawn and written turned as well. *Upside
  down* in the tray and on *Start* turns half a turn on top of a quarter. On a TURZX USB panel
  in video mode a frame turned a quarter goes as its pixels: the engine composes the layers of
  a frame upright or upside down only. Asked for in #82.

**Changed**
- **The MAJESTY 9.16" as 0.9.8 drives it is seen on its panel** (firmware 3.1): two hours lit,
  one with a picture that changes every second and one that stands still, the brightness
  followed eight times without the panel being opened again, and Libre Panel and the maker's
  application each took the panel over from the other 12 seconds after it was let go, its
  owner's tests in #81.

**Fixed**
- **The MAJESTY 9.16" rests also when its port failed.** On one owner's panel Windows refused
  a write after 20 minutes (#54); Libre Panel opened the panel again 2 seconds later, it went
  dark at once and came back only after its rest, 13 seconds in all. Where the port failed
  and the end marker did not go out, the panel now rests as when Libre Panel lets it go, and
  is opened again 10 seconds later.
- **A broker on port 1883 with `tls = true`** (or on 8883 without) is said so in the log
  with its failure: brokers mostly take MQTT without TLS on 1883 and with it on 8883 (#54).
- **The time in other places on Windows.** Since 0.9.5 Libre Panel on Windows knew no time
  zone by its name: a World clock said "Add places in the settings" whatever its places were,
  and so did Terra's, an analog clock or a clock set to a zone showed the computer's own time,
  and an agenda's events given in another zone were taken as the computer's. The setup, the
  portable zip and the wheel bring the zones again, the ones the Python app brought: a place
  `Europe/Istanbul = Istanbul` shows Istanbul with its time (#85).

## 0.9.8 — 2026-12-03

Two more panels: the Turing 8" of the Nox Hummer case and Valkyrie's B360-GT VK with the
MS9132 chip. Readings from more than one MQTT broker at once, and a community theme you have is
updated in place. Also fixed: the MAJESTY 9.16" gets its pictures as its maker's application
sends them, a change of the brightness no longer opens the panel again, the Turing 3.5" turns
off again when Libre Panel quits, plugins get what their guide promises, and with
administrator rights Libre Panel trusts only what other programs cannot change.

**Website**
- **The panel on the website is Libre Panel itself.** The page no longer shows a clip on top:
  it runs the renderer that draws your panel, built as WebAssembly, with the app's own themes
  and fonts, the demo's readings, your clock and your time zone. Pick a theme, a panel (a 9.2"
  bar, the 12.3", a bar on end, 5", 3.5", the round 2.1", the 0.96" stick) and a transition,
  and set the load: with the processor too hot, the alarm's edge shows as on the real panel.
  Terra turns its globe there too, lit as the earth is now and seen from above your part of
  it, beside the time in four other places; its maps (1.2 MB) are loaded when you first pick
  it. Further down, a
  theme's *Live* button shows it on the panel, which comes along docked at the foot of the
  window. It draws only while it is in view, never with more than a third of one processor
  core, and waits for a click where less motion or less data is asked for; a browser that
  cannot run it shows the clip as before. How it is made: `docs/WEBSITE.md`.
- **The website in a new order, less than half as long.** The features one at a time in a list
  of tabs instead of one under another, the app's views the same way, a panel finder over the
  whole catalog (by name, size, maker or USB id), the themes large with what each is made
  for, and what is behind it (out of the box, sensors, services, privacy, the Rust rewrite)
  folded until asked for. Old links into the page still lead to their place. On a phone the
  panel stands right under the headline and starts as the 5", which fills the width where a
  bar would be a strip, and the sections are a row under the bar to sweep through, with the
  one being read marked.
- **The fans turn on the website's panel too.** A row of fans showed its names and numbers
  without the turning fans; the page now brings the fan's pictures at half their size (0.55 MB
  more to load), made so that a fan looks as on the panel; only up close do the edges of its
  blades differ here and there.

**Faster**
- **Rings across a round panel cost about half.** A ring gauge's track with its ticks and the
  gradient along its scale do not hang on its value. They were drawn anew with every step of
  a ring that moves, and are now drawn once and kept. On a round 2.8" at 25 fps with the
  demo's readings, a frame of Orbit takes 23 to 25 ms where it took 50 to 54, so it reaches
  22 frames a second where it reached 13 to 14, and a frame of Lumen v2 takes 17 to 18 ms
  where it took 26. The pictures are the same, pixel for pixel. What a large ring still
  costs is its glow, made anew for every step.
- **A message on the panel no longer makes Libre Panel compose the frames.** Where the
  engine composes the frames, a frame with a message on it was composed by Libre Panel and
  sent as pixels; a message in the built-in card or in one of the volume's looks now goes to
  the engine as one more piece, the engine's frame the same as Libre Panel's, pixel for
  pixel. Lumen on the 12.3" at 25 fps with the demo's readings and the bit rate fixed, a
  message on show all along: Libre Panel takes 4.0 to 4.6 ms a frame where it took 15.0 to
  15.7 (its own profile, over ten seconds at a time, with a simulated panel and the engine).
  With a plugin installed that brings only a transition, the same frames without a message
  take 3.0 to 3.1 ms where they took 11.5 to 11.7.
- **A message in a plugin's toast style with `layer` takes a third of the time, through the
  engine a seventh.** The style is now asked for its picture alone, which Libre Panel lays
  as it lays its own card, instead of drawing on the whole frame, which went to the plugin
  host and back every frame. At 1920×480 and 25 fps a frame with its message takes 6.1 to
  6.3 ms where it took 18.9 to 20.0 (the style's part 2.0 ms instead of 15), and on the 12.3"
  with Lumen, where the picture goes to the engine as one more piece, 4.7 to 4.8 ms where it
  took 32.5 to 33.3.

**New**
- **A community theme you have is updated in place.** Where the community lists a newer version
  of a theme you installed from it, its card says **Update…** instead of Install: the new
  version goes into the same folder, so it keeps its name and every panel that shows it shows
  the new version within a second. It is checked as an install is, adapted again where yours
  was adapted to your panel, and put in place only once it is ready, so a download that fails
  leaves your copy as it was. What you changed in your copy is lost, so it asks first. A copy
  in the version listed shows *Show on the panel*. Your themes folder now keeps which themes
  came from the list, and with which zip. A panel now also follows its theme's file on disk,
  so a theme saved in Design shows on the panel without *To the panel*. Asked for in #54.
- **A download that lost a part says so at once.** Where FFmpeg or Libre Panel's engine has
  gone from the folder of a download (a virus scanner sometimes takes such files away), the
  very first start says what is missing and what does not work without it, with a button to
  download Libre Panel again. Settings → Overview and Start say the same later on. A first
  start with nothing wrong looks as before.
- **A theme's video that cannot play is said.** Where the theme on the panel plays a video and
  there is no FFmpeg, the panel showed nothing in its place and only the log said why. Settings
  → Overview now says so, with both ways out: install FFmpeg, or name where it is under
  *Settings → Panel → Advanced*. An FFmpeg named there that is not there is said too, in its
  own words.
- **Readings from more than one MQTT broker at once.** A panel can show machines on other
  networks, each with a broker of its own: list the others under `[sensors.mqtt]`, each with
  its host, its topics and the rest as there. Each broker has a connection of its own, so one
  that is down takes nothing from the others. A broker's `prefix` keeps its readings apart
  (`mqtt.office.` and the topic), for two that publish the same topics. With one broker,
  nothing changes. Asked for in #54.
- **Another panel: Valkyrie's B360-GT VK with the MS9132 chip** (3.95", 480×480,
  `345f:9132`), the cooler's revision on the VK03's chip, started as the VK03 at its own size
  (#82). Until now only the VK03 could be chosen for it, which squeezed its picture. Choose it
  in *Settings → Panel*: `auto` does not open the chip. On Windows both of its USB interfaces
  need the WinUSB driver, set once with Zadig (the hardware guide says how). Where a
  Valkyrie's serial number names another size than the panel chosen, the log and
  `libre-panel doctor` now say so once and name the panel of that size.
- **Another panel: the Turing 8" of the Nox Hummer case** (1280×800, USB serial, `1d6b:a080`),
  found by `auto`, driven as Hummer, the case's own program, drives it in its owner's USB
  captures (#76), and not yet seen with Libre Panel. Until now Libre Panel took it for a
  sleeping 2.1" or 5" (`CT21INCH`) and waited for it to wake up, which it never did. It now
  takes the screen's own serial port, and the screen's answer settles its size. Hummer's one
  command that stores the screen's settings is left out, as for the family's other panels.
  Close Hummer while Libre Panel runs.

**Changed**
- The app's pictures of the turning fan weigh 2.8 MB instead of 3.8, with the same pixels
  (stored as grey where they are grey, each row packed its best way).
- **A mistake in a theme is said in plain words.** Where a theme written by hand had a font
  that is a number, a missing colour or a size that is no number, Design, `libre-panel share`
  and the log said it in the words of the programming language the app was first written in
  ("AttributeError: 'int' object has no attribute 'startswith'"), and Design took it for the
  app failing ("Something went wrong in Libre Panel"). They now name the field and what it
  should be ("widgets[0].font: expected a text, got a number"), as the theme's mistake. So do
  config.toml's refusals ("expected a whole number, got a text") and a widget that cannot be
  drawn ("color2: expected a colour, got nothing").
- **Four controls that did nothing since 0.9.0 are gone.** Libre Panel's engine has encoded
  and sent the video of every TURZX USB panel since 0.9.0, so these settings changed nothing:
  *The engine sends the pictures* (the engine always sends them; *The engine composes the
  frames* now shows always), *Videos straight to the panel* (a theme of one video is drawn
  and encoded like any other), *Encoder* and the video experiment's step with the graphics
  card's encoder (the engine encodes; on Windows *The engine's encoder* still picks x264 or
  the card), and *Back to the automatic choice* under *Check the colours* (the engine converts
  every picture's colours itself, on the processor; the card now says so, and keeps the
  comparison of limited and full range). A config.toml that has these keys loads as before.
- **More choices that did nothing are gone or hidden.** *Settings → Sensors → How it is read*
  no longer offers *Inside Libre Panel* (LibreHardwareMonitor has not run inside Libre Panel
  since 0.9.5); Design no longer offers a graph's *per frame* (a `seconds` of 0 does what it
  did), shows a module's *Title* and *Colour* only for the kinds of module that draw them, and
  keeps a clock's *digits seconds* between 0.01 and 1, where the digits move; *Light* on an
  icon and *Acrylic* on a module say where they show (the weather's icons, a module's
  lettering). A theme that has such values looks as before.
- **The doctor and the log say what a Turing serial panel calls itself.** A panel of the
  2.1", 5" and 8.8" serial family answers with its size when it is opened ("chs_88inch"
  for the 8.8"), where its USB ids and serial number may leave it open: a case's screen
  that shows up as `CT21INCH` can be any of them. The log and `libre-panel doctor` now
  give that answer, so a report says which screen it is.
- **The log says what further tries to reach a panel met.** A panel that stopped answering was
  one line in the log ("panel not available: … (retrying in the background)"), and nothing
  until it came back, whatever the tries in between met. A try that fails for another reason
  than the one last said now writes it ("panel still not available: …"), a few times at most;
  a panel that is simply not plugged in is one line, as before.

**Fixed**
- **Dark when Libre Panel quits turns the Turing 3.5" off again.** With it on, the panel only
  went to its lowest brightness when Libre Panel quit, and its screen stayed lit (#83): since
  0.9.0, the first release of the Rust app, the panel was sent the brightness 0 alone. It goes
  dark as 0.6.7 made it again: its light off, then its screen off with the panel's own command
  on the Turing 3.5" and the UsbPCMonitor panels, and the next start turns the screen on again.
  The JONSBO DS339 and the other panels on its display chip are turned off again too, and the
  panels that take a picture quickly get a black one first, as before 0.9.0. *Dark while the
  computer sleeps* goes dark the same way.
- **The MAJESTY 9.16" gets its pictures as its maker's application sends them.** Its owner
  read the maker's MAJESTY AIO MONITOR and tried it out on the panel (firmware 3.1, #81): the
  end marker Libre Panel sent after every picture stops the panel's stream, which they name
  the cause of the panel going dark (#54); the maker's application sends it once, when it
  lets the panel go. The MAJESTY is now driven as they found it: set up by its firmware, sent
  nothing until its first picture, its pictures without the marker, the last one sent again
  each second while the theme stands still (else it falls back to its own animation), and let
  go with the marker alone. After that it rests: opened again within a few seconds it hung
  until its power was cut, so Libre Panel opens it again 10 seconds later at the earliest;
  after Libre Panel quits, give it as long before you start Libre Panel or the maker's
  application again. Not yet seen on the panel in this form: how it goes is welcome in #81.
- **A change of the brightness no longer opens the panel again.** Moving the brightness in
  *Settings* or with a shortcut let the panel go and opened it again, which left a MAJESTY
  9.16" dark until its power was cut (#81). The brightness, the night's and the one while you
  are away now go to the open panel as they do when the night begins; any other change of the
  panel's settings (its model, its port, its rotation) still opens it again.
- **`libre-panel doctor` started in Libre Panel's own folder writes its report.** On
  Windows that folder lies in Program Files, where a user may not write: the doctor ran its
  test and then stopped with "Access is denied", without its result or a report. Where the
  folder it is started in takes no file, the report now goes to the settings folder, and the
  doctor says where; the result shows either way.
- **A config.toml that still asks for LibreHardwareMonitor inside Libre Panel has its
  readings again.** `mode = "inprocess"`, written by 0.9.4 and before, gave no GPU,
  temperature, power or fan readings at all since 0.9.5. It is now read as *Automatic*: the
  sensor service where it is set up, else the web server of a LibreHardwareMonitor you run
  yourself, and the log says so once. *Settings → Sensors* shows *Automatic* for it.
- **With two graphics cards on Linux, `gpu.name` names the card the readings come from.** The
  card chosen with `gpu` under `[sensors.linux]` gave the `gpu.*` readings, but the name was
  that of the card with the most memory.
- **One part the panel cannot draw no longer leaves the whole panel dark.** A moon larger
  than 4096 px, a clock in a time zone whose file cannot be read, a date before the year 1000,
  colour rules above "NaN", a picture of a kind Libre Panel does not read, a slideshow folder
  with a name that is not Unicode, a screen while no plugins are loaded and a few more such
  corners stopped the whole frame: the panel showed nothing new and Design answered "not
  drawn". Now that part is left out, everything else is drawn, and the warning says which
  part and why ("widget 'moon' is not drawn: the moon is larger than 4096 px"). A card slot
  whose change is `random` now takes one of the moving changes, another each time, instead of
  stopping the frame.
- **The video program named under Advanced is used again.** *Settings → Panel → Advanced →
  Video program* (`video.ffmpeg` in config.toml) was read but not used since 0.9.0, the first
  release of the Rust app: videos in themes, the Player, the screen on the panel and the
  standby clip took the download's FFmpeg or the one on the PATH instead. It now comes before
  both, as the guide says, and a change to it counts without a restart. A bare name such as
  `ffmpeg` is looked for on the PATH. A name that leads nowhere is passed over, so videos still
  play with the download's FFmpeg or the PATH's, and Settings → Overview says that it leads
  nowhere.
- **The night from sunset to sunrise follows the sun again.** *Settings → Panel → At night →
  From sunset to sunrise* dimmed the panel from 19:00 to 7:00 wherever you are since 0.9.0. It
  now dims at the sunset and brightens at the sunrise of the weather's place, day by day (in a
  polar night all day, under the midnight sun not at all), as the hint says; without a place
  it is 19:00 to 7:00, as before.
- **"Look as panel 1's" gives a panel beside the first that look.** The switch (*Settings →
  Panel*, for a panel beside the first; on for a companion) was kept but did nothing since
  0.9.0. With it on, the panel's theme takes the colours, background, fonts and module frames
  of the theme panel 1 shows, and follows when panel 1 shows another theme or its theme is
  saved anew in Design; what is where and the pictures stay its own.
- **With administrator rights, a variable of the tests no longer switches the protection
  off.** Started with administrator rights, Libre Panel loads plugins and starts programs
  only from folders that only administrators may change. Since 0.9.5 a variable meant for
  the app's own tests (`LP_TEST_RIGHTS=user`) made it behave as if it had no such rights, and
  a program of yours without the rights could have set it for your next elevated start. A
  Libre Panel installed for all users (in Program Files) no longer listens to it, and the
  plugin host never does. Without administrator rights nothing changes.
- **With administrator rights, nothing that other programs may change is run, loaded or
  written.** Started with administrator rights (or as root), Libre Panel still believed the
  variables meant for its tests and its developers, which name a plugin host, a library, a
  release to install or a file to write: a program of yours without those rights could have
  set them for your next elevated start and got its own code run with the rights. It loaded
  the libraries it draws with by their names, so a file of that name on your PATH would do,
  wrote the panel's picture file wherever `config.toml` named it, and let the task file of
  the elevated start and a downloaded update wait in your temporary folder, where they could
  have been swapped before use. Now a Libre Panel installed for all users believes none of
  those variables, nor does one started as root through `sudo`; it loads its libraries only
  from its own folder, Windows' and folders only administrators may change, starts the
  program it checked and not one a link was switched to afterwards, writes the picture file
  only into a folder only administrators may change (*Settings → Overview* says when it does
  not), and keeps the task file and the update in its own folder. A folder in Program Files
  or Windows counts as one only administrators may change only where neither it nor a folder
  above it lets anyone else change it, as its owner and permissions say: `C:\Windows\Temp`,
  where every user may write, and a folder an installer opened to all no longer do. On a
  Windows that can (Microsoft names Windows 11), no junction that a program without the rights
  laid in your settings folder is followed, so what Libre Panel writes there goes nowhere else;
  where Windows cannot, the log says so once. Started as root through `sudo`, `doas` or
  `pkexec`, it keeps its settings in root's own folder, not in the one of yours that `sudo -E`
  named, and as root it writes its log and `config.toml` through no link laid at their names.
  Without administrator rights nothing changes.
- **A plugin's graph scrolls between readings.** `context.progress(now)` told a plugin's
  widget or screen 1 at every frame, because the app did not tell the plugin host when the
  last reading came. It now gives what the app's own graphs move by, from 0 to 1 between two
  readings.
- **A ring of a reading of your own looks as the app's own rings.** An instrument showing an
  MQTT reading had its number left of the middle ("6.9" with a small "%" sat where two digits
  would have begun), a row of four digits ("3204 MHz") smaller than the others and out of line,
  and both rings were named "PERCENT" after the last part of the keys. The number and its
  unit now stand together in the middle of the ring for whatever they show ("6.9", "100",
  "3204", "-12"), the rows' numbers line up at one size, and a key ending in `percent`,
  `pct`, `value` or `state` is named by the part before it ("CPU", "MEMORY"). Design shows the
  *Title* beside *Sensor*, *Format*, *Minimum* and *Maximum*, where one looks for it. The
  app's own rings are the same, pixel for pixel.
- **Settings → Overview names the plugins held back.** With administrator rights the plugin
  host does not load plugin folders that others may change; only the log said which. The
  Overview now names each, as it names the programs it does not start.
- **A screen that shows what plays itself no longer gets the message about it on top.** A
  plugin's screen says which messages it shows itself (`suppresses = {"music"}`), and Libre
  Panel drew the "now playing" card over it all the same: the music twice on the panel. Such
  a message is now left out while the screen is on show, and the service that sent it hears
  why ("screen"), as with a theme whose widgets show the title.
- **A plugin's transition can be chosen in Settings.** *Settings → Panel → Transitions*
  offered only Libre Panel's own and refused a plugin's, which config.toml could name all
  the same. The plugins' transitions are now listed too, under *From plugins*, for every
  occasion and for the random choice.
- **A plugin's screen gets ready before it shows.** A screen's `prepare()`, where it loads
  what its first frames need, was never run, so such a screen came without it. It now runs
  on a thread of its own when the theme comes to the panel: the theme before goes on
  showing meanwhile, and at the start the screen's first frame waits for it, either way at
  most two seconds. A preview in Design does not run it.
- **A plugin with a transition or a toast style no longer keeps the frames from the
  engine.** Where Libre Panel's engine composes the frames, every frame of every theme went
  as pixels, composed by Libre Panel, as soon as a plugin brought a transition or a toast
  style. They go as their layers again, as without plugins; only while a plugin's
  transition plays, or its message shows, does Libre Panel compose them.
- The load card and the status page no longer keep places for what the app no longer has: a
  process of its own for each further panel and for the pictures, and restarts of FFmpeg (the
  *Faults* tile counts the errors on the panel's link and the panel's restarts).

## 0.9.7 — 2026-11-28

Another panel, Valkyrie's VK03 6.2"; a ring of any reading, the CPU cores of another computer,
and MQTT readings that go away with an empty message. Also fixed: pictures, fonts and videos of
your own go into a theme again, the Jungle Leopard 9.16" V2 is driven as its maker's
application drives it, and AIGO's Xingcanchen and Valkyrie's B360-GT VK are confirmed on the
hardware.

**New**
- **Another panel: Valkyrie's VK03 6.2"** (960×360, `345f:9132`), a MacroSilicon MS9132 USB
  display chip, started as its owner found it on the panel (issue #75) and not yet seen with
  Libre Panel: if you have one, how it goes is welcome there. `auto` does not open the chip,
  which USB-to-HDMI adapters have too: choose it in *Settings → Panel*. On Windows both of
  its USB interfaces need the WinUSB driver, set once with Zadig (the hardware guide says
  how).
- **A ring of your own reading.** The Ring and the instrument show any reading in their ring,
  an MQTT value for one, from a start and an end you give: *Design → Shows → Any sensor*,
  then the reading, its *Minimum* and *Maximum* (0 and 100 if you give none), and a format if
  you like. The number in it shows as Libre Panel shows that reading elsewhere, else with the
  unit it comes with; an instrument's rows are those you name under *Readings*. Until now a
  ring showed only the load of the CPU, the GPU, the RAM or a drive. Asked for in issue #54.
- **The CPU cores of another computer.** The CPU cores module shows the cores you name under
  *Readings* instead of this PC's, an MQTT agent's for one (`mqtt.proxmox.cpu.core.*`), and
  under *Sensor* the whole processor's load beside the title and in its history; left empty,
  this PC's as before. Asked for in issue #54.
- **An empty MQTT message takes its topic's readings away**, as an empty retained message
  clears the topic on the broker, so a list of what comes and goes (the virtual machines that
  run, one topic each) loses what is gone. Until now a reading stayed until Libre Panel was
  restarted, and an empty message was an empty text.

**Fixed**
- **AIGO's Xingcanchen and Valkyrie's B360-GT VK run on the hardware**, as their owner found
  with 0.9.6: stills, video, two panels at once, sleep and waking, every check of the doctor
  passed (issues #68 and #69). Both are listed as supported now, without "Not yet seen on the
  hardware". The B360-GT VK is a 3.95" screen, not 2.8"; its glass hides 2 pixels at the top
  and the bottom, which Libre Panel now keeps clear, and when Libre Panel quits it shows its
  own screen again (it was said to keep the last picture).
- **The Jungle Leopard 9.16" V2.** It has the MAJESTY 9.16"'s USB ids and was driven as the
  MAJESTY: it said what it is, then stayed on its own video, and Windows refused the next
  write ("The device does not recognize the command", issue #70). It runs firmware 5 (the
  MAJESTY 3), and its maker's Jungle Leopard Display sets it up another way and sends its
  pictures without the MAJESTY's end marker. Libre Panel now tells the two apart by the
  firmware the panel names when it is opened, and drives the V2 as that application does,
  from its owner's USB capture; the log names the firmware. Not yet seen with Libre Panel: if
  you have one, how it goes is welcome in the issue.
- **Pictures, fonts and videos of your own go into a theme again.** Choosing a file for a
  picture, a video or a font in *Design* said "Invalid JSON", or the connection was cut off,
  and nothing was added (issue #74): the Rust app's server had no way for a file to come into
  a theme and took it for the theme itself. The file goes into the theme's `assets` folder
  again, as it did before 0.9.0, up to 10 MB (a video up to 64 MB); a larger one is refused
  before it is sent, its size in the message.
- **Dell's fans: a failure Windows has no words for.** Where Windows gives no text for a
  failure of Dell Command | Monitor, the log says its code alone, not "( (0x80041003))"
  (issue #54).
- **A theme's versions in the same order on every computer.** Of two versions of a theme that
  fit a panel alike, Libre Panel took the first its folder listed, which depended on the file
  system; it takes them by their names now.

## 0.9.6 — 2026-11-26

Two more panels, AIGO's Xingcanchen case screen and Valkyrie's B360-GT VK cooler screen;
readings of your own under a ring; and MQTT messages taken apart all the way. Also fixed: a
crash on Windows when a theme that shows music came back after a game, the light of Lumen,
Arena and Encore v2, which showed in steps, Dell's fans where only an administrator may read
them, the Lian Li 8.8"'s clock while the PC is off, and a MAJESTY 9.16" that went dark by
itself.

**New**
- **MQTT takes a JSON message apart all the way.** An object or a list inside a message gives
  a reading for each of its values too, where until now only the first level did:
  `{"memory": {"percent": 83.0}}` on `macos/mac-studio/memory` is
  `mqtt.macos.mac-studio.memory.memory.percent`, the first item of a list `.0`. A unit in
  `units` can be given to one field (`macos/+/memory/memory/percent = "%"`). Asked for in issue
  #54, for agents on a Mac and a Synology NAS.
- **The rows under a ring, your own.** An instrument (the ring of the CPU, the GPU, the RAM or a
  drive) shows the readings you name under it or beside it, a reading a line and a name if you
  like (`cpu.load = Load`), where it showed the same three each time: *Design → the module →
  Readings*, which shows the usual ones while it is empty. A reading Libre Panel shows elsewhere
  keeps its format there; any other, an MQTT value for one, shows its number with its own unit.
  Until now that took detaching the module into widgets. Asked for in issue #54.
- **Two more panels: AIGO's Xingcanchen case screen and Valkyrie's B360-GT VK cooler
  screen**, both found by `auto`, both written from their owners' captures (issues #68 and
  #69) and not yet seen with Libre Panel: if you have one, how it goes is welcome there. The
  AIGO (1920×462, `1d6b:0103`) takes JPEG pictures as Thermaltake's LCD does; on Windows it
  keeps its own driver (Windows' HID driver: no Zadig), and a device with its ids that does not
  name AIGO is left alone. The Valkyrie (480×480, `374a:a005`, WinUSB) takes raw pixels, and is
  sent a picture only where it says it is that screen. Both get a picture when it changes and
  a light heartbeat in between, never the same picture again and again.

**Fixed**
- **Windows: no crash when a theme with media.* readings comes back after a game.** Where a
  theme that shows what plays (the title, the cover, the progress) came back after a minute or
  more without one, a game's theme for instance, Libre Panel could die within the same second
  (issue #72). Reading what plays stops after a minute in which no theme reads it, and with it
  Windows let go of the code behind the media controls, which the next start still called.
  That code is kept now for as long as the app runs.
- **The light under Lumen v2, Arena v2 and Encore v2 is smooth.** Its faint glow showed as
  rings of steps across the panel, a level of brightness each, their edges jagged in steps of
  eight pixels, and the panel's video made them stand out more. The light is now worked out in
  sixteenths of a level and made whole levels only pixel by pixel, through a fine pattern that
  stays the same from frame to frame: a step becomes a fade. A frame that does not change
  stays the same to the bit, and the panel's video needs fewer bits for the light, not more.
- **Dell's fans where Dell Command | Monitor answers administrators only.** On many Dell PCs
  it tells its fans and temperatures to an administrator alone, and Libre Panel, which runs
  without those rights, got "access denied" and showed no `fan.dell.*` reading (issue #54).
  There the sensor service, which the setup or *Unlock all sensors* sets up, now asks it for
  Libre Panel, and the log says so. The sensor service only reads, as before.
- **Dell's fans: what the source reads, in the log.** With *Dell fans* on, the log says what
  Dell Command | Monitor gives, each reading by its name (`fan.dell.processor_fan`), and again
  when that changes; or why it gives none: no sensor at all, or the sensors there are with what
  they are. Until now it said nothing where Dell Command | Monitor answered without a fan, and
  an owner had no way to find the names (issue #54). Its sensors are also asked the way Windows
  wants for a program that acts on the caller's behalf, for the rows as for the connection.
- **Videos in Design.** Design, the theme library and a shared theme's picture drew no theme
  with a video and said "not drawn: videos without ffmpeg", although the panel played it
  (issue #67): they never looked for ffmpeg, which the downloads carry. They find it as the
  panel does now, and a video's first frame is read once, not again for each picture. Where
  there is no ffmpeg at all, a theme shows without its videos, with the reason in the log, as
  until 0.8 (0.9 did not draw such a theme at all).
- **A MAJESTY 9.16" that goes dark by itself comes back by itself.** Now and then the MAJESTY
  (and the Jungle Leopard / TZMRIT 9.16" on its firmware) turned its backlight off while it
  was shown pictures, until a change of the brightness set it up again (issue #54). Its owner
  caught what it says at that moment (`FF`): Libre Panel opens it again then, as the change of
  brightness did, also while the theme stands still; on a port at most once a minute, with a
  line in the log each time.
- **The strip a panel's frame hides, in Design, is the one of the panel the theme shows on.**
  A theme made for the 9.2" bar showed the 9.2"'s hidden top as hidden while it ran on a
  MAJESTY, which shows all of it (issue #54); a theme of another size shows the strip of the
  panel it runs on, scaled onto it.
- **The Lian Li Universal Screen 8.8"'s clock when the PC is off** counted up from 00:00
  (issue #65): Libre Panel never told the panel the time. It now tells it each time it opens
  the panel, as L-Connect does (SetClock with mode 2: the clock is set, and the panel's own
  choice whether it shows a clock stays as it is; nothing is saved in the panel). Where the
  panel does not answer, it opens as before. Not yet tried on a panel: if you have one, how it
  went is welcome in issue #65.

**Changed**
- **The Thermalright Trofeo Vision 9.16" is supported**: it "worked perfectly right out of the
  box" with 0.9.5, its owner's report in issue #54.

## 0.9.6rc1 — 2026-11-24

A candidate for 0.9.6 with one change, to try on a Lian Li Universal Screen 8.8": its clock
when the PC is off shows the time. Everything else is 0.9.5.

**Fixed**
- **The Lian Li Universal Screen 8.8"'s clock when the PC is off** counted up from 00:00
  (issue #65): Libre Panel never told the panel the time. It now tells it each time it opens
  the panel, as L-Connect does (SetClock with mode 2: the clock is set, and the panel's own
  choice whether it shows a clock stays as it is; nothing is saved in the panel). Where the
  panel does not answer, it opens as before. Not yet tried on a panel: if you have one, how it
  went is welcome in issue #65.

## 0.9.5 — 2026-11-24

Transitions that move across all your panels at once, among them the new Morph, Cascade, Comet
and Portal; light that moves on rings, graphs and the cover that plays; and Lumen, Arena and
Encore in a second version with a light that flows over the panels. Also new: the weather from
OpenWeatherMap, a model server of your own on the AI board, data amounts in MB, the light ring
of Lian Li's 8.8", and finer start screens.

![Morph: Lumen v2 gives way to Arena v2, and what both show flies to its new place and size: the time into the corner, the CPU and GPU rings over; then back](https://raw.githubusercontent.com/syntensa/libre-panel/v0.9.5/docs/media/morph.gif)

**New**
- **Transitions across all panels.** With more than one panel, a slide, the wipe, the line of
  light, the iris and the shatter run over all of them as over one screen. You can turn this off
  in *Settings → Transitions → Across the panels*.
- **Four new transitions.** *Morph*: what both screens show (the time, a ring, the cover, a
  game's logo) flies to its new place and size, even from one panel to the other. *Cascade*: the
  new screen's cards rise in one after another. *Comet*: a comet with a glowing tail flies
  across. *Portal*: a ring of light opens onto the new screen.
- **Moving light.** The end of a ring breathes in its colour, the newest point of a graph beats
  with each reading, the cover that plays glows in its own colours, a download shimmers, and the
  sun and moon glow softly. Each kind can be turned off in *Settings → Panel → Moving light*
  (`[shine]`). A calm panel shows none of it.
- **Lumen, Arena and Encore v2.** Soft pools of light drift across all your panels as one,
  warmer while the PC works; Encore's take the colours of the cover. Your own themes can use the
  same light with `background.field`.
- **Weather from OpenWeatherMap** as well as Open-Meteo (*Settings → Weather and place →
  Source*), with your own API key; a free one is enough. The readings are the same as
  Open-Meteo's, so every theme shows the weather alike.
- **A model server of your own on the AI board.** llama.cpp's server or Ollama, on this PC or
  another in your network (*Settings → AI activity → Model server*). It shows whether the server
  is working or idle, its model, and the tokens of the day. The server is asked only while a
  theme shows it. In the AI module, choose *Local model*. So far it has been tested against
  stand-in servers only.
- **Data amounts in MB.** *Settings → Panel → Amounts of data* shows network speed, graphics
  memory and drive rates in MB on every screen. Themes can ask for MB with `{value:mb}`, and for
  a short count (`48.2k`) with `{value:count}`.
- **The light ring of the Lian Li Universal Screen 8.8"** (*Settings → Services → Light ring*):
  one colour, breathing, a rainbow, a running light, or colours that follow a reading. It is
  written from immortalbob's protocol reference and not yet tried on a ring.
- **Dell's fans** through Dell Command | Monitor (*Settings → Sensors*, Windows), for Dell PCs
  that show their fans to no other program. It is not yet tried on a Dell.
- **Start screens on more panels.** The 8.8" gets start screens with the 9.2"'s room. The
  family's other panels (1.6" to 8", and JONSBO's TF3 pump screen) can try one at their owner's
  own risk, with a form to share how it went.
- **Plugins:** a plugin's display driver can now drive a panel, and plugins installed with pip
  or pipx start the plugin host.
- **Smaller additions:** the language chosen in the Windows setup becomes the app's, and a
  shared community theme can replace an older version of itself.

**Changed**
- **Finer start screens in the same room.** The logo tries every JPEG quality from 95 down, and a
  clip's quality goes in quarter steps. Logos are up to 0.8 dB finer and clips up to 0.4 dB
  finer. No file is coarser than in 0.9.4, and none needs more room. Before the release it ran
  on the same 9.2" (mounted on end) and 12.3" as 0.9.4's run: written, written again, a smaller
  clip over a larger one, the factory logo brought back, and both panels started with what was
  written.
- **The JONSBO DS916 and the Lian Li Universal Screen 8.8" are supported**, as their owners
  report (issue #64 for the DS916).
- **pip and pipx install the Rust app**, the same app as the downloads, from the release's wheel
  for Linux or Windows. The Python app is gone from the repository. Python plugins run as
  before, through the plugin host.
- **Less work for the same pictures.** Transitions take a half to a sixteenth of the work they
  took. A cover's colour is worked out once per picture, not on every frame, and a frame no
  longer keeps pictures alive that have changed. Measured on a 12.3" at 25 fps, Lumen now takes
  21 % of a CPU core with its light, where 0.9.4 took 24 % without it.
- **Smooth light stays smooth in video mode**, instead of moving in visible steps.
- **The plugin host is leaner:** it shares Libre Panel's files instead of keeping its own copy
  (12.5 MB less to download), and it loads a third of what it did.
- **The format field in Design** says what each format gives, and links to the full list.
- **Issue 52, concluded:** what the rescue command found on that 9.2" is in the
  [protocol notes](docs/protocol/turzx-usb.md#what-goes-on-a-panel), and the guide says how to
  read the command's last line when a panel takes nothing.

**Fixed**
- **The frame rate in games with an anti-cheat** no longer drops to "No game running" for a few
  seconds (issue #62). The log now also says when PresentMon ends and starts again.
- **JONSBO DS339:** it starts on Windows again (issue #59), and it counts as connected while it
  shows the theme.
- **Diagnose tests every kind of panel the app shows on** (issues #60 and #64). Where a
  screen stays black, the panel test tries the other JPEG layout.
- **The MAJESTY 9.16" is named as itself** (issue #54), and *Settings → Panel* finds a panel
  while the app shows on it.
- **"Energy this month"** counts the whole month again, not only today.
- **Design:** a module whose service is off now says so and offers to turn the service on.
  Sensors of your own sources show in the picture, and the tabs no longer jump.
- **On the panel:** a number gliding to a new reading no longer stalls on the way, and a calm
  panel (`[device] motion`) stays calm.
- **The app's window** no longer says "Libre Panel does not answer" while a sensor is slow.
- **Start's news items** offer to write the start screen upright again only on panels whose
  start screen is written.
- **Settings → Panel** asks how the panel is mounted only where a screen has a version for
  it, as Start does. On a 3.5" the choice did nothing: its screens are each made one way, such
  as *Column* upright and *Libre Default* on its side (issue #54).
- **Settings → More panels:** a picture across the panels chosen right after *Line them up
  again* now covers them.
- **Windows: no PresentMon error when the PC shuts down.** While Windows ends the session,
  Libre Panel no longer starts PresentMon again, nor runs it to end its recording.
- **Report a panel names the panel the app shows on** (issue #64). A panel on a COM port that
  the app holds said "Panel found: none". `libre-panel doctor` also names the model of a port it
  cannot open, and gives the port's error only once.
- **Linux:** time zones such as `TZ=EST5EDT` that have no zone file are understood again.
- **Plugins:** `libre_panel.clock()` is the app's clock again, as PLUGINS.md promises.
- **Windows:** the app's folders and tools are shown without the `\\?\` prefix of Windows' long
  paths.

## 0.9.5rc4 — 2026-11-22

The fourth candidate for 0.9.5, and the first that is public: everything of 0.9.5rc3 below
(the weather from OpenWeatherMap, transitions that move over all the panels at once with
Morph among them, light that moves, and Lumen, Arena and Encore in a second version), and now
the light ring round Lian Li's Universal Screen 8.8", which is supported. Everything of the
candidates before it stays: start screens made finer, and written to more panels. They go to
a panel as 0.9.4 sends them, checked before and after; the finer files are run on a 9.2" and
a 12.3" before this is 0.9.5, which has not been done yet.

**New**
- **The light ring of Lian Li's Universal Screen 8.8".** *Settings → Services → Light ring*
  lights the 60 LEDs round the screen: in one colour, breathing, as a rainbow, as a light
  running round, or by a reading (green to red between two values you set, the processor's
  temperature for one), at the brightness and speed you choose, and the other way round if you
  like. What moves is sent 30 times a second, what stands still once and again every 5 seconds.
  Measured here: a frame of the rainbow takes about 2 µs to make, and the service took a quarter
  of a percent of one CPU core at 30 frames a second (the USB transfers to the ring not
  counted). Close L-Connect (and OpenRGB, if it drives the ring) while the service runs: one
  program at a time can hold the ring, and the service says so when another has it. Libre Panel
  sends the ring nothing but its colours and asks its firmware's version once: never a firmware
  command. On Linux, *Settings → Sensors → Set up sensors and panel access* lets you reach it
  without root (Start asks for it again where an earlier setup does not let you reach the
  ring). Not yet seen on the hardware: written from the
  [Lian Li Universal Screen 8.8" protocol reference](https://github.com/immortalbob/lian-li-universal-screen-protocol)
  by immortalbob (CC BY 4.0). Asked for by an owner in the TURZX forum.

**Changed**
- **The Lian Li Universal Screen 8.8" is supported**: it runs, and "works great", its owner's
  report in the TURZX forum.

**Fixed**
- *Settings → More panels*: a picture across the panels chosen right after *Line them up
  again* left the panels unplaced, so it covered none of them; they are placed in a row as the
  view shows them, as when the picture is chosen later.

## 0.9.5rc3 — 2026-11-22

The third candidate for 0.9.5: the weather from OpenWeatherMap, transitions that move over all
the panels at once (Morph among them), light that moves, and Lumen, Arena and Encore in a second
version. The JONSBO DS339 starts on Windows again, the MAJESTY 9.16" is named as itself, and
Diagnose tests panels on a serial port too. Everything of 0.9.5rc2 and 0.9.5rc1 below stays:
start screens made finer, and written to more panels. They go to a panel as 0.9.4 sends them,
checked before and after; the finer files are run on a 9.2" and a 12.3" before this is 0.9.5,
which has not been done yet.

**New**
- **The weather from OpenWeatherMap.** *Settings → Weather and place → Source*: Open-Meteo as
  before, or OpenWeatherMap with an API key of your own (a free one is enough). Its weather comes
  as the same readings as Open-Meteo's, in the same units and with the same symbols and words,
  so every theme shows it alike. Any key gets the present weather and the forecast in 3-hour
  steps (the hours between drawn from them, the days it holds whole, no rain of the next two
  hours); a key with One Call 3.0 gets the hours, seven days and that rain as Open-Meteo gives
  them, which Libre Panel tries first. The key stays in config.toml: the app's page is told only
  that there is one, and no log line has it.
- **One move over all the panels.** With more than one panel, a slide, the wipe and the line
  of light now go over all of them as over one screen where they all change at once: a scene
  put on or off, a game, music or the PC at rest coming or going, and **▶** in *Settings →
  Transitions*. The new screen pushes in on one panel and runs on through the gap into the
  next, a soft shadow at its edge; the line of light crosses them all. The panels stand as
  *Settings → More panels* shows them and begin from one moment, 0.8 s after the change (0.4 s
  after **▶**). *Settings → Transitions → Across the panels* (`[transitions] canvas`) turns it
  off. The Rust app draws each frame of it bit for bit as Python does.
- **Three new transitions, and two more over all the panels.** *Cascade*: the ground changes,
  then the new screen's cards come in one after another, each rising and growing into its place,
  as a wave along the panels; the cards are taken from how a theme is drawn, so it works with
  any theme. *Comet*: a comet with a glowing tail and sparks flies across, from one panel into
  the next, and the new screen opens behind it. *Portal*: a ring of light opens from the middle
  and the new screen grows through it into its place. The iris and the shatter now go over all
  the panels too: the circle opens from the middle of all of them, the old screen's tiles fall
  one after another along them. On one panel by itself each plays on it alone, the iris and the
  shatter as before. The Rust app draws each frame bit for bit as Python does.
- **Morph.** A new transition: what the old screen and the new one both show (the time, a ring
  or a number of the same reading, the album cover, a game's logo, the moon) flies from its old
  place to its new one on a gentle arc, growing or shrinking to its new size and turning into
  its new look on the way, while the rest of the old screen fades out and the new one's comes
  in. Two screens with nothing alike simply fade. In the Rust app on a 12.3" with the demo's
  readings (Lumen to Arena, Arena to Lumen, Encore to Lumen), its first frame, which takes both
  screens apart, takes 13.5 to 17.7 ms, each frame after it 3.6 to 4.8 ms (the median). The Rust
  app draws it as Python does, to the bit but in the glow of a screen's rings and bars, which
  its renderer draws within a level: there a pixel now and then a level or two apart. Over all
  the panels a thing flies from the panel that showed it to the one that shows it now, through
  the gap between them: when music comes, Lumen's cover on the first panel flies to the
  companion's on the second. Shown with **▶**, it turns the screen into Arena's version of the
  theme (Arena's into Lumen's, any other into Lumen) and back, so that something flies.
- **Light that moves.** On a panel that moves, light now moves over what it shows: the end of
  a ring breathes in its colour and now and then a light runs along the ring (past 80 % its end
  glows wider); the newest point of a curve beats with each reading; while a track plays, its
  cover glows round about in its own colours, three bars dance after "Playing" and a light runs
  along its progress; a download's progress has a sheen, the faster the faster it loads; the
  sun on its way (by night the moon) glows softly and a glint runs along the day gone. Each kind
  can be turned off in *Settings → Panel → Moving light* (`[shine]`), a theme may show fewer
  (`animation.shine`), and a calm panel shows none. Each light is made once and only laid anew
  where it moves. Measured on a 12.3" at 25 fps with the demo's readings (the app and its
  engine, share of a core): Lumen 21 % with it, against 24 % before without it; Encore while
  music plays 10 % (6 % without it, 7 % before), as its bars and sheen ask for 25 pictures a
  second instead of 13. The Rust app draws every light bit for bit as Python does.

- **Lumen v2, Arena v2 and Encore v2.** The three screens over a light of their own: soft pools
  of light in their colours drift slowly across all your panels as one (each panel shows its part
  of it, where it stands in *Settings → More panels*), calm and cool at rest, warmer and brighter
  while the computer works. Encore v2's light takes the colours of the cover that plays, in place
  of the cover blurred behind the screen, and glides into a new track's colours over two seconds.
  Two switches on each: *The light flows* and *The light follows the load*. Every size and
  version the three have, the companions across and on end too; their cards a little more
  see-through, so the light shows. It moves only where the frames stream to the panel (the TURZX
  12.3" and 9.2" in video mode), 6.25 steps a second; on a panel sent a whole picture at each
  change it stands and takes each reading's load. The app makes the light at an eighth of the
  panel and the engine draws it up and lays the screen in front of it once: measured on the
  12.3" (Lumen, readings moving), the engine's time a frame is 6.2 ms with the light at rest and
  7.2 under full load, against 3.8 without a light. Themes of your own get it with
  `background.field` ([Themes](docs/THEMES.md)). The Rust app draws it bit for bit as Python
  does.

- **Dell's fans.** Many Dell PCs show their fans to no other program, LibreHardwareMonitor
  included. Where Dell Command | Monitor is installed, the new *Dell fans* source (*Settings →
  Sensors*, Windows) reads the fans and temperatures it reports, as `fan.dell.<name>` and
  `temp.dell.<name>` ("Processor Fan" is `fan.dell.processor_fan`), so the fan widgets, fan
  lists and any other widget show them. Asked of a Dell owner; not yet tried on a Dell PC here.
- **The Windows setup's language is the app's.** The language chosen in the setup only applied
  to the setup; the app followed Windows' language until one was picked in *Settings → Start
  and system → Language*. On a new install where the language chosen is not the one the setup
  offered (Windows' own, else English), the app now speaks it too; a language chosen in the
  app is kept, and an update leaves it as it is. `libre-panel config language de` sets it from
  a terminal (without a language: which it is and what the app speaks).
- **A new version of a community theme takes the old one's place.** The *Share a theme* form
  has a *Replaces* field: the name of a listed theme, as the list shows it. Its pull request
  then puts the new version in that theme's folder and entry, where it was in the list, instead
  of adding it beside it, and says which theme it replaces, so that the one who looks at it
  makes sure it is the sharer's to replace.

**Changed**
- **The format field says what it takes.** Design's hint under a reading's format only showed
  examples; it now says that this is Python's format syntax, what `{value}`, `{unit}`,
  `{label}`, `{value:.0f}`, `{value:.1f}` and `{value:bytes}/s` give, and links to the list of
  every format, in each of the app's languages.
- **Smooth light stays smooth in video mode.** x264 held a change of a level or two in a smooth
  light back until it was two or three, so a slowly changing light moved in visible steps. Its
  dead zones are smaller now (6 instead of 21 and 11): decoded again, Lumen with its light is
  0.20 levels from the frames drawn instead of 0.43 on the mean, Lumen and Arena as they are
  0.25 instead of 0.27 and 0.20 instead of 0.22, at 3 to 7 % more bits and the same time.
- **Transitions cost less in the Rust app, with the same pixels.** Counted per frame on a 12.3"
  panel (callgrind, the instructions of a transition's frames):
  - the glitch takes a sixteenth of what it did, as its colour bands now move a row at a time;
  - the shatter over the panels takes a third;
  - the tiles, the wipe and the iris take about half;
  - the comet takes 0.56 to 0.63 of what it did;
  - the cascade and the portal take three quarters;
  - a slide over the panels no longer copies both screens first.

  Under them, pasting through a mask works a row at a time, a picture of one colour is filled
  at once, and a turned picture is worked out four bands and four places at once where the
  processor has AVX2. Resizing is compiled for AVX2 too: a whole 12.3" picture takes 11.7
  instead of 13.3 ms. Every frame is still bit for bit what Python draws.
- **Less work and memory for what was there.** Found while measuring the light: the Rust app
  worked out a cover's colour (`@cover`, and a card's frame while a track plays) anew each time
  it drew, 0.7 ms each, where Python keeps it per picture; now it keeps it too (Encore without
  the light 4.7–6.5 % instead of 6.8–8.1 %, Lumen 19–20 % instead of 23–26 %). And where a
  part of a frame was laid again, what lay under it kept the pictures under it alive after
  they had changed, which only the region's own bytes were counted for: that goes with the
  frame now, in both apps (Orbit 87 instead of 91 MB, and 93 instead of 180 MB with the light).
- **The downloads carry Libre Panel's files once.** The plugin host (the program the app starts
  for Python plugins) had its own copy of the themes, fonts, translations and pictures; it now
  takes the app's, and its folder is 12.5 MB smaller (103.3 instead of 115.7 MB on Linux). In
  the repository these files are in `data`, which both apps read, and an install from it puts
  them in `share/libre-panel`; the version is set in `pyproject.toml` alone.
- **The plugin host loads a third of what it did.** The Rust app runs no Python itself; where
  plugins are installed, it starts a process of their own for them, the plugin host. That host
  loaded the Python app's renderer to draw a plugin's widget types and screen; it now draws
  them with what they need alone, and the app gives their pieces a widget's opacity, shadow
  and glow as it gives its own widgets (and keeps the result while the plugin draws the same
  piece). Over the plugin tests the host loaded 18 of Libre Panel's modules (6,536 lines)
  instead of 55 (30,277), and took 23–34 MB at its peak instead of 44–54 MB; the pixels are
  the same as before.
- **pip and pipx install the Rust app.** A release now carries two wheels, one for Linux
  (27.8 MB) and one for Windows (36.5 MB), with the app as its downloads carry it: its programs,
  the engine, Libre Panel's files, on Linux the libraries it draws with, on Windows the sensor
  service. The Python
  package in them is only the plugin host's. pipx installs them as any wheel (`pipx install
  "libre-panel @ <the wheel's link>"`), and the app's update card shows that command with the
  new version's wheel. Until now pip and pipx installed the Python app.

**Fixed**
- **"Energy this month" is the month's again.** The background app started its services before
  it told them where their files are: the power count found none of its totals as it
  started, so today and this month began at nothing at every start, and the month showed what
  today did; the memory and the cooling advice could not make their files at the first try.
  The services know their folder before any starts now. Where the memory runs, the power
  count also starts from what it recorded of today and of this month where that is more (as
  *Status → History* adds them up), so the month counts from its first day, the days before
  this version included.
- **The tabs stay where they are in every view.** Design and Look showed the theme's name
  between the brand and the tabs, so the tabs moved right on the way there and back on the way
  out, and the chosen tab's bolder name nudged the ones after it. The theme's name is now on the
  right, beside the panel chip and what acts on the theme, and a tab is as wide chosen or not.
  What gives way in a narrow window is on the right of the tabs, and below 1210 px the brand is
  its icon in every view; only where that is not enough (two panels and a long theme name) do
  the tabs come closer, then in every view alike. A theme's name longer than the header
  gives any name no longer folds the whole header at every width; its tooltip has it whole.
- **A module whose service is off says so in Design.** Power use, Timer, AI activity and the
  Download card show what their service reports, and every service is off until it is switched
  on; Design's picture then showed sample values, while the panel showed nothing there. The
  module now says that its service is off and turns it on with one click.
- **Design's picture shows a sensor of your own source.** A fan of a JSON file named in a
  list's *Which fans* was on the panel and on Start, but not in Design's picture: that picture
  takes the demo's sample readings, which cannot know such a sensor. Where the background app
  runs, a sensor the theme names (whole, or by a pattern the samples do not answer) that the
  samples lack now shows the panel's reading. Nothing is started for it.
- **A number gliding to a new reading no longer stands still on the way.** Where its glide first
  ran away from the reading, or past it, the number was taken as already there and showed the
  value of a moment before while its ring or bar went on. It follows its glide now, in both
  apps.
- **The Rust app keeps a calm panel calm** (`[device] motion`, the older USB serial panels by
  themselves), as the Python app does: nothing glides, turns or breathes on it.
- **The JONSBO DS339 is said to be connected while it shows the panel's theme** (its owner's
  report). *Settings → Panel*, the overview and *Status → Diagnose* said "not connected": the
  search never finds a USB display chip by itself, as USB-to-HDMI adapters have the same one.
  Chosen by hand, the DS339 (and the VMAX 4.6") now counts as there while its USB ids are on the
  bus, nothing of it opened; and any panel counts as connected while the app's frames go to it,
  whatever the search finds.
- **The JONSBO DS339 starts on Windows again** (issue #59). It stopped at once with "invalid or
  unsupported argument": a setting for the display chip went out through whichever of its two
  USB interfaces came first, and Windows takes one only through the interface it is for. Each
  now goes through its own, and one for an interface that is not claimed is refused with a
  reason.
- **Diagnose tests every kind of panel the app shows on** (issue #60). The Rust app's panel
  test opened only TURZX USB panels and the Hongtai family: a Turing 3.5" on a serial port, a
  DS339 or a BeadaPanel came out as "panel: none found" while it showed the theme. It now finds
  and opens the panel as the app does, the model config.toml names or any panel there is, and
  where one is there and does not open, it says why.
- **The MAJESTY 9.16" is named as itself** (issue #54). It is in the catalogue now: the header
  named it "Turing 9.2"" (the first panel's state gave no model, so the theme's size chose
  one), *Settings → Panel* said "No panel found" while it showed the theme, and plugging it in
  made a message about a USB device. The header names the first panel by its model, as it names
  those beside it, and *Settings → Panel* counts a panel as found while the app shows on it:
  a panel on a serial port that the app has open was "No panel found" too (issue #60), and
  the page no longer asks which panel that port is while the app shows on it.
- **What the MAJESTY and the Hongtai screens send by themselves is read and said in the log.**
  The driver asked them nothing while it sent pictures and never read what came back; it now
  reads it as it comes (so it never fills the port), counts their frames, writes each new kind
  to the log once with its first bytes, and when the panel is let go, how many of each came.
- **The app's state answers while a reading takes long.** The window asks for it every two
  seconds; it waited for the sensors while they were read, and said "Libre Panel does not
  answer" while one hung. It no longer waits.

## 0.9.5rc2 — 2026-11-17

The second candidate for 0.9.5: start screens on the family's other panels, for whoever wants
to try them. Everything of 0.9.5rc1 below stays.

**Changed**
- **Try the start screen on a panel no one has tried.** The family's other panels (the 1.6" to
  the 8", and the screen on JONSBO's TF3-360SC pump) were not written to, since how much room
  they have is not known. Now *Put on the panel* is there too, and first says plainly what
  happened to the 9.2" of [#52](https://github.com/syntensa/libre-panel/issues/52): files that
  left it no room stopped it from starting, and nothing sent from the PC reached it again. It
  writes only on *Write at my own risk*, each time, with the 9.2"'s room by the pixels and every
  check of 0.9.4. Afterwards the card asks you to switch the PC fully off and on and to **share
  how it went**, also if it did not work: *Share how it went* opens an issue form with the
  model, the version, the look and what was written filled in. A model whose report says it
  worked is written to without the question from the next version on. A look whose files would
  be too fine for such a panel's room is not offered there, as Levels is offered nowhere:
  measured for each model, both ways mounted, that is Aurora on the 1.6" to the 4.6" and the
  pump screen, Pulse on the 4.6" and Circuit on the 1.6".
- **The 8.8"** asks to share how it went as well, since this candidate is the first to write
  to one.

## 0.9.5rc1 — 2026-11-17

The candidate for 0.9.5: start screens for the 8.8", and finer start screens in the same room
on every panel. It is run on a 9.2" and a 12.3" before it is 0.9.5, and goes to an 8.8" where
an owner of one tries it.

**Changed**
- **Start screens on the 8.8"**, the 9.2"'s sibling: its maker sells the two as one, with the
  same framebuffer (480×1920), and the panel's own start screen was first read from the
  8.8"'s firmware. It gets the 9.2"'s room, 480,000 bytes for both files, and every check
  0.9.4 brought. This candidate is the first to write to one: if you have an 8.8", how it went
  is welcome in an issue.
- **Finer start screens, in the same room.** The boot logo now tries every whole JPEG quality
  from 95 down, not only 95, 92, 90 and 88: the default look's logo is 94 where it was 92,
  0.7 to 0.8 dB finer on either panel, and eight more logos are 0.2 to 0.6 dB finer. The
  clip's crf goes on in quarter steps where a whole step left room (up to 13 % of it):
  thirteen of the sixteen clips that were not at crf 20 are up to 0.4 dB finer, among them
  Aurora's on a panel mounted on end, 47.2 dB on the 9.2" where 0.9.4's had 46.8 (47.75 and
  47.4 on the 12.3"). No file is coarser than in 0.9.4, and none goes past its room: the
  quarters are tried on the encoder at hand. A clip takes a few seconds more to write: its
  three quarters are made at once.
- **The news on Start** offer to write the start screen upright again only where the panel's
  start screen is written (they asked owners of the family's other panels too).
- **Issue 52, concluded**: what the rescue command found on that 9.2" is in the
  [protocol notes](docs/protocol/turzx-usb.md#what-goes-on-a-panel). In ten minutes it came
  81 times and its port took nothing, where a sound 9.2" takes the first packet 0.32 s after
  it comes: its program never reads its USB port before it starts again, so nothing a PC
  sends reaches it. The guide says how to read the command's last line when that is so.

**Fixed**
- **A time zone of summer time without its rules** on Linux, such as `TZ=EST5EDT` where no
  zone file has that name (newer systems keep the old names in a package of their own): the
  app reads it as the C library does, by the United States' rules where there is no
  `posixrules` file. Before, it did not know the computer's zone there, and left out what
  needs it: another place's time, the globe, slideshows by the clock.

## 0.9.4 — 2026-11-17

Start screens are written to the panel again, on the 9.2" and the 12.3", into a room that is
known to be there, and it was run on both panels before this release. Coming from 0.8?
Everything 0.9 brought follows below: a third less memory, up to 38 % less processor and a
quicker start, with the same pictures on the panel, pixel for pixel.

**Changed**
- **Start screens are written again, to the 9.2" and the 12.3"** (off since 0.9.2,
  [#52](https://github.com/syntensa/libre-panel/issues/52)). The 9.2" that has kept restarting
  had run out of room for these files: it held about 718,000 bytes of them, and since 0.7.9
  Libre Panel made them "as fine as fits in 1 MiB", which is the most the command takes and
  not what a panel holds: 615,000 to 875,000 bytes for most looks on a 9.2" (Circuit's clip
  alone 715,000 at a fineness nobody sees; one step coarser it is 395,000), 643,000 to
  1,150,000 on a 12.3". Now:
  - **A panel gets what is known to fit.** The clip and the logo together are at most 480,000
    bytes on the 9.2", two thirds of what that panel held, and 650,000 on the 12.3", four
    fifths of what one has held for weeks. The looks come to 401,000 to 454,000 and 537,000
    to 634,000 bytes, whichever way the panel is mounted (Dark: 59,000 and 96,000).
  - **They look as they did, with one exception.** Against 0.9.0's files, measured for a
    panel that lies and for one on end, the clips are at most 1.8 dB apart, at 49.7 dB or
    better, and the boot logos at most 2.5 dB, at 45.5 dB or better. Side by side, their dark
    areas brightened fourfold, the old and the new are hard to tell apart (the faintest stars
    of Night are a little softer). The exception is Aurora's clip on a panel mounted on end,
    which takes the coarsest step there is: 46.8 dB on the 9.2" where 0.9.0's had 49.6, and
    47.4 on the 12.3" (49.2). Its finest rays are softer; 0.9.0's file for it was 797,000
    bytes. Nothing is made coarser than that. **Levels**, whose thousands of small lights
    took 1.4 MB on a 9.2", is therefore not written; the card says so before you ask for it.
  - **Asked before.** The sizes of both files on the panel are read first. A file larger than
    the one it replaces is not sent where both would be more than that room: a panel that
    holds a 700 KB clip of 0.9.0 gets its clip anew, smaller, before a logo goes beside it.
  - **Checked after.** A file the panel did not take is said to be not taken, also where the
    old one has the new one's size: the time it took is looked at (that 9.2" wrote 700 KB in
    1.2 to 2.9 s and turned them down in 30 to 50 ms; five times a clip was called written
    that was not). Nothing more is sent then: no clip played, no setting saved.
  - **Never left full.** A file that ends early is taken off again at once, and said. Nothing
    is ever deleted in order to write it a second time: that was 0.9.1.
  - **The family's other panels stay off**: how much room they have is not known.
  - **Run on both panels first**, as
    [what a panel keeps](docs/RELEASING.md#what-a-panel-keeps-tried-on-the-panel-first) now
    has to be: on a 9.2" (firmware `turzx_0001_0015`, mounted on end) and a 12.3"
    (`turzx_0001_0026`), on Windows. Clips and boot logos went over larger files, smaller
    ones, ones of their own size and none; the boot logo was taken off and written again;
    both panels were unplugged and started with what was written. Ten writes, and after each
    the panel said the size that was sent. The panels answered after 48 ms to 1.8 s: the
    quickest ran at under a quarter of the rate from which an answer counts as no write, and
    the two that went over a file of their own size were taken as written. What a sound panel
    cannot show was not tried on one: a file that ends early, and a panel that takes none.
- ***What is on the panel*** says when its files are larger than Libre Panel writes now (files
  of 0.7.9 to 0.9.1): they can stay, and written again they become smaller.
- **A sound 9.2" answered 0.42 s after it came**, measured again with 0.9.3, which sends the
  sync anew 100 ms after one that came back: the port took the first at 0.32 s and sent it
  back unread, and the second was answered. The 0.66 s in 0.9.3's notes came from 0.9.2,
  whose second sync only went out at 0.61 s. So a sound panel loses what it is sent in about
  its first third of a second, not two thirds, and fewer still of the thirteen syncs the
  panel of issue 52 left unanswered can be put down to that.

## 0.9.3 — 2026-11-16

A hotfix for 0.9.2: `libre-panel start-screen`, the command for a panel that keeps
restarting, now copes with how a 9.2" starts, measured on a sound one. And three things an
owner asked for: the JONSBO DS339's driver on Windows, the WeAct 0.96" confirmed, the
brightness in steps of 1 %. Coming from 0.8? Everything 0.9 brought follows below: a third
less memory, up to 38 % less processor and a quicker start, with the same pictures on the
panel, pixel for pixel.

**Fixed**
- **`libre-panel start-screen` took a starting panel's echo for an answer.** A sound 9.2"
  (the firmware of the panel of issue 52), plugged in while the command waited, showed how
  such a panel starts: its port takes nothing for 0.3 s, then sends back what it gets in
  pieces that are no reply (it is open, and the panel's program has not set it up yet), and
  the panel answers from 0.66 s on, each command within 2 to 3 ms. 0.9.2 counted those
  pieces as answers: a panel that never answers would have filled the screen with them,
  would not have been said to answer nothing, and a look at it could have ended with
  "done". They are no answer now, told once each time the panel comes (how much, and how it
  begins), and the last line says what the panel's port did: whether it took what was sent,
  and whether it sent it back unread.
- **The sync is the first thing sent each time the panel comes**, again every 300 ms while
  it is unanswered and 100 ms after one that came back. 0.9.2 sent a step that was still
  open first when the panel came again: into the port's echo, where it is lost. A step
  follows the sync's answer.
- **What the app's thirteen syncs say.** By its log the panel of issue 52 answered none of
  them, each sent once. One sync in a starting panel's first two thirds of a second is lost
  on a sound panel too, so that is less than it looked, and more than nothing: thirteen in a
  row are not lost that way on a panel that answers through its two seconds. The chance is
  small still; the command now tells how far that panel's port gets.

**Added**
- **The JONSBO DS339 runs, and says which driver it needs on Windows** (its owner's report,
  [#46](https://github.com/syntensa/libre-panel/issues/46)). Libre Panel 0.9 talks to USB
  devices through WinUSB alone, and the DS339 comes without it: "incompatible driver is
  installed for this interface". Both of its interfaces take WinUSB once with Zadig; the
  error now says so, and [the hardware guide](docs/HARDWARE.md#jonsbo-ds916-and-ds339) has
  the steps.
- **The WeAct Display FS 0.96" is confirmed**: pictures and brightness, by the same owner.

**Changed**
- **The brightness in steps of 1 %** (it was 5): the panel's, the one at night and while
  you are away, and a second panel's own or its difference to the first.

## 0.9.2 — 2026-11-15

A hotfix for 0.9.1: one 9.2" has kept restarting since its start screen was written with
0.9.1. Its log shows that the panel had run out of room for these files and that 0.9.1
forced the clip in. **Libre Panel writes no start screen for now**, and has a command for a
panel in that state. Coming from 0.8? Everything 0.9 brought follows below: a
third less memory, up to 38 % less processor and a quicker start, with the same pictures on
the panel, pixel for pixel.

**Fixed**
- **No file is written to a panel.** A TURZX USB panel keeps its boot logo and standby clip
  where its own settings are, and on one 9.2" the room there ran out: a boot logo ended at
  16,384 bytes, later files were not taken at all, and Libre Panel read that as "the panel
  kept the file it had". 0.9.1 deleted that file and wrote the clip again; the panel said
  it had all 706,912 bytes, its settings were saved, and it has not got through a start
  since: on USB for two seconds and gone again, without end. On other panels, a 9.2" and a
  12.3" among them, the same files have been written for months without trouble. What is
  different on that panel is not known yet, and a panel cannot be asked how much room it
  has: until Libre Panel can tell, *Put on the panel* is switched off. What is on the panel
  can still be asked, and the boot logo taken off.
- **Nothing on the panel is deleted to be written again**, as 0.9.1 did.

**Added**
- **`libre-panel start-screen`, for a panel that keeps restarting.** With the app quit,
  `libre-panel start-screen remove-clip --wait` waits for the panel and, the moment it is on
  the USB, stops the clip it may be playing, takes the clip off and checks that it is
  off. `remove-logo` takes the boot logo off, `default-start` saves the panel's settings
  with the start as it came, `factory` does all three, and without a word it says what the
  panel holds. Each line says the milliseconds since the panel came, a step the panel
  accepted is not sent again the next time it comes, and nothing is written to the panel's
  files. The steps go to the Turing 9.2" alone, the panel they were seen to work on, and
  only after it has answered as a TURZX panel does; another TURZX panel on the same PC is
  told and sent nothing (`--model` names the panel to look at). It is tried on a simulated
  panel only, and the chance is small: by its log, that panel answered the app nothing
  after it began to restart. The command is there the moment the panel comes, goes on
  until its time is over and says to the millisecond how far each coming gets.

## 0.9.1 — 2026-11-14

A hotfix for 0.9.0, Libre Panel rewritten in Rust: a standby clip the panel kept in place of the
new one is written again now. Coming from 0.8? Everything 0.9.0 brought follows below: a third
less memory, up to 38 % less processor and a quicker start, with the same pictures on the panel,
pixel for pixel.

**Fixed**
- **A standby clip the panel kept in place of the new one is written again** (taken back in
  0.9.2). A 9.2" mounted upside down kept the upright Circuit clip it had when the one turned
  round came, 5 KB larger, and the start screen stopped with "the panel has 701830 bytes of
  it, not 706912". It seems to write a file anew only where there is room for both at once.
  Where the panel keeps the file it had, Libre Panel now takes that one away and writes the
  new one again.
- **The start screen's files to keep are turned round too** on a panel mounted upside down,
  as they are written to it (the JPEG and the H.264 were upright).

## 0.9.0 — 2026-11-14

> *"Just rewrite it in Rust!"* — the internet's oldest joke.
>
> Well, we're not joking. Here it is: **Libre Panel, fully rewritten in Rust.**

The drawing, the drivers of all 54 panel models, the sensors, the services, the app's server,
its window and tray: some 200,000 lines of Rust in all. Your panel shows the same pictures,
pixel for pixel; your PC does a lot less for them. Settings and themes carry over as they are.

**Lighter, and measured.** The 12.3" at 25 fps through Libre Panel's engine, app and engine
together (processor in % of one core, private memory; the demo's readings, a minute each, in
turn on the same Linux machine; the simulated panel counted in neither):

| 12.3", 25 fps | 0.8.0 | 0.9.0 | saved |
|---|---|---|---|
| Lumen | 32–36 %, 145–156 MB | **21–23 %, 104 MB** | 34 % CPU, 30 % RAM |
| Arena | 37–38 %, 147–150 MB | **30–33 %, 99 MB** | 17 % CPU, 34 % RAM |
| Encore | 12 %, 134 MB | **7 %, 92–94 MB** | 38 % CPU, 31 % RAM |

- **About a third less memory** in every theme, **up to 38 % less processor**. (What 0.8
  already drew in Pillow's C code, such as Arena's large frame-rate graph, costs about what it
  did.)
- **Starts faster**: the first picture is on the panel 0.4 to 1.0 s after the start, instead of
  0.7 to 2.0 s.
- **Cleaner video for less work**: x264 takes 2.7 to 2.9 ms for a frame of Lumen instead of 4.3
  to 4.7, and draws closer to the original (53.96 dB instead of 53.07, the largest error 15
  levels instead of 30).
- **Memory back when the window closes**: light mode is always on; a minute after the window
  closed, its memory goes back to the system (Lumen: about 150 MB open, 104 to 111 MB after).

**Proven, not promised.** The Python app stays in the repository as the reference: 525
comparison tests hold the new program against it with every change, on Linux, and most of them
on Windows too. Pillow's image operations match to the bit on thousands of random cases, and
each of the 99 built-in themes, still and moving, matches pixel for pixel (a glow to within one
level of light).

**New**
- The MAJESTY 9.16" (Hongtai `33C3:7792`, #40); the JONSBO DS339 without the purple flicker
  (#46); the Turing 12.3" fully verified, its video mode too (#45).
- Windows: the graphics card encodes where it is AMD's or NVIDIA's (*The engine's encoder*:
  *auto*); the sensor service is a small .NET program without Python (10 MB instead of 33).
- Start shows the panel's live picture (a click shows it large); *Live* is *Status* now.
- Plugins work as before, in a plugin host of their own that starts only where plugins are
  installed.
- `{value:bytes}` counts from the reading's own unit: a shared theme's memory reads "16.4 GB",
  not "16 B".

**Fixed**
- Long words keep to their place: Russian, Portuguese and Polish weekdays and months no longer
  run into the clock's seconds or out of their cards, and the moon's phase is named in full in
  every language.
- A text set smaller for its room keeps to it (with a letter spacing, or with letters from a
  second font, it stood a few pixels over).
- A graph of a rate (bytes a second, a fan's speed, watts) made in Design takes its own range,
  where 0 to 100 kept it full.
- A theme with an error in it is no longer said to be gone: what is wrong with it is said.

**Removed**
- Claude Code in the cloud (the relay through ntfy): AI activity shows Claude Code and Codex on
  this PC.

## 0.8.0 — 2026-11-05

Lighter on the PC, smoother on the panel, and made for every panel size.

**Highlights**
- **Far lighter on the PC.** Lumen on the 12.3" takes 60 % of a core instead of 157 %, and
  164 MB instead of 295. Libre Panel and its encoder together, at 25 frames a second (the
  processor in % of one core, the private memory as the Task Manager counts it; demo readings,
  measured on Linux, the same machine for both):

  | 12.3", 25 fps | 0.7.10 | 0.8.0 | 0.8.0 without the engine |
  |---|---|---|---|
  | Lumen | 157 %, 295 MB | **60 %, 164 MB** | 122 %, 225 MB |
  | Arena | 153 %, 257 MB | **68 %, 166 MB** | 122 %, 218 MB |
  | Encore | 99 %, 220 MB | **29 %, 150 MB** | 60 %, 199 MB |
  | Almanac | 102 %, 206 MB | **32 %, 126 MB** | 55 %, 181 MB |

  25 frames a second is the default now (0.7.10: 30), 24 while a game runs. A panel rests while
  nothing on it moves, and only what changed in a frame is converted and encoded.
- **Libre Panel's own engine, by default.** A native program (Rust) takes over the video of
  the TURZX panels: it encodes with x264 told which blocks stayed the same, composes the frames
  from the pieces Libre Panel draws (rings, graphs, fans, texts, bars and Terra's globe it makes
  itself) and sends each picture on its beat, within 0.5 ms instead of 6. The bit rate changes
  in the running stream. It comes with the downloads; where it is missing, stops before its
  first picture or crashes three times in ten minutes, x264 through ffmpeg takes over. Another
  encoder: *Settings → Panel → Fine-tuning for experiments → Encoder*. On Windows the graphics
  card can encode inside the engine (*The engine's encoder*, an experiment).
- **Every screen made for every panel.** Libre Panel's screens are laid out for all 28 panel
  sizes it drives, from the 0.96" to the 12.3". Your own themes can get a version for each size
  (*Design*, the theme's menu → *Every panel size*).
- **Terra: the earth as it is now.** A new screen, module and card: the globe lit where the sun
  stands this minute, the cities' lights at night, the clouds and your place.
- **A cleaner picture.** Gradients and glows without bands; new weather symbols; Lumen's weather
  card shows the sun's way, its network card the connection (LAN or Wi-Fi with speed and
  signal), and Lumen how long the PC has been on.

**New**
- *Light colours* for a white PC (*Settings → Panel → Colours*).
- *Card opacity*: cards let the background through a little (40 to 100 %).
- Graphs that take a step at each reading instead of scrolling (*Settings → Panel → Graphs*).
- A second panel keeps the theme chosen for it, in a look of its own.
- HWiNFO as a sensor source (Windows).
- Sensors listed by device and put on the panel in one click; Thermal Grizzly's WireView
  Pro II (the cable's power, each pin's current).
- Arena: how long the game has run; its frame-rate graph from 0 to 175 fps.

**Better**
- Graphs grow their strip instead of drawing it anew: 5.6 instead of 27 ms (Lumen, 12.3").
- Lit rings take half the time for a new value, their light exactly in the groove.
- With the window closed, the caches keep only what the panel draws with.
- *Settings → Panel* shows first what sets a panel up; "Light mode" is now *Save memory with
  the window closed*.

**Fixed**
- The tray icon on Linux (X11) stayed away in about one start in 25, and Quit hung at times.
- A panel beside the first could stand still for good (Windows).
- The 9.2" on end showed its screens 9 px off the middle.
- A WireView Pro II was taken for a second graphics card.
- In the app: dialogs keep the cursor where you clicked, Design and Look show the panel that
  is connected, and a view that fails to open says so.

**Security**
- The Windows programs say who made them, start with a loader built for Libre Panel and come
  with GitHub's signed attestation (`gh attestation verify FILE --repo syntensa/libre-panel`):
  fewer false alarms (Defender took 0.7.10's setup for a trojan).
- Started with administrator rights, Libre Panel loads LibreHardwareMonitor's libraries and
  writes the panel's picture file only where only administrators may write.

**Removed**
- The panel light, the depth dust and SPUR II's nine screens. Themes that use them load as
  before, without them.

## 0.7.10 — 2026-10-31

A hotfix for 0.7.9: Arena on the 12.3" runs smoothly, its frame rate graph without jumps. The
pieces the rings, the lists and the numbers glide with are built between the panel's frames, no
longer beside them, and on Windows Libre Panel and its encoder run above normal priority while
they drive a panel, so that a game takes less time from them.

**Fixed**
- **Arena on the 12.3" runs smoothly, its frame rate graph without jumps.** Every second, with
  each new reading, the rings, the lists and the numbers set off gliding at once, and the
  pieces they are drawn from were built in helper threads beside the frame under way. Python
  runs one thread at a time, so that frame waited for them: 45 to 60 ms instead of 20, once a
  second, and the graph, which moves with the time of each frame, stood still and then jumped.
  The helper threads now build in the gap between two frames (waiting for it at most 50 ms,
  so that they are never starved), and on Windows Libre Panel and its encoder for the panel's
  video run at *above normal* priority while they drive a panel (left alone if they were
  started higher, back to normal when they stop), so that a game, which keeps every core
  busy, takes less time from them. In 30 seconds of Arena on the 12.3" at 50 fps, frames came
  late 4 times instead of 32 with the computer idle; with every core busy, as in a game, and
  the priority raised, 12 times instead of 155, at 50 fps instead of 42, the longest frame
  46 ms instead of 114.

## 0.7.9 — 2026-10-30

The panel's own start screen comes in seven looks: Libre Panel's own, Aurora, Pulse, Circuit,
Night, Levels and Dark, for every TURZX USB panel's size, round and upright, each a boot logo and
a standby clip to choose on the card. And they look as they should on the 12.3": no bands in
their gradients, no blocks round them, and black where they are black.

![The 9.2-inch panel's own screens: the boot logo with the Libre Panel mark and name, the standby clip's light running out from the middle, then the clips of the other looks: an aurora, a heartbeat, traces into a chip, a night sky with the moon, an equaliser's bars, and a faint mark on black](https://raw.githubusercontent.com/syntensa/libre-panel/v0.7.9/docs/media/start-screen.gif)

**New**
- **The panel's start screen in seven looks** (*Settings → Panel → Start screen*). The boot
  logo and the standby clip came in Libre Panel's look alone; the card now offers seven, each
  as a small boot logo to choose from, for every USB panel's size, round and upright: Libre
  Panel's own; **Aurora**, curtains of light over a dark horizon whose rays shimmer;
  **Pulse**, a heartbeat on a monitor's grid with a light sweeping along it (on a bar on end
  several, one under the other); **Circuit**, traces running from both sides into a chip with
  the app's mark, light running along them; **Night**, a sky of stars that twinkle, a crescent
  moon and a glow low down; **Levels**, an equaliser's bars that rise and fall; and **Dark**,
  black with the mark faintly breathing, for a panel that should stay dark. As before, each clip moves only in brightness at fixed
  places, which the panel's uneven playback forgives, and loops without a seam. The look
  chosen is what both pictures show, what is downloaded and what is written.

**Fixed**
- **The start screen without bands and blocks, and black where it is black** (the 12.3" most
  of all). Its dark gradient spans a handful of levels across the panel: they showed as bands,
  the boot logo's JPEG (quality 88, a colour for every four pixels) added blocks at their
  edges, and a glow blurred in 8 bits ended in rings. The 9.2" and the 12.3" show every stream
  as full range, so the clip of limited range showed under a grey veil, its black at 16. Both
  pictures are now drawn in floating point and made 8 bits only at the end, with a dither of a
  level's worth; the boot logo is a JPEG of quality 95 with every pixel's colour (130 to
  550 KB on the 12.3"), and the clip is in full range on those panels (as `video_range`
  says) and as fine as fits in 1 MiB: crf 20, coarser in steps where a look moves everywhere,
  finer where it leaves room. The app shows the clips as animated WebP: as PNG, one whose
  light moves all over came to 14 MB.

## 0.7.8 — 2026-10-29

A hotfix for 0.7.7. The panel's own monitor is set up on Windows again: Libre Panel installs the
Virtual Display Driver itself, since winget's package of it is now the driver's control app
alone. And Arena's frame rate graph runs from 0, its top in steps of 30 fps that come at once:
a dip or a peak no longer sets its range gliding, and the graph is drawn anew half as often.

**Fixed**
- **The panel's own monitor is set up on Windows again** (the app's *Screen*). *Set it up*
  stopped with "the driver's settings cannot be read": winget's package of the Virtual Display
  Driver is now its control app alone, which installs the driver from its own window, so no
  driver came and its settings were nowhere. Setting it up now installs the driver itself, as
  the driver's own silent install does: its release's package and NefCon (MIT, which makes the
  device the driver is for), downloaded and checked against their SHA-256, the driver's signer
  trusted, its settings in `C:\VirtualDisplayDriver` with the panel's size among them, all in
  one step that Windows asks permission for once. A driver that is there without its settings
  gets its own, from its package. The control app winget put there can stay or go
  (`winget uninstall VirtualDrivers.Virtual-Display-Driver`); Libre Panel does not use it.
- **Arena's frame rate graph keeps its range, and asks less of the computer** (the 12.3" most
  of all). Its range went from the lowest frame rate in its window to the highest, with room
  around them, in steps of 30 fps: a frame that took long moved the bottom as it came into the
  window and again as it left it, 37 seconds later, and a new peak moved the top, each gliding
  there for seconds. While a range glides the graph is drawn anew ten times a second, on the
  12.3" at 35 ms or more a time beside the panel's frames. The graph now runs from 0: a dip
  shows as deep as it was and moves nothing. Its top goes to the next step of 30 fps when a
  peak needs it, there within a tenth of a second, and comes down only when the window has used
  less than 60 % of it for three seconds. With a game's frame rates as they come (scenes
  between 100 and 200 fps, short spikes, stutters, a loading screen) the 12.3"'s Arena was
  drawn anew 2.2 times a second instead of 4.2, and with every core of the processor busy, as
  in a game, a frame took a fifth less time.

## 0.7.7 — 2026-10-29

A panel can be a monitor: it shows one of your screens, a window, or a monitor of its own that
the desktop extends to, on Windows, on Linux with X11 and on Wayland (the app's *Screen*).
Lumen's cards can take turns, each for its minutes, and go from one to the next as you choose,
with more cards to choose from. Arena's frame rate graph shows every frame as measured instead
of a soft glide from second to second. RTSS gives the frame rates where it runs anyway,
PresentMon is a box of its own in the Windows setup, a module goes where you put it on a theme
without a grid, and the AI card says where the plan's usage comes from, or why it does not.

**New**
- **A panel as a monitor** (the app's *Screen*). A panel shows a screen of the computer
  instead of its theme, as it changes: one of your monitors, a part of one, a window, or a
  monitor of its own that the desktop extends to, where windows go as to any monitor. That
  one goes on the desktop as the panel starts showing it and off again as it stops.
  - **Windows**: monitors and windows through Windows.Graphics.Capture (ffmpeg 8.1's
    `gfxcapture`, the cursor with them), else GDI. The panel's own monitor comes from the
    Virtual Display Driver (open source, signed): *Set it up* installs it with winget and gives
    it the panel's size, and Windows asks for permission once.
  - **Linux on X11**: monitors and windows through `x11grab`; the panel's own monitor is room
    beyond the others, made a monitor with `xrandr --setmonitor`.
  - **Linux on Wayland**: GNOME shares a monitor, or makes the panel's own at its size,
    without asking (Mutter's screen cast); KDE and other desktops ask once in their
    screen-sharing dialog (a monitor, a window, or KDE's *New virtual output*, 1920 × 1080 until
    Plasma 6.8, cropped to the panel), and the choice is kept. The pictures come through
    PipeWire and GStreamer (`gst-launch-1.0` with its PipeWire plugin).
  - A TURZX panel in video mode gets the screen straight as its stream: one ffmpeg captures,
    fits and encodes it, nothing goes through Libre Panel; other panels get its newest
    picture each frame. A picture is about a tenth of a second old on a TURZX panel: for
    windows, chats and music, not for games. Notices and the alarm still show over it.
- **Game frame rates from RTSS**, an alternative to PresentMon on Windows (*Settings → Sensors →
  Game frame rate from RTSS*, off by default; discussion #32). Where RivaTuner Statistics
  Server runs anyway (alone or with MSI Afterburner), Libre Panel reads the frame rates it
  shares in its memory: no program started, no rights needed. The readings are PresentMon's
  (`game.fps`, the 1% lows, the frame time, the round's figures), from RTSS's samples of the
  last frame time; who holds the frame rate down stays PresentMon's. With both switched on,
  PresentMon's come first and RTSS's fill in where it has none.
- **PresentMon is a box of its own in the Windows setup** (checked). Left unchecked, the setup
  says before anything is installed what will not work without it (the frame rates, unless
  RTSS gives them, and in any case who holds them down and the round report's share of it),
  and *No* goes back to the boxes; it then leaves PresentMon out and gives no membership in
  Performance Log Users. Running the setup again with the box checked brings it back. Where
  RTSS is the frame rates' source, the overview no longer warns that PresentMon is off.

- **Cards in turn, and ways from one to the next** (Lumen's card slot, *Start → Cards on the
  panel*, also in *Look* and for a slot in Design). The cards can take turns as the screens of
  a sequence do: each for its minutes (5 by default, `cards = ["forecast for 10m", ...]`),
  then the next; a card with nothing to show is passed over, and one that runs out of it (the
  music stops) gives way at once (`card_order = "turns"`). Or, as before, the first with
  something to show is on show; a card that can never come there now says so. From one card to
  the next the slot goes as you choose (`card_transition`): the line of light as before, a
  fade, the new card pushing the old one out to the left or upwards, a beam of light that
  wipes across, at once, or a different one each time. More cards to choose from: the analog
  clock, the clock with the date, world clocks, the week's weather, the moon, sun and moon,
  the agenda and the network.

**Better**
- **Arena's frame rate graph shows every frame as measured** (on the 12.3" most of all). It drew
  the reading of the last second, once a second, gliding from one to the next: soft hills, no
  stutter between two readings, and a fill whose fade moved with the highest point of each new
  piece of the curve. PresentMon, RTSS and MangoHud now give the frame rate finely
  (`game.fps_trace`, 25 points a second, PresentMon's frames placed by their own times, not by
  when its lines came); the graph draws those points a pixel apart, a dip for a frame that took
  long, and shows them about a second and a half after they happened, so it moves on evenly
  and its newest end is never a guess. Its range goes in steps of 30 fps and changes seldom;
  the fill fades from the range's top.
- **Modules go where you put them** (#33). A theme without a grid of its own (Lumen on the round
  480 × 480, say) gave a module from the library one of four places: the automatic grid has
  cells of half the short side, whose corners a round panel cuts off. Its first module now
  brings a fine grid, 48 cells along the short side a pixel apart, as Lumen's big themes have,
  and a module goes anywhere on it (cell by cell with *View → Steps of the modules → fine*, or
  Alt while dragging). *Finer grid*, under the theme's *Grid of the modules*, splits the cells
  of a coarse grid (Contrast's 2 × 2) without moving a module.
- **Videos straight to the panel saves what it should** (`[video] direct`). Tried on the 12.3",
  Libre Panel took less of the processor and ffmpeg about as much more: the app's picture of
  the panel, at four frames a second, had ffmpeg decode every frame of the video a second time
  (a 1080p video of 60: half a core). It now decodes the video's keyframes alone for it (a
  fifteenth of that), each shown until the next; the panel's own stream is as before.
- **Where the plan's usage comes from, and why it does not**: the AI activity card in Settings
  says under Claude Code and Codex where their plan's usage last came from (the status line, or
  asked in the background) and how long ago, or why none came: no program on the PATH to ask, a
  Claude Code older than 2.1.293 (with its version), signed out, an account without the plan's
  limits, asking switched off. Claude Code's status line runs only in a terminal; the card says
  so where the desktop app or an editor is all that reports.

## 0.7.6 — 2026-10-28

The Player plays your videos, GIFs and pictures on a panel instead of its theme, and a video in
a theme plays smoothly: each frame at its moment, up to 60 a second, for half the work. Claude
Code in the cloud gets through to the panel at home, a video added in Design plays, and the
AppImage opens the app in a window of its own where the distribution has WebKitGTK. Claude
Code's AI card lists its other sessions and what today cost, and a notice can say when a session
waits for you. Slideshows play videos and GIFs to their end, at a speed of their own; the game
card shows the game's logo; a community theme made for another panel can be seen and installed
adapted to yours; and Waveshare's 2.8" as a USB display is verified.

**New**
- **The Player** (a tab of its own in the app). Your videos, GIFs and pictures on a panel instead
  of its theme, and the theme back when you stop. Drop files onto the library or add them with
  *Add files…* (a video of gigabytes too: it is written as it comes), or put them into the
  Player's folder yourself (*Open the folder*); each shows as a tile with a picture of it, and a
  click plays the library from there. While it plays the app shows the panel's own picture,
  where it stands with a slider that seeks, the one before, pause, the next and stop, and
  chooses how it fills the panel (to the edges or whole), what comes after the last (from the
  first, the same again, or the theme), how long a picture shows and a shuffled order; on
  several panels at once where you have them. A video plays as smoothly as a theme's (each
  frame at its moment, up to the panel's frames a second); notices and the alarm still go over
  it. Ctrl+K knows *Play in the Player*, *The next in the Player* and *Stop the Player*.
- **The AppImage opens the app in a window of its own** (#33). Its Python has no GTK, so it
  opened the browser; now the window runs in the system's Python, with the distribution's
  PyGObject and WebKitGTK (`python-gobject` and `webkit2gtk-4.1` on Arch and CachyOS,
  `python3-gi` and `gir1.2-webkit2-4.1` on Debian and Ubuntu), from Libre Panel's sources the
  AppImage and the Linux archive carry. Without those packages it opens the browser, as before.
  Libre Panel draws that window itself where pywebview is missing (gtk_window): the page's
  title, the question before closing with unsaved changes, saving an exported theme, links to
  other sites in the browser. `libre-panel window --check` says which way it would open.
- **Videos straight to the panel** (an experiment, *Settings → Panel*, `[video] direct`). A
  theme that is one video alone across a TURZX panel in video mode goes to it from its file:
  ffmpeg reads and encodes it in one, with the frames' own encoder and settings, instead of
  Libre Panel drawing each frame and ffmpeg encoding those, so it costs the processor less; the
  app's picture of the panel shows it at four frames a second meanwhile. As soon as anything
  else shows (a notice, a transition, the alarm's edge) the frames take over again, and a video
  ffmpeg cannot play from its file is drawn as before.
- **Picture quality for a USB display** (*Settings → Panel*, `[device] jpeg_quality`, #33).
  Waveshare's 2.8" takes each picture as a JPEG: 90 keeps its detail as before, 95 and 100
  keep finer detail at more bytes a picture. Libre Panel still drives the display no faster
  than it takes them.

**AI activity**
- **Several sessions at a glance.** Claude Code's own AI card lists its other sessions under
  the plan's limits where it has room (on the 12.3"), a line each with its sign, what it is
  called, its state (waiting for you in the warning colour) and since when; themes read them as
  `ai.<agent>.s1` to `.s3`, the one that counts first.
- **What today cost**: *Today $4.37* at the right of Claude Code's name, its sessions' costs by
  their status lines added up since midnight (`ai.claude.cost_today`, an estimate as Claude
  Code's own).
- **A notice when a session waits for you** (*Settings → Game mode and more → AI activity*, off
  by default): on the panel as a session begins to wait for your answer, with what it is
  called; not while the theme shows AI activity itself.

**Pictures that move**
- **Videos in a theme play smoothly** on a panel that is sent every frame (TURZX panels in
  video mode, USB displays; #33):
  - **Each frame at its moment.** A video's frame on show was the newest ffmpeg had, at its
    own pace beside the panel's: at 30 frames a second a third of the panel's frames showed
    one twice or passed one over (measured: 69 % right at 30, 58 % at 60). Now ffmpeg decodes
    a few ahead and each frame shows at the moment the panel's frame is drawn for: every one
    once, at an even pace (100 %); one of 24 a second on 60 in the even 3:2 of film.
  - **As many frames a second as the panel is sent**, up to 60, no more than the video's own:
    they were decoded at 30 at most, so a video of 60 played at 30 on a panel set to 50 or 60.
  - **Half the work per frame**: a video's frames, opaque, are laid on as they are instead of
    through their alpha. A video across 1920×720 (the 12.3") with a clock over it took
    14.7 ms a frame to draw, now 8.1; at 60 a second a frame has 16.7 in all.
- **Slideshows play videos to their end.** In a slideshow with a video or an animated picture,
  each that moves plays from its start, whole rounds, as many as take the seconds per picture
  at least: a longer video to its end, a short GIF a few times; stills keep their seconds.
- **Playback speed** (*Design → the picture → Playback speed*, `speed` in theme.json): videos and
  animated pictures play from a quarter as fast to four times as fast.
- A video with a condition (*Advanced → needs*: a sensor, or `!` and one) plays only while it
  shows, and from its start once it has been away a few seconds.

**Game mode**
- **The game's logo on the game card.** Where game mode has the game's logo (Steam's), it
  heads the game card in place of the gamepad and the name, as large as the room above the frame
  rate lets it be: on the 12.3" Arena it stands big over the number. While the frame rate has
  not come yet, the logo stands in the card's middle over the game's name.

**Panels**
- **Waveshare's 2.8" as a USB display: verified** (#30, #33). Its owner runs Libre Panel's
  themes on it with live readings at 60 frames a second, the picture upright and its backlight
  at full since 0.7.5, through cold starts and sleep. Settings → Panel no longer says it has not
  been seen on the hardware.

**Diagnosis**
- **Music says how it reads what plays.** The music source tells under *Settings → Sensors*
  (and the console's sources) whether it reads with playerctl, straight from D-Bus with busctl,
  or Windows' media controls, and what plays; on a Linux with neither, the overview shows it as
  a problem of the source instead of an empty music card without a word.
- **The 2.8" USB display's panel test** notes that its backlight is set on its card, not over
  USB, with where the script for it is.

**Community themes**
- **A theme for another panel, adapted to yours.** A community theme made for another size
  shows *How it looks on* your panel: drawn adapted, with made-up readings, before anything is
  installed. *Adapt and install* puts it in place adapted to your panel (as Design's *Fit this
  theme to …* does), a start you can finish in Design, instead of scaled as a whole.
- **The one who shares a theme is its commit's author.** The workflow commits a shared theme in
  the name of who opened the issue (by their GitHub noreply address), so once merged they show
  among the project's contributors; its pull request says to merge with *Rebase and merge*.

**Fixed**
- **A video added in Design shows** (#33). *Design → Pictures → Add a picture…* puts a picture in
  at its own size (0 × 0), which a still and a GIF took and a video did not: an MP4 stayed black
  in the editor and on the panel. A video at 0 × 0 now plays at its own size, shrunk into the
  theme where it is larger, turned upright where it says so; its tile in *Pictures* plays too.
- **Claude Code in the cloud: reports that get through.** The cloud's sessions share a few
  addresses, and ntfy.sh often turned them away (HTTP 429). The hook asks a busy relay again a
  few times within a minute, and notes what it sent, or why not, in
  `~/.claude/libre-panel-cloud.log` in the session. The setup recommends a free ntfy.sh
  account, its access token as the environment's network secret for ntfy.sh, which counts what
  your account sends instead; network access is *Limited* in current apps (*Custom* before).
  Run the new setup script in the environment (*Show the setup script*).

## 0.7.5 — 2026-10-28

Pictures that move: a picture element plays an animated GIF or a video (MP4, WebM, MOV), round
and round, at full speed on a panel that is sent every frame. Waveshare's 2.8" as a USB display
shows its picture upright and takes a change of the brightness at once, and the hardware guide
sets its backlight to full on its card; music on Linux shows without playerctl.

**New**
- **Animated GIFs and videos in themes** (#33). A picture element plays an animated GIF (or
  WebP, or PNG) frame by frame, each as long as it says, and a video (MP4, WebM, MOV, MKV)
  through ffmpeg, which the downloads carry: both round and round, fitted, rounded and blurred
  as the element says. A panel that is sent every frame, in video mode or as a USB display as
  Waveshare's 2.8", shows them at their own pace; *Design → Pictures* takes videos too (up to
  64 MB) and shows them, and a theme carries them when shared.

**Changes**
- **The 2.8"'s backlight at full** (#33). Its card image starts the backlight below full, and
  nothing over USB sets it. The hardware guide now has a small script for the card that sets it
  as soon as the display driver takes it and again every 10 seconds, with the steps to put it
  on the card ([Hardware](docs/HARDWARE.md#the-28s-backlight-at-full)).

**Fixes**
- **Waveshare's 2.8" upright** (#33). On its USB display image it shows a picture turned by
  180°; Libre Panel now turns what it sends it, so it is upright with *Upside down* off. If
  you switched *Upside down* on for it, switch it off again.
- **The brightness of the 2.8" changes at once** (#33). Its brightness goes into the picture,
  and a change showed only with the next one: the panel test, which draws nothing new while it
  changes it, saw no change. The last picture now goes again at the new brightness. (100 % is
  the picture as it is: how bright that looks is the display's own backlight, for which no
  command is known.)
- **Music on Linux without playerctl** (#33). Where `playerctl` is not installed (CachyOS and
  others have none by default), Libre Panel reads the players straight from the session's
  D-Bus with systemd's `busctl`: what plays in Spotify, a browser or a media player shows
  instead of "Nothing playing".

## 0.7.4 — 2026-10-28

What Claude Code and Codex do comes up on Lumen by itself: while one works or waits for you,
the AI activity card rolls into the card slot, and which cards the slot shows is chosen right on
Start. Claude Code's sessions in the cloud reach the panel too; the AI card and the Agents
screens give the one that runs the whole card, on the 8.8", 9.2" and 12.3" alike, and say what
its session is called, contributed by @srenner06.

![Lumen on a 1920x480 bar with nothing playing: the weather card, until Claude Code sets to work; then the AI activity card rolls down out of a line of light, with the session, the tool at work and the plan's limits, until Claude Code waits for you](https://raw.githubusercontent.com/syntensa/libre-panel/a193f5742eebd5f6be928ff13b07462e4a6be9ef/docs/media/ai-card.gif)

![The Agents screen on a 1920x480 bar: Claude Code and Codex side by side, each sign moving while it works or waits for you, the tools at work changing, Claude Code's session under them](https://raw.githubusercontent.com/syntensa/libre-panel/a193f5742eebd5f6be928ff13b07462e4a6be9ef/docs/media/agents.gif)

**New**
- **What the AI does comes up on Lumen by itself.** While Claude Code or Codex works or waits
  for you, Lumen's card slot shows the AI activity card, without the AI screen chosen: what each
  one does, the tool at work and the plan's limits. It stays for 45 seconds after the last one
  stopped, so it does not come and go between two prompts, and then the next card comes back.
  Music comes first while a track plays. It needs AI activity set up (*Settings → Game mode and
  more*).
- **The cards of the card slot, chosen on Start.** *Cards on the panel*, right under the panel,
  says which cards the slot shows and in which order, music, AI activity, weather, download and
  calendar, each with when it has something to show: a switch takes one out, the arrows move
  it. One choice holds for every version of Lumen, which stays Libre Panel's own and keeps
  getting its updates (config.toml `cards`; in *Look* too).
- **What the session is called, on the AI screens** (#31, contributed by @srenner06). Claude
  Code's session name, where the session carries one, stands under the tool at work: on Agents
  Claude, on the card where Claude Code runs alone, and beside the other where the card is tall
  enough. Never the prompt itself; as Claude Code may name a session after its first prompt,
  *Show what the session is called* (`task` in `[services.agents]`) takes it off the panels.
- **Claude Code in the cloud, on the panel.** Sessions on claude.ai/code cannot reach your PC;
  *Claude Code in the cloud → Set up* (*Settings → Game mode and more → AI activity*) gives a
  setup script for the cloud environment, whose hook says by a relay (an ntfy topic with a long
  random address) when a session works, waits for you or is done. Libre Panel listens and shows
  it as Claude Code's, *In the cloud* where the tool stands. Only state changes go, a few a
  prompt; never a prompt or a file. ntfy.sh passes some 250 messages a day, an ntfy server of
  your own more ([AI activity](docs/CONFIGURATION.md#claude-code-in-the-cloud)).

**Changes**
- **The AI card for one agent.** Where only Claude Code runs (or only Codex), the AI activity
  card shows it alone across the card, with its session, the plan's limits and how full the
  context is, instead of the other one not running beside it; on Lumen and the Agents screens
  of the 8.8" and 9.2" (1920x480, also on end) and of the 12.3" (1920x720) alike.

## 0.7.3 — 2026-10-28

Waveshare's 2.8" as a USB display shows what it is sent (0.7.2 left it black), up to 60
pictures a second; elements of a theme turn, by any angle; game mode knows the games of the
other launchers and of folders you name; the panels restart without quitting Libre Panel; and
on Windows no more hang at the start over its private folder.

**New**
- **Elements turn, by any angle** (discussion #23). *Design → Position and size* turns the
  element chosen, in degrees clockwise: typed as you like, or 15° at a time with its buttons
  and the arrow keys. A quarter turn is exact to the pixel, any other angle smooth; glow,
  shadow, a bar's mark and dot turn with it, a module turns as a whole. A text turns about the
  point it is aligned at, so a value that changes stays where it starts. In the theme file it
  is `rotate` ([Themes](docs/THEMES.md#widgets)).
- **Game mode knows the games of the other launchers, and of folders you name.** Besides Steam,
  a game of Epic, GOG, Ubisoft Connect, the EA app, Battle.net, Rockstar, Amazon Games or the
  Xbox app now switches the panel to game mode by itself, and on Linux one of Heroic (Epic, GOG,
  Amazon) or Lutris: each launcher's own list of what it installed is read, as for Steam, and a
  game counts once its window has been in front, so a launcher's helper in the background does
  not. Games from no launcher come in through *Game folders* (*Settings → Game mode and more*):
  a game's own folder, or a folder with a game in each of its folders.
- **Restart panels, without quitting Libre Panel.** For a panel that hangs: *Restart panels* on
  *Start*, in the panel's menu in the header, in the command palette and in the tray lets every
  panel go and opens them anew, as at Libre Panel's start. Where a panel does not let go, it says
  that only a new start of Libre Panel helps.

**Fixes**
- **Waveshare's 2.8" as a USB display stayed black** (#30). 0.7.2 sent it raw pixels, which
  it names too, but the program on its card that draws the pictures decodes JPEG only. It now
  gets the kind of picture it names first, as the protocol's own drivers send it: JPEG, its
  colours at every pixel, still a stream of 30 a second; a picture that fills its last USB
  packet is ended as the protocol's Windows driver ends it. Should its decoder show only the
  other usual kind of JPEG, the panel test finds that out: where the test card stays black, it
  shows it once more as that kind and keeps it in `config.toml` where it shows. *Settings →
  Panel → Frames per second* now sets its frame rate too, up to 60 (a JPEG takes about a
  millisecond to make). The panel test names the kind of picture it sent and its real size,
  where it said RGB565 for every panel with a driver of its own.
- **On Windows, Libre Panel could hang at its start with a core busy**, without its tray icon
  and window, when it was not allowed to write to its private folder
  (`%APPDATA%\LibrePanel\private`): Python's temporary file tried new names there without end.
  It now gives up at once and goes on. A private folder it may not write to (made by a Libre
  Panel with administrator rights) is set aside and made anew, and such a folder no longer goes
  to its owner alone (discussion #22). Such a Libre Panel came from the setup: started from its
  last page, it ran with the setup's administrator rights. The setup now starts it as you.

## 0.7.2 — 2026-10-27

Round screens for the round panels; Waveshare's USB monitor as a panel of its own, a video
stream of raw pictures at 30 a second, and the themes on its card in turn; the ZC-360's screens
supported; Start asking how black looks on a panel nobody has compared yet; and the app opening
from the Linux AppImage on newer systems again.

![Libre Panel's screens for the round panels of 480x480: Lumen, Encore, Nimbus, Almanac, Arena and the round report](https://raw.githubusercontent.com/syntensa/libre-panel/3963216248678e240ae6da4f0bf1522a585cc2db/docs/images/round-screens.png)

![The ZC-360's three screens, each a panel of its own: Lumen CPU, Lumen GPU and Lumen Memory](https://raw.githubusercontent.com/syntensa/libre-panel/3963216248678e240ae6da4f0bf1522a585cc2db/docs/images/zc360-screens.png)

**New**
- **Round screens for the round panels of 480x480.** Lumen, Encore, Nimbus, Almanac, Arena and
  the round report now have versions laid out for the circle (Turing's 2.1" and 2.8",
  Waveshare's USB monitor): lit rings for CPU, GPU and RAM under the time, the cover in a ring
  that fills as the track plays, the sky and the next three days, the time with the minute
  round the rim, the frame rate with the load as arcs along the rim. Each comes up by itself
  where its screen does, and these panels now start with the round Lumen; until now every
  screen but Orbit lost its corners there. High Contrast keeps inside the circle too.
- **Waveshare's USB monitors as USB displays, panels of their own.** With the card image from
  Waveshare's wiki that makes it a USB display ("udisp"), the 2.8" round monitor shows what the
  PC sends instead of the themes on its card; Libre Panel now drives it as one of its panels,
  with its own themes, the way up and the brightness set in Libre Panel, and smooth motion: a
  video stream of raw pictures, every pixel as drawn, 30 a second as a TURZX panel in video
  mode gets them (`[video] fps`). Only a display too slow for raw pixels gets JPEG. It is found
  by the size it tells over USB.
  Nobody has run it with Libre Panel yet (#21).
- **Waveshare's USB monitors run with Libre Panel.** An owner's 2.8" shows Libre Panel's
  readings live in its own themes, with 0.7.1 on Linux (#21).
- **The ZC-360's screens, each a panel of its own, are supported.** An owner ran the panel test
  on each of the three screens on Windows: all checks passed, at 22 to 24 full frames a second
  each. Notices and the volume keep clear of the 2 pixels each screen hides at its left and
  right (#13).
- **Start asks how black looks on a panel nobody has compared yet.** A panel's decoder that
  shows video as full range lays a grey veil over it, as it did on the 9.2" and the 12.3" before
  anyone noticed. Where smooth motion runs on a model whose black level is not known yet, Start
  asks once and *Compare on the panel* shows both ways on it; the one that looks right is kept,
  and the panel report tells it, so the model can get it by itself.
- **Waveshare: the themes on the display's card, one at a time or in turn.** The service's
  options list the card's themes by name: pick the one to show, or tick several and Libre
  Panel shows them in turn at random, each for the minutes you set. Each theme brings its own
  orientation; the one set in the options stays through every switch. It only switches between
  the themes the card has; nothing is written on it (#21).

**Fixes**
- **An unplugged panel is waited for, not replaced by the picture file.** With the panel set to
  "automatic", unplugging the first panel switched Libre Panel over to writing
  `libre-panel-frame.png`, and it said the panel was connected. It now says the panel is not
  available and takes it up again when it is back, as it does for the panels beside it (#13).
- **No "Another panel is connected" for the ZC-360's screens set up as panels of their own.**
  Start took the three screens on the USB for another panel and offered to switch back to one
  picture (#13).
- **The app did not open from the Linux AppImage on newer systems** (Arch, CachyOS and others):
  the AppImage handed its own libraries on to the system's programs it starts, so the shell
  behind `xdg-open` stopped at once ("undefined symbol: rl_trim_arg_from_keyseq") and the
  browser never opened, at the first start or from the tray icon. The system's programs get the
  system's libraries now (#21).
- **A grey veil on the 9.2" in video mode**: its decoder, as the 12.3"'s, shows the video as
  full range, so the video of limited range looked washed out while the stills were right. It
  now gets full range by itself too (`[device] video_range = "auto"`); a panel set to
  `"limited"` by hand keeps it.
- **The note on a hang of the panel no longer risks a crash on Windows.** When a step of the
  panel stood still for two minutes, Python's own timer wrote where every part of the app
  stood, and that timer now and then crashed the app on Windows. A thread of the app's own
  writes the note now; the timer stays only for a hang that holds every thread, much later.

## 0.7.1 — 2026-10-26

A transition for every occasion and twelve new ones; community themes shared in two clicks and
found for your panel; an update with one click; drivers for Thermalright, BeadaPanel, NZXT,
Thermaltake and Waveshare's own kind of display; a third less memory; sharper video that costs
the processor less, with black as black on the 12.3"; the round report with its lows and
temperatures; Japanese, Russian and Italian; and nothing loaded with administrator rights that
others can change.

![The screens in turn, one after another, along the new line of light](https://raw.githubusercontent.com/syntensa/libre-panel/v0.7.1/docs/media/screens-in-turn.gif)

**Security**
- **With administrator rights, nothing that other programs can change is loaded or
  started.** Started with the highest rights (*Start with Windows → With administrator
  rights*, or "Run as administrator"), Libre Panel used to load the plugin folders in your
  profile and start the ffmpeg named in config.toml with those rights, and any program you
  run may change both. Now it loads no plugin folders from there and starts ffmpeg,
  PresentMon and the AI agents' programs only from Program Files, Windows or its own
  folder (as root on Linux: folders that belong to root). A `video.ffmpeg` elsewhere is
  passed over for the program that came with Libre Panel, so smooth motion goes on;
  Settings → Overview says what was held back. The sensor service reads the locked sensors
  without these rights, so they are seldom needed. Thanks to an outside review for pointing
  at it.

**New**
- **Transitions for every occasion, and twelve more of them.** Music, the PC at rest, the
  screens in turn and the rest switched with a faint fade; now Settings → Panel →
  Transitions gives each occasion its own (a game, music, rest, screens in turn, the
  autopilot, the round report, a theme chosen), a default, a pace (fast, normal, leisurely)
  and Random. Music starts with the entrance showing its cover and track and ends with
  "Music ended"; the screens in turn follow a line of light. New: wipe, zoom, iris, blinds,
  dissolve and slides to every side, and the elaborate line of light, glitch, tiles and
  shatter. **▶** plays one on the panels, out to a card with its name and back.
- **Themes travel as files, and a community gallery.** Export… on a theme's card (Start →
  Themes) saves it as a .zip with the pictures and fonts it names and nothing of your folders;
  Import… (or the file dropped on the gallery) adds a shared one to yours under a free name,
  checked before anything is in place (size, kinds of files, paths, a theme.json that parses).
  *Share with everyone…* (the globe on your theme's card) asks what it is called and shows,
  saves the theme and opens GitHub's form, filled in: drag the file in and send. A workflow
  checks it where it can write nothing, draws its picture with the demo readings and opens the
  pull request. Community themes, a closed section of the gallery, lists the themes others
  shared, those made for the panel chosen in the header first, marked *Fits*; one made for
  another size asks before it installs, an installed one goes on the panel with one click, and
  a download whose hash or size does not fit its entry is not installed. Nothing is asked of
  the network until the section is opened.
- **Update with one click**: where a newer version is out, Start's card and Settings → About
  offer "Update to …". The download comes only from this repository's releases over HTTPS and
  is checked against the published size and the release's `SHA256SUMS` (every release from
  now on carries that file). A second click installs it: the Windows setup runs silently after
  the app has quit and the app starts again, a portable zip is unpacked beside the running
  folder with the settings copied, an AppImage replaces itself in place; a Linux tarball only
  lands in Downloads. A pre-release is offered pre-releases of its own line, a release only
  releases.
- **More makers' screens, unverified**: drivers for Thermalright's Trofeo Vision (the 6.86"
  and the 9.16" and 11.3" bars), every BeadaPanel model (on the Panel-Link stream they all
  take), the NZXT Krakens with an LCD (Z53/Z63/Z73, Kraken 2023, Elite RGB 2024, Plus 2024:
  still pictures through the cooler's picture memory, never its pump or fans) and
  Thermaltake's 6" LCD, each written from the published sources (credited in NOTICE.md) and
  none yet seen on real hardware: `auto` finds them, Settings lists them, HARDWARE.md says
  what each cannot do. `auto` now looks on past a maker's screen it does not drive.
- **Waveshare USB monitors (experimental).** These displays draw their own themes from their
  card and take only the values from the PC: the new service *Waveshare USB monitor*
  (*Settings → Game mode and more*) sends them Libre Panel's readings, under the keys their
  themes use, and sets the brightness (on the display's own scale, so as bright as with
  Waveshare's program) and turns the picture where you ask. Nothing is written on the card, and
  a port another program has open (wsmonitor's service) is left to it, with a word on the card.
  On Linux, *Set up sensors and panel access* now also hands units with the ids `1234:5678` from
  the touchscreen driver to the serial one. The protocol is the one Derik-for-real24 documented
  in the wsmonitor project (#21), with thanks; the same frames from its client were seen
  working on a display.
- **JONSBO ZC-360: each screen a panel of its own.** One click in Settings → Panels makes the
  three fan screens three panels of 640×180 and back: each shows a theme of its own, the
  header's panel switch picks the one Live shows and Design edits, and the three keep one
  brightness. Seven versions of Lumen for one screen; the three start with CPU, GPU and
  memory, each a lit ring beside its history. (Asked for in #13; not yet seen on the
  hardware.)
- **Japanese, Russian and Italian**: the app, the panel texts and the tray in ten languages
  now (Settings → Start and system → Language); the three new ones have not had a native
  speaker's review yet, so corrections are welcome.
- **What Libre Panel costs your PC**: a card *Load on this PC* in Live → Diagnose shows Libre
  Panel's processor share and its private memory as the Task Manager counts them (the working
  set beside it), per process (the app, each panel's process, each ffmpeg, PresentMon, the
  window, the sensor service), the threads of the app by name, and how long
  LibreHardwareMonitor's rounds take with their slowest parts. Copy as text for an issue; the
  panel report carries it too. Nothing is measured while the card is not on screen.
- **Check the colours, in the app**: Settings → Panel → *Check the colours* encodes a test
  picture with every encoder that works on this PC, the colours made on the graphics card and
  by the processor, decodes both and compares them patch by patch: *identical*, a *level
  shift* (black and white) or a *matrix shift* (the colours). It says who converts and why,
  with the day it was checked and *Check again*; *Show it on the panel* switches the test
  picture between both ways with A and B in a corner, and *Is black too light on the panel?
  Compare* shows any panel both ranges, *A looks right* or *B looks right* writing the one
  that does.
- **An experiment for the video mode**, for those who want to try what the panels take beyond
  what was measured on the 9.2": a card *Video experiment* under Settings → Panel with the bit
  rate's cap, the quality, x264's speed, the profile, the encoder (the graphics card's: at
  little cost to the processor), the keyframe spacing and 60 frames a second, each written at
  once, with Live's tiles and the log's lines about the video underneath, and a way back to the
  measured settings. *Run every step by itself* tries them all in turn, judges each step and
  shows a table to copy into an issue ([Video](docs/CONFIGURATION.md#video)).
- **Stills as JPEG on TURZX USB panels**: `[device] still = "auto" | "png" | "jpeg"` says how a
  panel takes its pictures without smooth motion. JPEG goes to the layer under the PNG one and
  is decoded in hardware; "auto" is JPEG on the 5.2", which shows nothing of a PNG, and PNG on
  the others, where it is proven. Settings → Panel → Advanced has the switch (Stills).
- **A service can say what it is doing** (`Service.summary()`), shown on its card in the app.

**Changes**
- **Sharper video that costs less**: the quality is crf 20 (was 25), the profile is high on the
  9.2" and the 12.3", and the encoder is the graphics card's where it was measured to show
  (AMD's `h264_amf`; x264 takes over where one fails). The bit rate's cap grows with the pixels
  and the frame rate and then follows the panel, between 1 and 32 Mbit/s, so the 12.3" is no
  longer held to the 9.2"'s 2 Mbit/s; a step of the cap starts the new stream beside the old
  one without a gap, and the rate a panel got to is kept for the next run. The frames go into
  ffmpeg as four bytes a pixel, about 8 ms less processor time per frame with a card's encoder
  and 4 ms with x264 on the 12.3".
- **The graphics card converts the colours only where it is proven right**: with
  `video.pixels = "auto"` the processor converts until a colour check has compared the card's
  conversion with it; the first time the video mode starts a card's encoder with a new ffmpeg
  or graphics driver, that check runs by itself in the background (a few frames, a few seconds,
  never on the panel). Where the colours come out identical the card takes over, else the
  processor stays. Every stream says it is BT.601, in the range it has, whichever encoder made
  it, so a player on the PC shows it as the panel does.
- **30 frames a second by default**: the video mode runs at 30 instead of 50. On the panels it
  still looks smooth, and it asks far less of the PC: measured with two panels, 7.5 % of a
  16-thread processor (1.2 cores) at 30 against 12.4 % (2.0 cores) at 50. Settings → Panel →
  Frames per second says what 50 costs, for whoever wants it. A panel set to 50 by hand keeps
  it.
- **A third less memory in many places.** The renderer's caches are held by their size in
  bytes instead of a count (the frames stay the same to the pixel), the app's pictures (the
  themes' previews, the community's) go a minute after its window closes, and the window's
  WebView2 runs with one renderer and no disk caches. Measured in the video mode: a panel's
  own process 110 → 74 MB, Lumen on the 12.3" 139 → 110 MB, the main process after Start
  showed every theme 246 → 164 MB and a minute after the window closed 151 MB.
- **The renderer keeps more between frames**: the lit rings redraw only their tip, the
  background is laid once for the whole panel, the fans of a list turn over the list, and list
  patterns are matched only when the readings' keys change. The same pixels, 13 to 19 % less
  processor time per frame on the game screen.
- **The round report tells more**: the round's 1 % and 0.1 % lows, its average and longest
  frame time (every frame of the round counted), the course of the CPU and GPU temperatures
  over the round, and the PC's peak power where the power service runs, on all five report
  screens; `game.fps_avg`, `game.fps_1low`, `game.fps_01low`, `game.frametime_avg` and
  `game.frametime_max` are readings for any screen. Live → History keeps a round's report as a
  picture.
- **The screens use their room**: the card of what plays sets the title, the artist and the
  player a size larger; Almanac's clock is a tenth larger on the 9.2" and 12.3"; a clock
  module with room to spare runs the seconds along a line under the date; the processes card
  shows four rows; the ring instrument can show the course of the load under its rows (Arena
  beside a companion on the 12.3"); Agents say for how long each one has been working, waiting
  or idle; names no longer end in dots where a shorter word fits.
- **Panels**: the TURZX 9.2", 8.8" and 12.3" are listed as verified on the hardware (#19,
  #20).
- **The GitHub page and the website, shorter and quicker to grasp**: a grid of the features
  under the download buttons, "Several panels at once" as a section of its own, a compact tour
  with the rest of each part folded away; the long theme descriptions live in THEMES.md.

**Fixes**
- **Black looked grey on the 12.3" in video mode**: its decoder shows the video as full range,
  so the video of limited range looked washed out while the stills were right. It now gets full
  range by itself (`[device] video_range`, each panel its own).
- **"Automatic" chose x264 where the graphics card's encoder works**: the test of an encoder
  fed it 64×64 pictures, which a card's encoder may refuse although it encodes the panel's
  pictures fine. The test now runs the video mode's own command as the video mode feeds it.
- **A theme opens at once from the gallery**: Edit opens Design in a fifth of a second instead
  of waiting for every preview.
- **Japanese on the panel in Japanese glyphs on Linux**: the panel's fallback fonts follow the
  app's language.
- **The app's server reads every request to the end before it answers**: on Windows an
  answer could be thrown away (the renewal of the notify key).

## 0.7.0 — 2026-10-22

Up to four panels at once, placed where they stand: a companion screen beside the first that
shows what the first one leaves out, so nothing is on both, with scenes, one picture across
them, the same beat and an alarm on all of them. A screen of what Claude Code and Codex do;
new modules for the ping, a timer, the power the PC draws, the microphone and a UPS; High
Contrast, in very large digits; drivers for panels of JONSBO, Lian Li, Hongtai and VMAX; one
look for every card on every screen; a portable zip that is portable; and much more since
0.6.9.

![Two bars at once: Lumen, and Lumen Companion below it with every core, the temperatures, the drives and the processes, in the same beat](https://raw.githubusercontent.com/syntensa/libre-panel/v0.7.0/docs/media/more-panels.gif)

**New**
- **AI activity**: what Claude Code and Codex do on this PC, on the panel: working, waiting
  for you, idle or not running, each with a moving sign of Libre Panel's own; the tool at
  work, the model, and how much of the plan's limits of five hours and of the week is used,
  with the time until they begin anew. A module, and the themes Agents (both side by side)
  and Agents Claude (Claude Code alone, with how full its context is), each for 9.2" and 12.3".
  Set up in *Settings → Services → AI activity*, which shows what it adds to the programs'
  settings before it writes (their hooks, and Claude Code's status line if it has none of its
  own), keeps a copy, and takes it out again. In the background it asks the programs
  themselves for the plan's usage, without a message to the model; Libre Panel sends nothing
  off this PC ([AI activity](docs/CONFIGURATION.md#ai-activity))
- **JONSBO ZC-360**: the three screens under its fans (3.38", 640x180 each) as one panel of
  1920x180, with Lumen in a version for it, a part on each screen: what plays, the time, CPU and
  GPU. Found by `auto`; the screens are written one after the other, and one whose part did
  not change is not written. Not yet seen on the hardware: its protocol comes from the notes
  of the MIT-licensed jonsbo-zc360-linux-driver
  ([#13](https://github.com/syntensa/libre-panel/issues/13), [Hardware](docs/HARDWARE.md))
- **JONSBO TF3-360SC**: the screen on the pump of this AIO (3.5", 640x480) is a TURZX USB
  panel inside and runs as one, found by `auto`; its fans carry the ZC-360's three screens,
  a panel beside it. Not yet seen on the hardware ([Hardware](docs/HARDWARE.md))
- **JONSBO DS916 and DS339**: the 9.16" case screen (1920x462, found by `auto`, Lumen as on
  the 9.2" bars) and the 3.39" one (960x376, chosen in *Settings → Panel*: its USB display
  chip is in USB-to-HDMI adapters too). Neither is a TURZX panel; their protocols come from
  InfoPanel's drivers (GPL-3.0). Not yet seen on the hardware ([Hardware](docs/HARDWARE.md))
- **More panels from InfoPanel's notes**, all found by `auto` but the VMAX: the Hongtai /
  Jungle Leopard cooler screens and the white-label ones on their firmware (MSI EZ Display,
  Thermaltake, ZOTAC, …), Lian Li's Universal Screen and HydroShift II LCD and OLED Curve,
  the Turing 1.6" and 2.1" USB panels and the VMAX 4.6". Not yet seen on the hardware
  ([Hardware](docs/HARDWARE.md))
- **What a panel cannot do**, said under its name in *Settings → Panel* and when you point at
  it in the lists: for the panels above, that nobody has run them yet, and where they have no
  smooth motion, take whole JPEG pictures, have no backlight control, are not found by `auto`
  or need the maker's driver ([Hardware](docs/HARDWARE.md))
- **More panels at once**: up to three panels beside the first, each with a theme of its
  own, on the same readings (*Settings → Panels*, `[[panels]]` in config.toml).
  A panel that one of them has open is passed by when another looks for its own, so two
  set to "Detect automatically" find one each. Their brightness follows the first panel's,
  with a difference of their own to look alike; *Which is which?* shows each one's number,
  two can swap their themes, a panel plugged in is offered to be set up, and each can show
  a theme of its own while the first shows a game or music
  ([More panels at once](docs/CONFIGURATION.md#more-panels-at-once))
- **Companion themes for a second panel**: Lumen Companion (every core, the temperatures
  Lumen does not show with the fans turning, the drives and the processes), Arena Companion
  (the temperatures and fans, the cores, the ping and the processes while you play), Encore
  Companion (the cover large, the weather, the sun and moon while music plays) and Almanac
  Companion (the weather of the next hours and days, the sun and moon and your appointments at
  rest), for the 9.2" either way up and the 12.3"; a panel added beside Lumen gets Lumen's
- **The pair**: while a companion shows beside it, the first panel shows its screen without
  what the companion shows: Lumen without the fans and with a longer history, Arena with the
  game and the two chips large, Encore with what plays in large words and the cover on the
  companion; nothing is on both. The companion follows the first panel's page by itself
  (Arena's beside Arena, Encore's beside Encore, Almanac's at rest), and a moment away (a
  reconnect) does not switch back and forth
- **Panel 1 | Panel 2 in the header**: the panel Live shows and Design edits; Design opens the
  theme that panel shows, in its size and the way it is mounted, with its own pages (its theme,
  and those for a game, music and an alarm), and *To the panel* puts it on that panel. The
  panels have a section of their own in Settings (*Panels*)
- **Where the panels stand**: the panels in their real sizes, each with what it shows, beside
  a monitor to place them by; dragged (or moved with the arrow keys) to where they are, in the
  case, under the monitor or on end, each place kept in config.toml (`at`)
- **One picture across all panels**: under the themes of the panels that are placed, each
  showing the part where it stands, of whatever size the panels are; kept without the
  picture's metadata (*A picture across them…*)
- **One look on every panel**: a panel beside the first can take the colours, fonts and
  module frames of the theme the first one shows, and follows a change in Design at once
  (*Look as panel 1's*; on for a companion)
- **Scenes**: a theme for every panel at once, put on with a click on Start, from the tray or
  with a keyboard shortcut (the next one); what the panels show is kept as one with a click,
  and where the panels are placed the change goes across them from the left to the right
  ([Scenes](docs/CONFIGURATION.md#scenes))
- **A panel added step by step**: which one (one plugged in first), how it is mounted and
  what it shows, each step with a suggestion
- **Modules from one panel to another**: *Copy to panel 2* and *Move to panel 2* in a
  module's menu in Design, onto free cells of the theme that panel shows (a copy of your own
  where it is built in)
- **Smooth motion on every panel**: switched on for each panel by itself, with the name of
  its own standby clip, asked for that panel and never taken from another
- **Every panel in Live, the Overview and the tray**: Live shows the picture of the panel
  chosen, the Overview says how each is doing, and the tray switches each on or off and
  gives it a theme
- **A picture of all panels**: one PNG of them where they stand, each with what it shows,
  in a dark frame, to share (*Picture of all panels*)
- **New modules**: *Ping* (how long the internet takes to answer, the tries without an
  answer and the history), *Timer* (minutes in a ring that fills, focus and break in turn)
  and *Power use* (the watts now, kWh today and this month, what they cost)
- **Timer**: started and paused with a keyboard shortcut or in the app, a notice when the
  time is up; with a break, focus and break take turns
  ([Timer](docs/CONFIGURATION.md#timer))
- **Power use**: the watts of the processor and the graphics card and the rest of the PC
  added up, kWh of today and of the month, kept over a restart, with the cost at your price
  ([Power use](docs/CONFIGURATION.md#power-use))
- **Microphone**: a notice when it is muted or on again, and a keyboard shortcut that mutes
  it (Windows; Linux with wpctl or pactl)
- **Appointments**: a notice minutes before one of your calendars begins
- **Game frame rate on Linux** from MangoHud's log: the game screen and the game module show
  the frames per second, the 1 % low and the frame time there too
- **Values from JSON**: what the address of a NAS, a router or another PC answers, or a
  file, as readings for any module (`[sensors.json]`)
- **A brightness of its own at night**: from one time to the other, over midnight too, or
  from sunset to sunrise at the weather's place; 0 is dark (*Settings → Panel*,
  `[device] night`)
- **The panel sleeps with the computer** (Windows, and Linux with systemd-logind): dark
  while the computer sleeps, lit again when it wakes (`dark_on_sleep`, on unless turned off)
- **Dimmed while you are away**: while the computer is locked or (Windows) its monitor is
  off, every panel takes a brightness for then, dark to begin with, and lights up again when
  you are back (`dark_when_away`, `away_brightness`; on unless turned off)
- **One accent colour for every screen**: Windows' or your own; what is in a theme's accent
  colour takes it, on the panel and in the previews (*Settings → Panel*, `accent`)
- **Backup**: your settings and own themes in one file, saved and put back with a click
  (*Settings → System*), for another computer or to keep
- **Cores** (Arena and the cores module): a bar for each physical core, its threads
  together, where Windows or Linux says which belong together; `threads` shows every thread
- **The game card** tells what holds the frame rate down (the graphics card, the processor
  or a frame cap), the 1 % low, the frame time and the longest frame
- **Simplified Chinese** for the app, the tray and the panel, contributed by @clover1420;
  dates as "9月27日"
- Arena on the 9.2" and the 5.2": the fans turn beside the temperatures
- The Turing 3.5", the 8.8" (rev. C) and the 12.3" are supported: their owners run them
- **An alarm on every panel**: when a sensor reaches the `crit` limit of its warning, every
  panel's edge pulses red for three seconds, and the panels beside the first show their
  theme for an alarm while it lasts, Lumen Companion unless you choose another (*During an
  alarm* in each panel's settings, `alarm_theme`); themes can read `alarm` and `alarm.text`
  ([Notices](docs/CONFIGURATION.md#notices))
- **The same beat on every panel**: a panel beside the first takes its readings a moment
  after the first panel's, so a value glides on both at once, and the same fan stands the
  same on panels that draw at the same rate
- **The UPS** through Network UPS Tools: its battery, runtime, load, power and whether the
  PC runs on it, from upsd on this PC, a NAS, a Raspberry Pi or WinNUT (`nut` in `[sensors]
  providers`), with a *UPS* module; a warning on `ups.on_battery` makes the mains going off
  an alarm ([More sensor sources](docs/CONFIGURATION.md#more-sensor-sources))
- **High Contrast**: white on black in very large digits, to read from across the room: the
  temperatures of the processor and the graphics card, orange when warm and red when hot, and
  the time, for every size from 2.1" to 12.3" and upright; the *Very large number* module
  shows one reading that way in any theme
- **The portable zip keeps its settings beside it**, in the folder `data` next to the program,
  so the whole folder moves to a USB stick or another PC; its first start takes over the
  settings of an installed Libre Panel, once
- **The microphone module**: the crossed symbol and "Muted" large in the critical colour
  while it is muted, calm while it is on
- **Ping to up to four hosts**, each module showing the one it is given (*Which host*)
- **Values from JSON set up in the app** (*Settings → Sensors*): a name, the address or file,
  the fields and their units; the headers stay in config.toml
- **The tray**: the timer while it runs (start or pause, back to the start), and each panel's
  brightness, as panel 1's or its own
- **Nothing twice beside a companion**: in every size and on end, the first panel's screen
  and its companion share no value. Lumen and Arena have their pair versions for the 5.2" and
  for bars on end too (without the fans, or the cores and temperatures, which the companion
  shows); the companions' cores leave out the processor's load and its history, which the
  first panel's ring and graph show (*Whole processor* in the cores module); and Encore's and
  Almanac's companions say "No weather set up" while the weather is off, instead of the date
  and the month that the first panel shows (*Without weather* in the weather module)
- **The start screen of every panel**: with more panels, *Settings → Panel → Start screen*
  writes the boot logo and the standby clip of the panel chosen at the top, in its size and
  the way it is mounted, and names that panel's clip in its own settings
  ([The panel's start screen](docs/CONFIGURATION.md#the-panels-start-screen))
- **Arena fills its cards**: the game card's 1 % low, frame time, what holds the frame rate
  down and the longest frame are as large as the room beside the number lets them be, two
  by two where it is wide; Arena's rings beside a companion on the 9.2" show the temperature
  and the power under them
- **One look for every card**: Lumen, Encore, Almanac, Studio and the round report frame
  their cards as the modules and the companions do, in every size: a faint line, corners
  and line as thick as the card's size up to half the panel's height. Lumen's card for the
  weather and what plays keeps its colour, framed as the cards beside it

**Faster and steadier**
- The first picture comes sooner after the start: what only later frames need (the other
  kinds of weather, the rotor positions of the fans) is made after it, between frames
- The next sample's readings are taken between two frames, not in the frame that shows them,
  so the sources no longer make that frame late
- A soak test for releases: a day of two panels, its memory, threads and pace
  ([Releasing](docs/RELEASING.md))
- Two panels in the smooth mode no longer stand still together every few seconds: the list
  of the processes (Lumen Companion) is read in short bursts with pauses between them, so no
  panel's frame waits for it
- Each panel beside the first runs in a process of its own in the app: two panels in the
  smooth mode no longer wait for each other, and each draws about as fast as it does alone
  (where a process cannot start, the panel runs as before)
- Every frame costs less, 10 to 45 % on the 12.3" and 15 % on the 9.2": a frame converts only
  the parts of the picture that changed, the smooth mode hands the picture to ffmpeg in one
  piece, and the weather symbols (Nimbus, Lumen's forecast) no longer count all the kept
  pictures on every frame
- The log says which panel speaks (`panel 2: …`) for the panels beside the first
- `tools/panels_bench.py`: how much two panels in video mode slow each other down

**Fixes**
- The AI activity module at two cells wrote when a limit begins anew over the limit's name:
  that time is left out where it does not fit between the name and the share
- Arena's rings moved in jerks where Lumen's glide: a lit ring's light was made whole for every
  value, ten milliseconds a frame on the 12.3", so its pictures came late. It is now the light
  of the whole ring up to the tip, made anew only around the tip: the same pixels, a third of
  the time (every lit ring gains, Lumen's too); and the graphs' strips are drawn in a thread
  of their own, so a ring's picture no longer waits behind them
- Arena reads its values once a second and glides 0.6 s, as Lumen: it asked twice a second,
  but LibreHardwareMonitor gives new temperatures, power and clocks once a second, so its
  rings glided half a second and stood still for the other half, and the processor's load
  in half-second windows made them twitch
- Arena's frame rate (on the 12.3" most of all) scaled up and down in jumps whenever a peak
  came into the graph or left it: a graph on its own range now keeps room around the values,
  widens at once as they rise, narrows only after a while, and glides there, on every frame
  in the smooth mode. The game's graph runs from one edge of its card to the other, its glow
  kept inside (`clip`)
- A panel beside the first (a companion screen) showed "--" for the ping and no processes:
  its process now tells the first panel's what its theme reads, so the sources there count
  the processes, ask the ping and read the sensors of LibreHardwareMonitor for it too
- The processes' share of the processor no longer stays at 0: it is counted from each
  process's CPU seconds between two counts, not from psutil's own count, which began again
  whenever the game mode's list of the programs made its entries anew
- Look follows the panel chosen in the header (Panel 1 | Panel 2) as Design does: it opens
  the theme that panel shows, and the panel's chip names that panel's model and how it runs
  (it named the model the open theme was made for, and the first panel's state)
- AI activity: *Settings* says "Set up" in every language once it is (German said
  "Einrichten", as on the button), when each program last reported, that only its sessions
  on this PC report, and offers to set it up again where its hooks call an address Libre Panel
  no longer listens on
- Windows: the temperatures, power and clocks come from LibreHardwareMonitor 0.9.7 (a preview
  build of it), which reads newer processors right, the Threadripper 9000 among them; with
  0.9.6 it showed temperatures such as 130 °C
  ([#14](https://github.com/syntensa/libre-panel/issues/14)). Memory, drives and the graphics
  card's memory read in the same units as before
- Chinese, Japanese and Korean labels under the rings (Lumen, Studio) are as large as the
  English ones: their width is measured in the font that draws them, so they are no longer
  shrunk to fit a place made for a Latin word
  ([#12](https://github.com/syntensa/libre-panel/issues/12))
- Settings keeps what is typed into a field the moment it appears (the address of a JSON
  source just added), and two quick changes to a JSON source keep both
- A panel set to "Detect automatically" no longer takes the model another panel names: the
  12.3" stays the 12.3" when a 9.2" set as panel 2 is plugged in, also after a reconnect and
  in Settings
- Writing the standby clip on the Start screen page ended in an error after the clip was on
  the panel; its name now goes into the first panel's settings only where the clip went to
  that panel
- *Sun & moon* without a place set up drew the night's symbol over the moon on the 12.3"
- *Sun & moon* in a low, wide place left out its arc with an error; where the arc has no
  room, the times stay
- The weather module on a panel on end (tall and narrow) showed today alone under a large empty
  space; it lists the days, and with room the hours too, as rows
- A list that leaves out a reading (`!cpu.temp`) leaves it out under its other names too
  (`CPU Package`)
- Fans that never ran (an empty header on the mainboard) no longer fill the temperature
  module
- A Turing panel of rev. C that restarted is found again: it is asked three times, and its
  answer is looked for behind what it said before the restart; a loop that has not let the
  panel go yet keeps it to itself, so two never talk to it at once (#7)
- Nothing new starts while Windows ends the session: no ffmpeg, and no new connection to
  the panel

## 0.6.9 — 2026-10-19

No PresentMon error when Windows shuts down.

**Fixes**
- **"PresentMon.exe – Application Error" when Windows shuts down, restarts or signs
  out**: Windows refuses to start a program while the session ends, and Libre Panel started
  PresentMon on the way out (again after Windows had ended it, and once more to stop its
  recording session). It starts none from the moment Windows asks to end the session

## 0.6.8 — 2026-10-19

Arena's cores keep up with the processor, and its fans turn.

**New**
- **Fans that turn in the temperature module** (Arena): each one with its speed beside its
  name and number, as Lumen's, instead of tiles. How many (six to begin with; 0: none) and
  which are the module's to choose in Design (`fans`, `fan_items`); a list shows its
  readings so too (style `fans`)
- Arena on the 12.3": the temperatures take the whole height, with room for six fans; the
  game's card is a little narrower

**Fixes**
- **CPU cores** (Arena): each core is measured ten times a second now, over the last 0.3 s,
  and the bars glide to a new reading instead of jumping there every half second. The bars
  of every list glide as other bars do (`smooth`)
- The game's card had a heavier frame than the other cards (its corners and outline grew
  with its size); the cards of a screen are framed alike now. Lumen's and Studio's lit cards
  stay as they were

## 0.6.7 — 2026-10-19

The Turing 3.5" and the UsbPCMonitor panels turn their screen off when Libre Panel quits.

**Fixes**
- **Dark when Libre Panel quits** on the Turing 3.5" and the UsbPCMonitor panels: they only
  went to their darkest brightness, at which the light of some still glows, so the last picture
  stayed visible where the mainboard keeps the USB ports powered while the PC is off. They turn
  their screen off as well now, as turing-smart-screen-python does, and on again when Libre
  Panel starts

## 0.6.6 — 2026-10-17

Frames around the parts of every screen, a light mode, and the portable download that works
on Windows as it is unpacked.

**New**
- **Frames around every part** of Libre Panel's own screens (Lumen, Encore, Almanac, Almanac
  Analog, Studio, Libre Default; on the bars, on end, on the 12.3" and the 5.2"), as Lumen on
  the 12.3" has them, all on one line at the top and the bottom. On to begin with; *Look → This
  theme's switches* turns them off on every screen at once (`[switches] frames = false`)
- **Light mode** (*Settings → Start and system*, off unless chosen; `light_mode`): while the
  app's window is closed, Libre Panel lets go of what only the app needs, such as its pictures
  of every theme, and Windows takes back what the panel does not touch
- *Look* has the background picture too (it was only in Design, under the theme's settings)
- A module detached into widgets can be **put back together** (*Select all its parts*, *Put
  the module back together* where one of them is chosen); parts moved on the grid snap back
  to where they were
- A double click on `libre-panel.exe`, the command line's program, starts the app as
  `LibrePanel.exe` does, and its console goes at once

**Fixes**
- **The portable download unpacked by Windows Explorer**: Windows marks every file of a
  downloaded zip, and the .NET Framework does not load a marked library, so the app's window
  did not open, LibreHardwareMonitor read nothing ("Failed to resolve Python.Runtime.Loader"),
  and the sensor service set up from that folder failed too. Libre Panel takes the mark off its
  own files when it starts and off the service's copy, and .NET may load them anyway
- A browser tab left open from an earlier start showed an error for every request; it says
  once, in the bar on top, that it belongs to an earlier start

## 0.6.5 — 2026-10-17

Screens for the 12.3" and the 5.2" panels, switches a theme offers, and a panel that goes
dark when Libre Panel quits.

**New**
- **The 12.3" (1920×720) and the 5.2" (1280×720)**: Lumen, Arena, Encore, Almanac and the
  round report laid out for each, with larger type. Libre Panel picks a theme's version for
  the panel's size by itself (`lumen-1920x720` for Lumen on the 12.3"), before its version
  for a panel on end; the lists show each theme once
- Lumen on the 12.3": the weather with the next hours and days on the left (the music has
  its own screen, Encore), the fans in line with the network, and each part in a frame
- **A theme's switches** in Look (*This theme's switches*): Lumen on the 12.3" can leave
  its frames off. The choice holds for every version of the theme (`[switches.lumen]`); a
  theme offers switches in its `switches`, and widgets that need `switch.<name>` follow them
- **Dark when Libre Panel quits** (Settings → Panel, off unless chosen; `[device]
  dark_on_quit`): when Libre Panel quits, Windows shutting down too, the panel shows black
  and its light goes off, as turing-smart-screen-python turns these panels off; the USB
  serial panels turn only their light off. A pause leaves the picture as it is

**Fixes**
- A weather card in a tall box, such as a column of a large panel, was the small weather
  module with room to spare; it is the card, nearly at its own size, with the next days
  under the hours

## 0.6.4 — 2026-10-16

A panel test in the app, calm motion for the older serial panels, and Lumen centred on the
bar.

**New**
- **Live → Diagnose**: the panel test of `libre-panel doctor` in the app, answered with
  buttons, its report sent to the panel form in one click; the log, its problems first or
  everything, written in detail on request and saved without your folders; *Check and fix*
  mends what Libre Panel can mend by itself; *Restart the panel*
- **Calm motion on the older USB serial panels** (Turing rev. A–D, UsbPCMonitor, XuanFang,
  Kipye, WeAct): they take their pictures pixel by pixel, so Libre Panel keeps them calm by
  itself, a picture a second without gliding, moving symbols or fades, and sends the parts
  that changed as up to four boxes instead of one around all of them. *Settings → Panel →
  Motion on the panel* gives them full motion, or makes any panel calm (`[device] motion`)
- Settings → Panel and the README say what a USB serial panel can and cannot do
- A port with the USB ids of an awake Turing rev. C panel, which other USB devices have too,
  was left alone where Windows did not tell the panel's serial number (an 8.8" on COM12):
  *Settings → Panel* now names it with the panels it may be, and the doctor asks which one it
  is; nothing is sent to it before
- Should the panel loop ever hang, Libre Panel writes where every part of it stands to
  `libre-panel-hang.log` next to the log (Live → Diagnose saves it with the log)

**Fixes**
- Lumen sat about 18 px to the left on the 1920×480 bars: its card had a frame at the very
  edge, the instruments on the far side none. It now sits as far from both ends; Lumen
  Vertical too, top and bottom. A grid takes up to 96 cells a side for it
- The doctor's test card drew its frame where the 9.2" bezel hides 18 px, so the report said
  "problems found" for a panel that works; the frame keeps inside what the bezel is known to
  hide. The doctor also called the libraries of the downloads missing
- A window left open from a run of Libre Panel that hung stayed black when it was started
  again; it loads the app anew

## 0.6.3 — 2026-10-14

Weather symbols and a moon with much more to them; and the Linux download starts on older
distributions again.

**New**
- **Vivid weather symbols and moon**, the new look: the sun glows in a corona that breathes, a
  bolt lights its cloud from within, snow falls as crystals that turn, fog drifts in soft
  bands, and the symbols are sharper. The moon looks like the moon: its seas and craters, the
  earthshine on its dark side and a halo that breathes. A big symbol has more still: rain
  falls near and far and splashes where it lands, a storm pours, and on a clear night a
  shooting star crosses now and then
- The first look stays one click away: *Settings → Weather and place → Weather symbols and
  moon*, *Classic* or *Vivid*, each tile with a picture of it (`symbols` in config.toml). A
  theme may give a symbol or the moon a look of its own
- The TURZX 8.8" (USB) is marked supported: its owners report it runs

**Fixes**
- The Linux AppImage did not start on older distributions (Ubuntu 22.04 and others of its
  age): it was built on a newer system and asked for a newer C library (glibc 2.38) than
  they have. It is built on the oldest Ubuntu still supported now, and each release is
  checked for it
- *Start* could take an update for a first start: it read its note of what is new while that
  was being written, and found it empty
- A config.toml fixed right after the panel said it does not load was taken only half a minute
  later

## 0.6.2 — 2026-10-13

Libre Panel in six languages; keyboard shortcuts for the whole PC; the history of your PC under
*Live*; notices from your own scripts and a Stream Deck; and the time on the game screen.

**New**
- The app, the tray menu and the panel speak French, Spanish, Polish and Portuguese (Brazil)
  besides English and German: *Settings → Start and system → Language*, or *System* to follow
  Windows or Linux. Dates are joined as each language does it ("27 de septiembre", "27
  września")
- **Keyboard shortcuts for the whole PC**, whatever window is in front: pause or resume the
  panel, its brightness up or down, open Libre Panel. Set in *Settings → Start and system* by
  pressing the keys; *Use the shortcuts* switches them all off and keeps them for later
  (Windows; Linux with X11, as Wayland lets no program take keys)
- **History** under *Live*: with the memory on, the temperatures, load and power of the last
  day, week or month, with the peaks, the time in games, the games played most and the last
  rounds
- **Notices from other programs**: a script, a Stream Deck button or `libre-panel notify
  "Render done"` shows a short notice on the panel, with a title, an icon and how long it
  stays if you like. Off until you allow it in *Settings → Services*; taken only from this PC
  and only with the key Libre Panel makes
- **New versions**: *Start* asks once whether Libre Panel may look for a newer version, and if
  so says when one is out, with the right download for how it was installed. One request a
  day to GitHub, carrying the version you have and nothing else (`check_updates`)
- The game screen tells the time, small and dim in the corner of the game's card

## 0.6.1 — 2026-10-13

The volume over every screen, switched on from Start and in one of four new looks; and game
mode shows the frame rate of games that start through a launcher.

**New**
- *Show the volume*: turning the volume shows on every screen, switched on with one click on
  *Start* (*More for your panel*), in *Look → Notices → Volume* or with Ctrl+K. The music
  page's screen shows the volume itself and leaves it out
- Four looks for the volume, the same on every screen: *Bar* (a slim bar along the bottom
  edge), *Levels* (bars that rise as on a mixer), *Ring* (a ring that fills, the number in
  it) and *Large* (a large number in the middle). Each is tried on the picture before a click
  keeps it; *As the notices* keeps the theme's notice style (`volume_look` in
  `[services.notices]`). The bar glides to each new value, and muted shows the crossed speaker

**Fixes**
- Game mode: with some games the game screen opened and then said "No game running" while the
  game ran. Of a Steam game, a program in the game's folder that stays in the background (a
  launcher, or the starter of an anti-cheat) was taken as the game, and only its frames
  counted. The program of the game whose window is in front counts now, and where the program
  found draws nothing for half a minute, the one with the most frames does
- The game screen says "No game running" only where no game was found: while the frame rate
  of a game has not come (yet), it names the game and says so
- *Settings*: a choice clicked right as a section opened (how the panel is mounted, say) could
  jump back to the old one on a busy PC, and a click on it then did nothing. The section's
  reading of the settings no longer undoes a change made meanwhile

## 0.6.0 — 2026-10-13

Bars on end: say once how the panel is mounted, and every screen shows in its version for a bar
that stands upright, laid out anew, down to the panel's own boot logo. Arena, Libre Panel's own
screen for game mode. And an app that is much easier to find your way in: Start leads with the
panel and says what needs attention, with the click that mends it; a first start goes step by
step; Design shows its first steps and Look tries a choice on before you keep it; Settings open
on an overview and speak plainly; and Ctrl+K finds everything by the words you would use.

![Libre Panel's screens for a bar on end: Lumen, Studio, Encore, Nimbus, Almanac, Almanac Analog, Arena and the round report](https://raw.githubusercontent.com/syntensa/libre-panel/v0.6.0/docs/images/vertical.png)

<img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.6.0/docs/media/game-entrance.gif" width="100%" alt="A game starts: the screen closes to a line, the game's name lights up, and Arena opens with the frame rate, its 1% low, the frame time, CPU and GPU">

**New**
- **Arena**, Libre Panel's own screen for game mode on 8.8" and 9.2" bars: the game's frame
  rate large with its 1% low, frame time and course, the CPU and the GPU as instruments, every
  core's load and the temperatures. It is the first screen game mode's page offers; until now
  only SPUR II's were ready-made
- **Bars on end.** Say how the panel is mounted, upright or on its side: on a first start,
  on *Start* or in *Settings → Panel* (`device.orientation`). Upright, every screen shows in
  its version for a bar on end, for the normal theme, the pages and the screens in turn alike;
  the lists show each screen once, with the picture of the version the panel shows, and
  *Design* opens that version. Lumen, Studio, Encore, Nimbus, Almanac, Almanac Analog, Arena
  and the round report have one each (480 × 1920), laid out anew, clear of the strip the 9.2"
  bar's frame hides; a theme of your own gets one as `<id>-vertical`. The panel's own boot
  logo and standby clip (*Settings → Panel → Start screen*) are drawn upright too
- Start: the panel's own default (Lumen on a bar) stays in the quick list, right after the
  theme on the panel

**Easier to find, easier to use**

*Start*
- Start leads with the panel: what it shows now, with its picture and controls; above it, in
  short, what keeps it from all it can do, each with the click that mends it; under it the
  next step (smooth motion, the first steps) and *What the panel shows when*: the normal
  theme, game mode, music, idle and the round report, each with its screen and its switch.
  The tiles that repeated the tabs are gone; *Screens in turn* and the *Start screen* (the
  panel's own boot logo and standby clip) are under *More for your panel*
- A first start goes step by step: how the panel is mounted (only on a bar, where it changes
  something), then the theme, which goes on the panel; Start goes on from there instead of
  opening *Design*. *First steps* (game mode, the music page, the notices, the weather's
  place) are one click each and ticked off when done
- *What's new* on Start, once, for who updated: bars on end, Arena for game mode and the new
  overview, each to be done right there
- The gallery says what a click does: *Edit* is a button on every card, *Show on the panel*
  shows over the picture, and the quick list marks the theme *On the panel*. Game mode
  switched on from Start gets its game screen (Arena on a bar)
- The question about smooth motion says what it gives and asks plainly: *Turn on* or *Not now*
- *Screens in turn* lists the themes made for the panel first, starts a new screen with the
  theme on the panel, and says when one screen changes nothing and when changes are not saved

*Design and Look*
- Design's first visit shows three steps: click or drag a block, click something to change it,
  *To the panel* keeps it. *Tips* on the rail name what is not in sight (selecting several and
  aligning them, the right-click menu, locking, Alt, the arrow keys) and lead to every key
- Blocks are added with a click as well as by dragging, and a removal can be taken back from
  its message. An empty theme says how to fill it
- *To the panel* reads *On the panel ✓* when the panel shows the theme as edited; opening
  another theme over unsaved work offers *Save first*
- The theme's settings keep to the theme (name, colour world, background, font), the rest is
  under *Fine-tuning*. With a background picture the colour is *Colour under the picture*,
  and *Remove the picture* is beside it
- Look says in a line what each part does, and tries a choice on before a click keeps it: rest
  the pointer on a colour world, a finish, the light, the grid, the dust or a notice style
- Design's pages read as Start's *What the panel shows when*; over the canvas it is *+ Page*.
  *View and snapping* says what each choice does
- On a bar on end Design opens the upright version, says which version is open, and follows
  when the panel is turned; a copy of Lumen Vertical goes with a copy of Lumen

*Settings and Live*
- *Settings* open on an *Overview*: what needs attention, in plain words and the worst first,
  each with the click that mends it (use the panel that is plugged in, resume, turn on smooth
  motion, unlock all sensors, read games' frame rates, turn on the weather, restart a service),
  then each part at a glance
- Every section says in a line what it holds and speaks plainly: *Smooth motion*, *Game mode
  and more* (game mode and its round report first), *Where the readings come from*; the
  technical rest (where the pictures go, a serial panel's port, the video program, the reading
  interval) is under *Advanced*. *Weather and place* starts with the place
- Smooth motion asks for the standby clip's name where it is set: *Use this name* takes the
  one the panel's own app gives it, and nothing is written before the click
- *Report a panel* in three steps: the app lists what is connected itself (by USB ids, never
  serial numbers), says how to run the check, and opens the form with the list filled in
- *Live* says in a sentence how the panel runs ("Runs smoothly at 50 fps", or slower than
  planned and what helps), with the numbers under it. Nowhere does the app ask for a command

*Everywhere*
- *Ctrl+K* finds every feature by the words people use, in English and German ("hochkant",
  "Bootlogo", "kopfüber", "Fehler melden", "flüssig"); an empty search suggests what most
  people come for. *Help* (? or F1) has the questions and answers, the issue form and every
  view's keys
- One header in every view: the search field after the tabs, each tab says what it is for,
  *Settings* is a button with its name, and it or Escape leads back to where you were
- The tray menu shows the themes by name, those made for the panel first, with the most used
  at the top
- Errors say what happened in plain words (a file another program holds, a full disk), never
  an exception's name. German calls each thing by one name, and every header button has a
  name for screen readers

**Fixes**
- Linux, with a tray of X11: *Quit* now and then took 15 s and ended the app the hard way,
  as the tray's loop missed the call to stop; Quit no longer waits for it
- On a bar on end, Design opened Lumen lying on its side at start while the panel showed
  Lumen Vertical
- *Settings*: a link to *Advanced* opens it, instead of landing on a closed card
- Start screen: writing the boot logo or the standby clip stopped with "command 99: unexpected
  reply 00 00 …". Before writing, the panel's folder is listed for the log, and the 9.2" sends
  that listing without the command's number in front; it is now read as it comes, and a panel
  that does not list its files no longer keeps either from being written
- Design → Pages and game mode's card in Settings: the list of screens for a page was one list
  from A to Z, Libre Panel's own mixed with SPUR II's and with screens for other panels (a
  0.96" one for a bar), and two themes of one name (a copy of yours, a plugin's) looked the
  same. The screens made for the page come first, then Libre Panel's, yours, each collection,
  a plugin's and those for other panels, each in its group; two of one name show their ids

## 0.5.6 — 2026-10-12

Three new screens for the bars: one for music, one for the weather and one clock with the
month, in digits or on a face; screens in turn; pages the panel switches to by itself, for
music and when the PC is idle; the panel's own boot logo and standby clip, the round report
and a redrawn logo in Libre Panel's look; and what plays and the volume without delay.

<p>
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.6/docs/media/encore.gif" width="49%" alt="Encore: the cover large with its colours behind the screen, the time with rolling digits and the volume as levels that rise">
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.6/docs/media/nimbus.gif" width="49%" alt="Nimbus: the weather now, the next hours and days, the moon and a small clock">
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.6/docs/media/almanac.gif" width="49%" alt="Almanac beside the month, then Almanac Analog with a second hand that glides">
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.6/docs/media/screens-in-turn.gif" width="49%" alt="Screens in turn: Almanac, Nimbus and Encore one after another">
</p>

![The 9.2" panel's own boot logo and standby clip in Libre Panel's look](https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.6/docs/media/start-screen.gif)

**New**
- Screens in turn: themes one after another, each for its seconds, minutes or hours, then
  from the top again (*Start → Screens in turn*, `[sequence]` in config.toml). A game's theme
  and the autopilot go first; choosing one theme stops them and keeps their steps
- Start screen (*Settings → Panel*): the TURZX USB panels' own boot logo and standby clip in
  Libre Panel's look, made for each panel's size, shown as they will look and put on the
  panel on a click (after a question; the factory logo can always come back), or downloaded
- Encore: what plays with its cover large and the cover's colours blurred behind the whole
  screen, the state in the panel's language, the time with rolling digits, its seconds and a
  line through the minute, and the volume as levels that rise as on a mixer (a crossed
  speaker while muted; no volume notice covers it)
- Nimbus: the weather now and the next hours, the next days with their moving symbols, rain,
  low and high, the moon as it is lit tonight with the days until the next full and new moon,
  and a small clock. Without a place, a calendar sheet with the month and a line that says
  where the weather is set
- Almanac: the time large beside the month with today marked and the week; Almanac Analog has
  a clock face whose second hand glides to each second instead
- Pages the panel switches to by itself: **Music** shows Encore while a track plays, and
  **Idle** shows Almanac (or Almanac Analog) when nobody has touched the PC for some minutes
  (5 by default). *Design → Pages* has a switch on every page but the normal one (game mode's
  page is the game service switching by itself, the round report's the memory service's
  report), and each page's theme is chosen from a list with the screens made for it first; the
  round report's screens are offered for its page alone. A game goes first, then its report,
  then music, then the idle clock; both new pages are off until switched on
  (`[modes.media]`, `[modes.idle]`)
- Game mode's screen is chosen from a list: on game mode's card in *Settings → Services*,
  and on the page cards of *Design → Pages* (a mode's page could only take the theme open in
  Design, with the + over the canvas, and was hard to find)
- Modules: *Volume* (a speaker, the level and levels that rise; upright in a tall module),
  *Moon* (large, with its phase and the days until the next full and new moon) and *Next
  days* (side by side when long, one under the other when tall or big)
- Themes: a clock face's second hand may glide to the second (`"hand": "glide"`, as a clock's
  rolling digits) or go round (`"sweep"`), for a millisecond or two a frame; the clock faces of
  the analog and world clock modules glide. Bars may rise as levels (`rising`), pictures be
  blurred into a backdrop of their colours (`blur`), and a text may be one of Libre Panel's own
  words in the panel's language (`translate`) and in capitals (`uppercase`); icons `volume` and
  `mute`. A smooth bar, ring or number may glide at its own pace (`glide_ms`) instead of the
  theme's `smoothing_ms` (the volume's do so by themselves)

**Changes**
- The round report after a game is in Libre Panel's look now: three cards (the round, its
  share at each frame rate, its highest values against the earlier rounds) in the colours
  and lettering of Lumen and Encore, without SPUR II's header of fans and clock. SPUR II's
  report stays as `spur-round-report` with the other SPUR II screens
- The logo, redrawn: its bars stand clear of the ring (the tallest cut into it), and the dark
  end of the ring is rounded like the lit one. It is one mark everywhere now, drawn from the
  same code: the app's icon and the tray, the app's header and the website (which showed
  another sign), the panel's start screen, the README and the repository's social preview

**Fixes**
- What plays reaches the panel without delay: the "now playing" notice comes in the frame the
  track changes (it waited for the next reading, up to a second), the new cover comes with its
  title (it followed up to a second later), and a seek in the player shows at once (after up
  to 5 s before; only the timeline is read for it)
- The volume, on every screen as on SPUR II's Studio: its number follows each step of the
  wheel at once (it lagged a third of a second behind), its bars, rings and levels glide behind
  it in a third of a second instead of stepping, and a number of it says MUTE (STUMM) at once
  while muted, in the warning colour. A screen that shows the volume or what plays itself gets
  no band of it rolling over it
- The log says at the start whether the volume comes in by events or by polling, and with
  `--verbose` one line for each change of what plays: what it was, the event that brought it
  and how many milliseconds after it the source had it
- Windows: starting Libre Panel a second time froze its open window ("not responding"). The
  window was set "on top" for a moment from another thread, which on Windows locked it up; it
  is now brought to the front the way Windows allows, by the start the user just clicked. A
  second start while the window is still opening no longer opens a second one, and a click
  while Libre Panel itself is still starting waits for it instead of doing nothing
- Design: a panel on end (portrait, a 9.2" bar at 480 × 1920) sat at the left of a frame as
  wide as the line under it, so the frame and its grid looked out of place. The frame now holds
  the panel in the middle, as it does on its side

## 0.5.5 — 2026-10-12

Fans in the look of your own fans, graphs as fluid as SPUR II's everywhere, and modules that
are easier to place.

**New**
- Fans: the rotor a fan widget turns may now look like Noctua's first NF-A12x25 (nine broad
  blades swept forward), the first 140 mm NF-A14 (seven blades) or Libre Panel's own fan (six
  round-tipped blades with a lit ridge round a hub with a ring of light), besides the nine
  blades of Noctua's G2 it always had. Each in the theme's colour or its own (Noctua's brown
  rotor in a beige frame with brown pads). *Settings → Sensors → How the fans turn* chooses
  the look and the colours for all fans and for each, with a picture of every look; a theme
  may set `look` and `paint` on a fan of its own
- Design: the *module grid* (View and snapping) moves and grows modules by whole cells
  (coarse, as the pictures of the modules show them), half ones (medium, the default) or each
  line of the theme's grid (fine, as before); Alt while dragging goes line by line

**Fixes**
- Graphs: every graph now moves 25 pixels a second, as SPUR II's (a step of half a pixel in
  every frame at 50 fps), in every theme and as a module, unless it sets its own `seconds`.
  Lumen's moved 8 px a second, Studio's network graphs 2, and they stood between their steps
  or blurred between them; Lumen's now show the last 19 seconds instead of a minute
- Design: a module from the library on a theme with a fine grid (Lumen's) was one sliver of
  it, hard to see or click. It now comes in whole cells, chosen, with its settings at once
- Design: the "Fan with speed" block read the graphics card's fan in three parts and named it
  with a fixed text. Several parts selected together that read one sensor now have one picker
  for all of them, and the block shows the fan's own name. The ring instrument's fan shows
  its sensor in the inspector, and its title is the fan's name too
- Windows: a setting changed just as the panel read `config.toml` (a service switched on or off
  right after another change) could be refused with "access denied": Windows cannot replace a
  file another reader holds open. The write now tries again a moment later

## 0.5.4 — 2026-10-12

The motion of the SPUR II mod: numbers that count, values in the next frame, graphs without
steps, and a clock whose digits roll.

**New**
- Clocks: a clock's `digits` may `roll` on the second (the old digit moves up and out, the new
  one comes in from below, soft at the edges; all that change roll together) or `fade`, for
  `digits_seconds` (0.42) after it, as the SPUR II mod's clocks do. The rest of the second the
  clock is its plain text, the same pixels as before. Finished lettering (facet, acrylic) rolls
  as it is lettered. The SPUR II themes, Studio and Lumen roll their clocks; others jump as before
- SPUR Studio: the seconds run under the clock fills its groove once a minute, without steps,
  with a soft head. `time.second` is the seconds of the minute at each frame's time, and a bar's
  `end_dot` gives a bar such a head

**Fixes**
- The processor's, graphics card's, memory's and network's numbers and the fans'
  speeds jumped once a second while the rings glided. Every number that shows an amount now
  counts to a new reading with its bars and rings, in the modules and in the built-in themes
  (`smooth`)
- LibreHardwareMonitor's readings came up to three seconds late and now and then one was
  skipped: the sensor service, its client and the panel's snapshot each kept their own second.
  A new reading now shows in the next frame, and the service is asked twice in each of its rounds
- Music: a new song, play and pause showed up to a second late; they now show in the next frame,
  and the position moves on at each frame's time
- Video mode: a slow graph (a minute across, as Lumen's) stood still for two or three frames and
  then stepped half a pixel. Its steps are now cut into parts, drawn ahead in the helper thread,
  so it moves on in every frame. Graphs that move a step a frame (SPUR II's) stay as they were

## 0.5.3 — 2026-10-12

Fans by their own names.

**New**
- Fan names: a mainboard wires its fan headers its own way, so a theme cannot know which fan is
  the intake. Each fan now goes by its name: one of your own (*Settings → Sensors → Fan names*,
  which shows each fan's speed now so that you can tell them apart; `[[hardware.fans]]` in
  `config.toml`), else the name FanControl gives it, else the sensor's own ("Fan #1"). Lumen and
  the SPUR II themes show it; the SPUR II themes no longer write "Intake", "CPU" and "Exhaust"
  beside the first four headers of every board. `GET /api/hardware` lists the fans,
  `POST /api/hardware` takes `{"fans": {"fan.lpc.fan_1": "Intake"}}`

## 0.5.2 — 2026-10-12

The mainboard's fans on Windows, and values that follow as fast as in the SPUR II mod.

**Fixes**
- Windows: the mainboard's fans, and the temperatures and voltages of its Super I/O chip, did not
  appear (only the GPU's fan did). LibreHardwareMonitor lists them only once an update has read
  them, and Libre Panel took the list before the first update and never again. Each part is now
  updated first, and sensors that appear later (a fan that starts turning, a graphics card's fan
  after its zero-RPM mode) are found within a minute, through the sensor service and inside
  Libre Panel alike
- Video mode: values reach a new reading in about half a second and then hold, as in the SPUR II
  mod, instead of gliding until the next reading (about a second): numbers, bars and rings follow
  a change twice as fast. A theme's `animation.smoothing_ms` sets it, as it does on still frames
- The app: a sensor this PC does not have no longer shows a made-up value in the sensor picker and
  the inspector. Sample values are greyed, marked, and `/api/readings` says `sample` for each
- The app: a module's resize handles stand at its new edges at once after a resize (they followed
  a preview later, so a quick second drag could start at the old edge), and keys typed right after
  Ctrl+K go into the palette, which gives the focus back where it was

## 0.5.1 — 2026-10-12

Fixes from the first installs of 0.5.0 on Windows, above all the app's window.

**Fixes**
- Windows: the app's window did not open. It died at once, before it showed, on every PC: it was
  given a PNG as its icon, which .NET cannot use as one. It now takes the program's own icon. A
  window that still cannot start (a broken WebView2) opens the app in the browser instead of
  nothing, and `logs/window.log` says why. The release build opens a real window on Windows
  before it is published (`libre-panel window --check --open`)
- A theme that `config.toml` names but that is not installed any more (removed, or one of a plugin
  that is gone) no longer leaves the panel dark until the file is changed: the panel shows its
  own theme (Lumen on the 8.8" and 9.2", Libre Default elsewhere), and the tray menu, its tooltip
  and *Start* name the missing theme and say how to choose another. `config.toml` stays as it is
- Windows autostart: a task named "Libre Panel" in Task Scheduler that is switched off, or that
  starts another program (a leftover of an older copy or of a mod), showed *Start with Windows* as
  on and kept the normal start from being written. Only Libre Panel's own task, switched on,
  counts now; another one is left alone, and *Settings → System* and `libre-panel autostart
  status` say how to remove it

## 0.5.0 — 2026-10-12

Libre Panel's biggest release: the panel moves, and an app of its own designs it.

![Lumen, Libre Panel's own theme, in video mode on a 9.2" panel](https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.0/docs/media/video-mode.gif)

**Highlights**
- **Video mode up to 50 frames a second**, on by itself on the 9.2" once the panel's standby clip
  is named (the downloads carry the ffmpeg it needs): numbers count, rings and bars glide, graphs
  scroll on every frame, fans turn at their speed.
- **Lumen**, Libre Panel's own theme, is the default on the 8.8" and 9.2" bars, and Libre
  Default (every other panel) and Studio are renewed in its look: values as light in milled
  grooves, faceted lettering, depth dust.
- **Cards** that change with a line of light: what plays (with the time left), else the weather
  with moving symbols, the next hours and the rain, else the day; the network card shows a
  download while one runs.
- **Notices and game mode**: the volume, a new track, warnings and devices as a band or a card;
  the tube between themes; a game with an entrance, PresentMon's frame rates and a round report.
- **The app**, in a window of its own: Start, Design with drag-and-drop building blocks, Look,
  Live, Settings for all of `config.toml`, Ctrl+K for everything; every theme moves to every
  panel size. The old browser editor is gone.
- **Out of the box.** The downloads carry what the features run, in a `tools` folder: ffmpeg
  (Windows and Linux), PresentMon and PawnIO's installer (Windows). The Windows setup installs
  the sensor service, the PawnIO driver and the frame-rate rights in three checked boxes, after
  one question for administrator rights; in the portable zip *Unlock all sensors* does the same;
  on Linux one click and one password (*Set up sensors and panel access*) lets your user use the
  panel and loads the driver of the mainboard's fans. Libre Panel itself runs without
  administrator rights.
- **Hardware read by Libre Panel itself.** Windows: LibreHardwareMonitor is built in, read inside
  Libre Panel or through the sensor service. Linux: the new `linux` source reads the kernel's
  chips, AMD and Intel graphics from sysfs and NVIDIA through NVML, with no root. The hardware's
  names are found by Libre Panel and can be typed over.
- **Optional services**, all off until you switch them on: notices, game mode, autopilot,
  devices, memory and round report, cooling analysis (read from FanControl), downloads.
- **Windows and Linux.** macOS is no longer supported.

<p>
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.0/docs/media/card-ignition.gif" width="49%" alt="Lumen's card slot: the playing track gives way to the weather, with a line of light between the two">
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.0/docs/media/game-entrance.gif" width="49%" alt="Game mode: the screen closes to a line, the game's name lights up, the game screen opens">
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.0/docs/media/app-drag-module.gif" width="49%" alt="The app's Design view: a module dragged from the library onto the panel, showing more as it grows">
  <img src="https://raw.githubusercontent.com/syntensa/libre-panel/v0.5.0/docs/media/app-look.gif" width="49%" alt="The app's Look view: a colour world for the whole theme, and a test notice">
</p>

**New: motion**
- What moves goes on from theme to theme: a value that glides when the theme switches glides on in
  the next one (the main loop keeps it; the app's previews have their own)
- Numbers glide too: a `metric` with `"smooth": true` counts to a new reading together with the bars
  and rings of its sensor
- Threshold colours fade in over a fifth of a second, and a bar and its number change colour
  together
- Graphs in video mode move on every frame: they draw the gliding value 25 times a second and move
  in half-pixel steps, and their newest point is the value the numbers show. `seconds` sets the time
  a graph spans in video mode, whatever the frame rate; a theme that comes on shows its graphs full
- A theme coming on is built and drawn once in the background while the panel goes on showing the
  one before, so a switch does not freeze a video. The first theme is drawn that way too, while the
  loop is built (the start waits for it two seconds at most), with the pictures of the fans' rotors
  and the bevels of faceted lettering made before the first frame, so the first frame takes a few
  milliseconds. Screens from plugins can load what their first frames need meanwhile:
  `Screen.prepare()`
- Frames stay on time while the PC is busy, as SPUR II keeps them: while it drives a panel, Libre
  Panel pauses less for garbage collection and, on Windows, asks for a 1 ms timer and runs the
  threads that feed a video panel above normal priority
- Drawing is faster: the rounded cards behind modules about five times (only their round corners are
  drawn three times larger), so a theme's first frame takes half as long; numbers that change a
  digit at a time about six times (each digit is drawn once and kept); bars and rings are drawn
  again only when they move by a visible amount, and pieces go onto the frame in place

**New: Libre Panel's themes**
- Lumen, Libre Panel's own signature screen for the 8.8" and 9.2" bars, in the app's colours and
  type on the dot grid of the app's stage. On the left what plays (the weather with its moving
  symbols and the next hours when nothing does, a calendar sheet when there is neither), in the
  middle the time with its seconds, the load of the CPU and GPU over the last minute as light that
  scrolls, and the fans turning with their speed, on the right lit rings for the CPU, GPU and RAM
  named after your hardware, over the network (a download in its place while one runs). Frames are
  flat lines; it keeps clear of the 9.2"'s hidden strip and moves to the other panels
- Studio, renewed: its card shows what plays, else the weather (the weather card, with its moving
  symbol and the next hours), else a calendar sheet, and changes with a line of light. The card is
  wider than 0.4's, and the rings sit 25 px further right; they are light in milled grooves, with
  the names of the processor, the memory and the graphics card under them. The clock, the date and
  the network keep their places
- Libre Default, renewed, the theme a new install starts with on every panel but the bars: lit rings
  and disk segments, a CPU history that scrolls through the last 30 seconds, numbers that glide and
  the app's colours; the corner that showed the weather in 0.4 shows what plays, else the weather,
  else the day

**New: the look**
- Values as light, for any theme, after SPUR II's look: a widget's `finish` and the theme's
  `look`. `"finish": "lit"` draws a bar's or a ring's value as light in its milled groove (a core
  running towards white in a soft halo: a pill with round ends on a bar with SPUR II's glow,
  kept inside a `glow_area` if it has one, a thin arc on a ring), a graph's line as light in a
  halo, a text's glow as light added over it as on SPUR II's headings (its `opacity` fades the
  letters, not the light), and the weather symbols from lit bodies, in the widget's colours
  and at its size (bars, rings, graphs, texts and icons; modules hand it to their parts)
- `look.grid` lays SPUR II's grid over the backdrop; `look.light` is one light for the panel:
  the sun, where it stands for the place in `[weather]`, glints on ridges, and a sweep of
  light runs across at the start, on the hour, on a new track and after a tube or entrance
  transition. The light layers are prepared before the first frame and kept in the cache
  folder. In the app: *Grid background* and *Panel light* under *Look*, *Finish* for a widget
- `"finish": "facet"` on `text`, `metric`, `clock`, `weather`, `countdown`, `bar`, `gauge` and
  `graph`: a flat top in the exact colour and a sharp bevel lit from the top left, like SPUR
  II's lettering. Lettering is bright metal that mirrors the sky above it (the accent) and the
  ground below (the background), with a light touch up to 28 px and the full look from 52 px;
  `"finish": "acrylic"` is the same lettering lit from within, as the "II" of the wordmark.
  Bars and rings are raised in a milled track; a graph's line becomes a ridge on the plateau
  of its fill with a halo of its colour (a slimmer ridge on a bar panel; the halo ends where
  SPUR II's does, and a graph that hangs from its top has it mirrored). Text keeps the pixels
  of the flat text; shapes are built once per size and colour, so it costs no more than flat
- Depth dust: `"look": {"dust": true}` lets fine grains fall from the letters, rails, rings and bars
  into the depth behind the panel, in the colour of what they come from, a few of them as soft
  discs. Nothing in the theme says where the sources are: the dust reads the frame the panel showed.
  `count`, `rate`, `depth`, `strength`, `colors` and `areas` (rectangles with or without dust) set
  it; *Look → Depth dust* has them. It is drawn on a video panel and in the app's preview, never on
  a panel that is sent changed regions, costs nothing while the theme has none, and adds a
  millisecond or two to a frame at 1920 × 480
- A `fan` widget: a rotor of nine lit blades that turns with a fan's RPM (calm and with inertia,
  standing at 0 RPM, dimmed without a reading) in a ring that shows its share of `max_rpm`, or in a
  square frame; *Fan with speed* in Design's library adds one with its name and value
- Weather symbols that move: the widget type `symbol` follows a weather code (`weather.code`,
  `weather.hour.3.code` ...) by day or night: the sun's rays turn, rain, drizzle and snow fall,
  clouds drift and breathe, stars twinkle, fog sways and a bolt flashes now and then, as on SPUR
  II's weather card. Flat, or with `"finish": "lit"` from lit bodies; `moving` and `offset` keep a
  row of them out of step. It moves where the panel is driven faster than once a second, and stands
  still in the app's preview
- Ridges: a `rect` with a `ridge` name is drawn as SPUR II draws its frames, a ridge with two
  facets under the guide light, the lit one glowing a little; rects with the same name are one
  ridge, joined at mitres. Rects without a name stay flat

**New: cards, notices and transitions**
- Cards, after SPUR II's Studio screen, as modules that adapt to any panel: `playback` (the cover,
  the state, title and artist, the app with its icon, the progress), `forecast` (a moving symbol,
  the day's range, the details, the rain and the sun, the next hours), `instrument` (a ring of light
  with its number inside and the readings of the part beside or below it, or a fan with its speed),
  `download` (what loads, its progress, the rate and the time left, the speed of the last minutes:
  the new widget type `downloads`, which reads the state of the `downloads` service) and `netcard`
  (the network, with a download in its place while one runs). Cards are lit by themselves (a
  module's `finish` is `auto`: its kind's own), their frames are flat thin lines, and where a module
  is too small for its card, the older module of its kind takes over (the weather module for the
  forecast card, the music module for the playback card). `time` on the playback card and the music
  module: `remaining` writes the time left at the right of the progress with a minus (`-2:24`), as
  SPUR II's Studio does
- `cards`, a slot that shows one card of several: the first that has something to show (a
  track that plays or was paused a short while, the weather, a download that runs), or by a
  rule of its own on a line (`forecast if weather.temperature`). A change is SPUR II's: a line
  of light ignites at the top edge, the card on show rolls up into it and the new one rolls
  down out of it, on the frame's own time, so it takes as long at 50 frames a second as at 5.
  The slot's frame is a thin line in the colour of the card on show: the cover's, the
  weather's, the network's. `slide` (seconds, 0: none): a new track on a playback card that
  stays on show moves in from the right while the old one moves out to the left, a gap
  between them that closes; the parts are made once and each frame moves and cuts them
- The band, a style for messages after SPUR II (`"toast": {"style": "band"}`, or *Look →
  Notices* in the app): a glowing edge ignites from the centre and the band rolls down from
  it, with a title, a cover or icon and a progress bar that glides; turning the volume changes
  it in place without blinking, another message rolls down inside the open band, and one
  already leaving rolls back up. It fits every panel from 3.5" to the 9.2" bar, either way
  round
- Two transitions after SPUR II, cheap for a panel's video encoder: `tube` (a line ignites at
  mid-height and opens onto the new screen, live) and `entrance` for a game or another mode (the
  screen closes to a line, the game's logo or name lights up while "Game mode" or "Game ended" types
  in, then the new screen opens). `transition` in `config.toml` takes both

**New: the app**
- A window of its own instead of the browser (pywebview: WebView2 on Windows, WebKitGTK on Linux),
  one at a time, keeping its size. A click on the tray icon and *Open Libre Panel* show it on
  *Start*, the tray's *Theme editor* and *Settings* on their views; `libre-panel start`,
  `libre-panel editor` and a second start open the same window or bring it to the front. Where no
  window can open (no WebView2 runtime, no GTK with WebKit, the Linux AppImage) the browser opens
  instead, and `libre-panel editor --browser` asks for it. With pip on Windows:
  `pip install "libre-panel[window]"`; on Linux see [Running in the
  background](docs/BACKGROUND.md#the-apps-window)
- *Start*: the panel at a glance (what it shows, its picture, pause, brightness, upside down), the
  themes made for it, one click each, the way on to Design, Look, Live and Settings, and what the
  panel could not read (the tray's sentence) with the way to its details. *All* is the gallery of
  every installed theme (built in, from plugins, your own), each drawn by the panel's renderer:
  Libre Panel's own and yours first, a set that belongs together (a theme's `collection`, such as
  *SPUR II · Legacy*) closed at the end; a pencil opens a theme in Design. On a first start (no
  `theme` in `config.toml`) it asks "How should it look?", without the tabs in the header (the views
  behind them have nothing to show before a theme is on the panel), with Libre Panel's own themes
  for the panel it found, or the one named under *Another panel*, the panel's default first and
  marked *Default*; *Start empty* and *Open a theme file* are there too
- *Design*, the theme editor: the panel in the middle; modules, building blocks and widgets from a
  library with pictures in the theme's colours, to drag onto it; a toolbar over the selection for
  what it shows, how it is drawn (light, facet, acrylic lettering, flat: those that show on it), its
  colour and size; a short inspector with the rest under *Fine-tuning*, the six looks in the theme's
  settings; corners that resize, snapping guides and steps (1, 4, 8 or 16 px), several widgets at
  once, layers with lock and eye, the theme's pictures and fonts. The panel's pages are tabs over
  it: the normal theme, game mode's, the round report's and those of plugins' modes, each with its
  frame rate. The sensor picker lists every key, also those a source reads only while a theme shows
  them (the volume, the rain text, the game's frame rate and what holds it down). The preview shows
  demo values unless *Live values* is on, with a round report, a game logo, a player icon and a
  download that runs, so that the widgets which show those are complete, and 1900 readings of
  history, so that the wide graphs are full. A theme that comes with Libre Panel is saved as a theme
  of your own, under a name you give it
- *Look*, the theme's look beside the picture of the panel: the six colour worlds and the
  palette; how rings, bars, graphs, lettering, icons and modules are drawn (light, facet,
  acrylic, flat) with their glow; the panel light (the sun, its strength, the sweeps and when
  they run); the grid; the depth dust with its colours and areas; how notices look (card,
  band, a plugin's), shown in the preview as a test notice. Every change is one undo step and
  the preview follows. Ridge frames are not offered; a theme that has some can make them flat
  under *Advanced*
- *Live*, what the panel shows and how it runs: its picture, the frame rate against the
  target, the data rate, the drawing time, the video queue and the faults; the sensor sources
  with their state and the hint about missing readings; the services with a switch each and
  *Restart*; test notices of every kind and what became of them; the end of the log. Pause and
  brightness are in the header. It polls the console API while it is shown
- *Settings* change `config.toml` for you, comments kept (a setting that is new to the file is
  written under the comment that explains it), so that nothing needs a text editor: *Panel* (the
  panel that is found; the video mode with what it still needs, its frame rate and the name of the
  standby clip, written only when you type it; brightness; upside down; under *Advanced* the driver,
  the picture file, the serial port and ffmpeg), *Sensors* (the sources, on and off and in their
  order; how LibreHardwareMonitor is read, with what it says about administrator rights and PawnIO;
  the reading interval), *Services* (each one on or off with its state, *Restart*, and the options
  it declares), *Weather and place* (the weather, its units and interval, and a place found by its
  name: the name goes to Open-Meteo's search only when you press *Search*, and the place is kept to
  about a kilometre; `[weather]` has `place`, the name the app shows for the coordinates), *Start
  and system* (starting with the system; the highest rights only when you ask and only for an
  administrator; the language) and *About* (the version, the licence, the notices, how to report a
  panel, the folders with *Open folder*). What the running app cannot take in by itself, the sources
  and the weather, says so and has a *Restart the panel* button; everything else is followed at once
- The video mode starts without editing `config.toml`: where the name of the panel's standby clip is
  all it lacks (a panel it is proven on, the 9.2", and ffmpeg found), *Start* asks for it once, on a
  first start and afterwards as a card, with the name the vendor app uses, `usr/data/standby.h264`, in
  the field. *Use it* writes `video.local_clip`, and the running panel switches to video mode by
  itself, without a restart; *Not now* writes no name. Nothing is written before the click, and
  either answer sets `clip_asked = true` under `[video]`, so it is not asked again. While it waits,
  the tray menu has a line, *Smooth motion: confirm the clip name…*, that opens Start at the card.
  *Live* says whether the video mode is on (with its frame rate) or what it lacks, as *Settings →
  Panel* does. `GET /api/clip` gives `{ask, name}`
- A Libre Panel that runs with the highest rights (as administrator or root) obeys what
  `config.toml` names, so there Settings do not change a setting that names a program, a library or
  a file (`video.ffmpeg`, the picture file `device.output`, a path under `[sensors.*]`, the files
  and folders a service's options name): the app says to set it in `config.toml`, which Libre Panel
  reads from your own folder
- The hardware's names: *Settings → Sensors → Hardware names* shows the processor, graphics
  card and memory names the sensors detect, and a text typed there takes their place on the
  panel (*Automatic* brings the detected one back). In *Design* the same field sits beside a
  widget that shows one of them. The app's server answers `GET /api/hardware` with the found
  and the written name of each part (`{"cpu": {"detected": ..., "custom": ""}, "gpu": ...,
  "memory": ...}`; `?refresh=1` asks the computer again), and `POST /api/hardware` sets any of
  `cpu`, `gpu` and `memory` (an empty text gives the found name back) through `config.toml`,
  comments kept
- Everything in the app is a command: Ctrl+K finds it by a few letters (themes, modules,
  sensors, panels, the language, the panel's controls), with the keys it has
- Two pages of the app's own, built in like the services and written with the plugin API
  (*Pages* in *Design*, or Ctrl+K). **Control**: the live picture of the panel, its numbers as
  tiles, each sensor source (LibreHardwareMonitor says how it is read, whether it has
  administrator rights, whether PawnIO is there), each service with a *Restart*, a test
  message of each kind with whether it shows or why not, the theme of the normal and the game
  mode in `config.toml`, the end of the log. **Autopilot**: the autopilot's rules and settings
  in `config.toml`, on and off, and which rule holds and what it sees. Without the background
  app (`libre-panel editor`) they say so
- The console API: the two pages are a JSON API that a screen of any design can call
  (`/api/plugins/control/` and `/api/plugins/autopilot/`, see [The console
  API](docs/ARCHITECTURE.md#the-console-api)): the live picture as JPEG or PNG, the numbers, the
  sources (LibreHardwareMonitor's mode, rights and PawnIO driver as data), the services with
  `enabled` and a state (`running`, `stopped`, `failed`, `not-installed`, `off`, `pending` until the
  app follows `config.toml`, `unknown`) to switch on and off and restart, test messages with their
  verdict, the theme per mode, the log, and the autopilot's rules
- How the panel is doing: the main loop measures its frame rate against the target, the time to draw
  a frame (median and slowest of the last 120), the data rate sent to the panel, and in video mode
  the blocks per second, the deepest queue the panel reported, the waits and the pictures thrown
  away, and counts USB errors, restarts of the panel and of ffmpeg. It is in `/api/app`
  (`panel.stats`), on *Live*, on the Control page and for plugins in `context.status()`;
  `context.sources()` lists the sensor sources and what they say about themselves. Measuring costs a
  few additions per frame and holds no lock. The panel chip in the header of *Design* and *Look*
  shows the frame rate against its target, the data rate and the drawing time (a number nothing
  counts, such as the data rate of a PNG file, is left out), marked when the panel cannot keep up;
  *Live* beside them opens the Live view

**New: services** (built in, each off until listed in `[services] enabled`)
- Services of the app's own: `notices`, `game`, `autopilot`, `devices`, `memory`, `cooling` and
  `downloads`. They are switched on with `[services] enabled` like a plugin's, work in the downloads
  without any package, and `libre-panel plugins` lists them as "built in"; their settings are in
  [the configuration guide](docs/CONFIGURATION.md#built-in-services)
- `notices` puts short messages on the panel: the volume while it turns (changing in place,
  "Muted"), a new track with its cover and the player's icon, sensors that cross a limit you
  set (`[[services.notices.warnings]]` with `warn` and `crit`, told once until the value has
  been below `warn`, and never twice within `quiet_s`), and "Panel restarted 21:05" after a
  restart that cleared a hung video decoder. The theme's toast style draws them (card or band)
  and `toast.off` leaves kinds out
- `game` is game mode: it finds the game you play, from a list of programs or Steam's library (read
  from `libraryfolders.vdf` and the `appmanifest` files on Windows and Linux; on Windows a game
  counts once its window has been in front), publishes `game.name` and `game.logo` (Steam's logo,
  cut out and not scaled, kept after the game until the next one), and switches to `[modes.game]`
  with the entrance; six seconds after the game's program ended it switches back. Without the
  entrance (`entrance = false`) a "Game mode" message says so
- `autopilot` picks the theme by rules in `config.toml` (`[[services.autopilot.rules]]`, each
  naming a theme, the first that holds wins): music playing, the microphone in use (Windows),
  the mean CPU or GPU load over a time, a program in front, the time of day. A new choice must
  hold for 8 s and a theme stays for 20 s, the load does not count for the first four minutes
  after the system started, and it rests in game mode
- `devices` (Windows): messages when a removable or USB/SD/MMC drive, a USB device (a phone
  with its maker's name) or a game controller comes or goes, a controller's battery runs low,
  a drive is nearly full (`min_free_gb`, `min_free_percent`) and an SSD runs hot
  (`ssd_warn_c`). Only changes are told, never what is plugged in at the start; a stick is one
  message, not two; four changes at once (waking from sleep) are taken in silently; Windows'
  own notices bring the look at once, with a slow poll for what was missed. Nothing is opened
  for data. The messages have drawn icons (`usb`, `stick`, `phone`, `ssd`, with the existing
  `gamepad`) that also go in any icon widget
- `memory` keeps what happens at the desk in a SQLite file on this PC: a row a minute (means
  and highest values of load, temperature, power, clocks, memory and network; how long music
  played, never what), a row per game (frame rates, how long at which rate, what held it back,
  the highest temperatures), the cooling state whenever it moves (temperatures, power, each
  fan's speed and duty, what each FanControl curve reads) and every change to FanControl's
  curves (read only). One sample a second, one writer thread with a bounded queue, WAL mode,
  730 and 180 days kept (`keep_days`, `cooling_days`). No title, window title or file name is
  read, and nothing leaves the PC. While a game is played it publishes the totals once a
  second as `session.*`: `session.time` (seconds played), `session.fps` (the mean frame rate so
  far), `session.level.<n>` (the share of the time at each frame-rate range in percent, as
  `report.level.<n>`) and the highest value since the game began (`session.cpu_temp_max`,
  `gpu_temp_max`, `gpu_hotspot_max`, `cpu_power_max`, `gpu_power_max`, `vram_used_max`), gone
  with the game
- A round report when a game that was played for 3 minutes with frame rates ends: the round
  against the last 10 of the same program, published as the state `report` and as `report.*`
  readings (with `report.count`, `report.frametime_delta`, `report.limit.gpu`, `.cpu` and
  `.cap` as shares in percent, `report.<peak>_mean` and `_delta` for each highest value, and
  `report.level.<n>.mean`), and shown with the theme `report_theme` for 30 s (priority 10,
  normal mode only); a new game ends it at once. The data is described in the plugin guide for
  screens that draw it otherwise
- `round-report`, the plain built-in theme (1920×480) the round report shows, in the look of
  SPUR II's report screen: the average frame rate large and its distance from the earlier
  rounds, the 1% low and the frame time, who held the rate down as a bar in the colours of the
  GPU, the CPU and the frame limit, the share of the round at each frame rate with a white tick
  on each bar where the earlier rounds' average stands, the game's logo at the top right beside
  its name (the name has the whole width where there is none), and the highest temperatures
  and power against their average. The first round of a game shows no comparison and says so
- `cooling` checks FanControl's fan curves against what the PC really did (the memory's cooling
  state, weighed by time) and says what to change: a curve that reads the sensor of another
  device (found by calculating back, from the duty a fan had, the temperature its curve must
  have seen), a mix that does not pass on the higher part, a temperature over your limit in a
  game, a fan that oscillates or runs higher than it needs on the desktop, cooling that slowly
  gets worse. Each recommendation names the data it rests on, and since FanControl was last
  changed it says what that change did. Read only: FanControl's file and the memory's database
  are opened for reading, nothing is changed or sent; devices come from the readings, limits
  from `limits`. It answers an editor page or a script with the analysis as data and a
  plain-text report in English and German
- `downloads` notes what is downloading: Steam's games and updates (read from its
  `content_log.txt` and `appmanifest` files, with the network's download as the speed) and the
  part files of browsers (`.crdownload`, `.part`, `.partial`) in the Downloads folder
  (Windows: the shell's folder; Linux: `xdg-user-dir DOWNLOAD`). It publishes the download
  that matters most as the state `downloads`: progress, speed, the last three minutes of speed
  and the time left, for a screen that draws a download card. Nothing below `min_mb` (50)
  counts, the browser's history is never read, and nothing is written

**New: sensors**
- `load`, a sensor source for the CPU and GPU load ten times a second: bars and graphs follow
  the load as it happens instead of once a second. The GPU load (Windows, any vendor, no
  administrator rights) is the one Task Manager shows. It runs only while a theme shows
  `cpu.load` or `gpu.load`; in an existing `config.toml` put it before the other sources in
  `[sensors] providers`
- `audio`, a sensor source for the volume: `audio.volume` (0 while muted) and `audio.muted` of
  the default output, read on every frame so a volume bar follows the volume keys at once.
  Windows (no extra program; it follows a changed default device) and Linux (`wpctl` or
  `pactl`). It runs only while a theme or a service shows `audio.*`, and is in the default
  `[sensors] providers` on both; in a list of your own add `"audio"`
- LibreHardwareMonitor inside Libre Panel (Windows): the downloads carry its library and read it
  themselves, so the GPU, temperatures, power and fans need no LibreHardwareMonitor that runs as
  administrator with its web server turned on. `mode` under `[sensors.librehardwaremonitor]` is
  `"auto"` (the default: inside Libre Panel where that is possible, else its web server),
  `"inprocess"` or `"webserver"`. With pip: `pip install "libre-panel[lhm]"`,
  `packaging/windows/fetch_lhm.py` and `dll_dir`. Only the hardware a theme on the panel shows is
  read, once a second. The libraries (LibreHardwareMonitor, MPL-2.0, and its companions under
  Apache-2.0 and MIT; see [NOTICE.md](NOTICE.md)) are fetched from NuGet when the Windows downloads
  are built, each checked against a fixed SHA-256; they are not in the repository. A download that
  cannot use its library (damaged, or deleted by a virus scanner) reports that as the source's
  `error` and does not ask a web server that is not there. More: [Windows
  sensors](docs/CONFIGURATION.md#windows-sensors-gpu-power-fans)
- The CPU's temperature, power and clock, the RAM temperature and the mainboard's fans need
  administrator rights and LibreHardwareMonitor's driver PawnIO ([pawnio.eu](https://pawnio.eu)).
  The sensor service (below) has both, so that Libre Panel itself needs neither; read inside
  Libre Panel they need it to run as administrator (`libre-panel autostart enable --elevated`).
  Without them those readings show "--", never 0, and a LibreHardwareMonitor web server that does
  have them fills in. `libre-panel sensors` and `libre-panel doctor` say which of the two is
  missing, and so does one plain sentence in the user's language when a Windows PC gives no
  temperatures (no administrator rights, no PawnIO driver, the reader did not start, its web
  server not running): a line under the status line of the tray menu and in the tooltip of the
  icon, `hint` in the panel's state (`/api/app`, `GET control/panel`) and on the
  LibreHardwareMonitor row of `GET control/sources`. It keeps quiet while LibreHardwareMonitor
  starts and about what nobody can change.
  `libre-panel sensors --check-lhm` tests that the library loads
- The sensor service (Windows): `LibrePanelSensors`, a small Windows service that runs
  LibreHardwareMonitor as LocalSystem on every kind of hardware it knows (the CPU's temperature,
  power and clock, the mainboard's temperatures and fans, the memory's and the drives'
  temperatures, fan controllers, pumps, power supplies) and hands the readings to Libre Panel over
  a local pipe, so Libre Panel itself needs no administrator rights for them. It only reads: two
  requests (hello, read) as length-prefixed JSON with bounded sizes and a rate limit; people
  signed in at the PC may ask for readings, nobody can change anything through it, network logons
  and other computers are refused, and Libre Panel talks only to the service's own process. It
  reads only the hardware the themes show, and nothing while nobody asks. `mode = "service"`
  under `[sensors.librehardwaremonitor]` asks it alone; `"auto"` prefers it wherever it is
  installed, reads the other ways while it does not answer and lets a service installed later
  take over. What it may do and why it is safe: [the sensor
  service](docs/BACKGROUND.md#the-sensor-service)
- The Windows setup installs for all users and sets up what the sensors need, in three checked
  boxes that say what each is (English and German): the sensor service, the PawnIO driver (from
  the download) and *Performance Log Users*, which game frame rates need. *Install for me only*
  installs without administrator rights as before, and an update keeps the way it was installed.
  The uninstaller stops and removes the service and takes back the group membership it gave
- `libre-panel system-setup --service --pawnio --perf-log-users` (as administrator; `--remove`
  takes it back, `--status` needs no rights): the one way the setup and the portable zip set these
  up, which may run again without harm
- *Unlock all sensors*: where a Windows download runs without the sensor service (the portable
  zip, an install for one user), a card on Start and *Settings → Sensors* run `system-setup` after
  one question of Windows (UAC). *Settings → Sensors* shows the service, the PawnIO driver and
  whether game frame rates may be recorded, and sets the service up again or removes it.
  `libre-panel sensors --check-service` asks it for readings
- Drive temperatures (`temp.nvme.*` and the like) through the sensor service: the Windows
  downloads carry LibreHardwareMonitor's DiskInfoToolkit 1.1.2 (MPL-2.0) and BlackSharp.Core 1.0.7
- The names of the processor, the graphics card and the memory (`cpu.name`, `gpu.name`, `mem.name`)
  are found by Libre Panel itself, on Windows and Linux, once at the start, with no administrator
  rights and no other program: from the registry and the firmware's SMBIOS table on Windows, from
  `/proc`, `/sys` and the system's `pci.ids` on Linux (and the SMBIOS files, where the user may read
  them). They are shortened for a panel, "Ryzen 5 7600", "Core i7-12700K", "GeForce RTX 4070",
  "Kingston DDR5-5600 32 GB"; where the memory modules cannot be read `mem.name` is the size, "32
  GB". The new `hardware` source is always on, adds nothing to a frame's time and wins over
  LibreHardwareMonitor's names, which are shortened the same way and fill in where it finds none
- `[hardware]` in `config.toml`: `cpu_name`, `gpu_name` and `memory_name`. Text there is the
  name, as written (one line, 100 characters at most); empty means the name found. A changed
  `config.toml` is taken while the panel runs. The names never go to the log or into the
  report of `libre-panel doctor`
- `media.app_icon`, the icon of the program that plays, next to `media.cover` (an image widget:
  `"src": "@media.app_icon"`), and the small badge on the cover of the "Now playing" message.
  Windows: the logo of a Store app, else the icon of the running program; Linux: the PNG of
  the player's desktop entry. Found once per program and nothing is sent anywhere
- `media.remaining`, the time left of a track in seconds (its length less where it is; none
  where a player does not tell the one or the other)
- What is playing (`media.*`) follows Windows' own reports of a new track, a pause or another
  player, so a new track shows at once; the cover is read when the track changes, a look every five
  seconds is the safety net, and the position moves on by itself. Linux asks once a second
- `mem.free` (psutil, what programs can still take; used and free add up to the total),
  `mem.temp` (LibreHardwareMonitor: the hottest memory module's own thermal sensor, with the
  administrator rights and PawnIO the CPU's temperature needs) and `mem.speed` (what the memory
  runs at in MT/s, from the firmware's SMBIOS table, the same one that names the memory; Linux
  where it may be read). What a PC cannot give shows as `--` with its name; the RAM's
  instrument card has these rows
- `gpu.hotspot` (LibreHardwareMonitor: the "GPU Hot Spot" sensor of the card `gpu.temp` is read
  from)
- `game.frametime_peak`, the longest frame time since the last reading (so a stutter between two
  readings shows, and a graph of it never stops while a game runs), and `game.limiter`, `cpu`, `gpu`
  or `cap`: who holds the frame rate down, judged from how long the CPU and the GPU wait for each
  other (PresentMon 2). With the `game` service on, the `game.*` readings count the frames of the
  game it found, not of the program with the most frames
- `weather.rain.minutes` and `weather.rain.text`: the rain of the next two hours from
  Open-Meteo's 15-minute precipitation. The minutes count to the rain starting or stopping;
  the text says so ("Rain in 20 min", "Rain stops in 40 min", "No rain for the next 2 h"), in
  German too. The request still carries only your coordinates; the answer is a little larger
- **Linux reads its sensors without root.** The new `linux` source (in the default list, ahead of
  psutil, which leaves the kernel's chips to it) reads the hwmon chips from sysfs: the processor
  (`cpu.temp` from k10temp, coretemp or zenpower, Tdie before Tctl), the mainboard's Super I/O chip
  with its fans named as Windows names them (`fan.lpc.fan_1` ..., so Lumen and the SPUR II screens
  show them), NVMe and SATA drives, and the memory modules (`mem.temp`, DDR5's `spd5118`, DDR4's
  `jc42`). The keys of temperatures and fans stay those psutil gave. Files are found once and a
  rescan every ten seconds finds chips that appear; drives are read by a thread of their own,
  SATA drives (`drivetemp`) only while a theme shows them, as a drive in standby can wake when it
  is asked. `[sensors.linux]` has `gpu` (pick the card by a part of its name) and `nvidia = "off"`
- `cpu.power` on Linux, from the energy counters of RAPL (Intel and AMD) where the user may read
  them, else from zenpower, fam15h_power or amd_energy. Since 2020 the kernel keeps the counters
  from everyone but root (the PLATYPUS side channel); opening them is off unless you say so
- The graphics card on Linux, all of `gpu.*`: **AMD** through amdgpu (edge, junction as
  `gpu.hotspot` and memory temperature, fan in RPM and per cent, power, both clocks, video memory,
  the load), **Intel** (i915, xe) through hwmon and sysfs (power from the energy counter, the
  temperatures a driver gives, the clock), **NVIDIA** through NVML, loaded from the driver's
  `libnvidia-ml.so.1` with ctypes (no extra package): temperature, fan, power, load, video memory,
  clocks. New keys: `gpu.fan.percent` (where a driver tells only per cent, NVIDIA's before 555;
  `gpu.fan` stays RPM and is missing then, not made up), `gpu.mem.total`, `gpu.mem.freq`,
  `gpu.mem.temp`. A card that is powered down to save energy, as a laptop's second one, is never
  asked; `gpu.load` is measured ten times a second by `load` here too (AMD, NVIDIA)
- **`libre-panel system-setup --linux`**: one command, one password, for what needs root. It is
  the command of Windows' sensor service too, with the flags of its own system (`--linux` is taken
  for granted on Linux unless a flag of Windows' is given; `--remove` and `--status` mean the same
  on both). It lets your user use the TURZX USB panels (the udev rule, applied to a panel that is
  plugged in, so nobody replugs), loads the Super I/O driver of the mainboard (`nct6775`, `it87`
  or `nct6683`, tried in the order that fits the maker, only on a desktop board, the first that
  finds its chip stays) and `drivetemp` for SATA drives, and keeps them in
  `/etc/modules-load.d/libre-panel.conf`. A driver is never given a parameter or forced (a
  firmware that keeps its chip, "resource busy", is said, not overridden); what `sensors-detect`
  recorded counts more than the guess. The processor's energy counters open only with `--rapl`.
  `--remove` takes it all out, `--dry-run` says what it would do, `--json` reports every step; a
  second run changes nothing. It asks with `pkexec` (polkit's own password window) or, in a
  terminal, `sudo`; the root side works out its plan itself and takes nothing but its switches
- The app offers it where it offers *Unlock all sensors* on Windows, through the same route
  (`/api/unlock`): *Start* shows a card while the panel may not be used, there are no fan
  readings or the processor's power is not readable (with *Not now*), and *Settings → Sensors*
  has *Set up sensors and panel access*, always (also *Remove again* and Ctrl+K). Both say
  exactly what the button does, in your language, and give the command for a terminal where
  there is no password window. The AppImage asks for rights as the AppImage file itself (its
  mount is closed to root), with the environment of its bundle left out

**New: themes and widgets**
- `needs` can compare a reading with a number (`media.playing=1`, `cpu.temp>80`) or a text
  (`key=text` holds while a reading is that: `game.limiter=gpu`; numbers count by value, texts
  in any case), ask for a picture a source or service has (`@media.app_icon`, `@game.logo`;
  `@name`), each with `!` in front for the opposite; a state that a service has taken back
  counts as no value. A game's name can stand where its logo is missing (the game service's,
  else the program PresentMon counts), and a word in the colour of whoever holds the frame rate
  down shows only while it does
- The colour `@cover` is the colour the cover on show carries (bars, rings and icons follow the
  track), and `play`, `pause`, `up` and `down` are icons
- Graphs: `fill_alpha`, how opaque the fill is, 0 to 1 (0: the default, a flat fill a quarter, a
  fade 0.45 at its top); `direction` `down`: the curve hangs from the top edge and is filled from
  there, as SPUR II draws the download below the upload; `inset` off: the range spans the whole box,
  as in SPUR II's charts (the line keeps a line's width inside by default); `end_dot`, a radius in
  px: the line ends in a dot of its colour at the newest value, with the graph's glow around it,
  drawn in quarter pixels so that it glides with the value, in video mode too
- A `bar` takes a `mark`, a second reading drawn as a thin line across it at its value on the
  bar's scale (`mark_color`, `mark_width`), in any finish, and an `image` takes `align`
  (`left`, `center`, `right`) for a picture that does not fill its box
- Format specs `{value:gb}`, a size in GB whatever unit the reading comes in;
  `{value:rate}` with `{value:rate_unit}`, a data rate as SPUR II sets it, its number and its
  unit apart (519 and KB/s, from 1 MB/s 1.2 and MB/s); `{value:upper}`, a text in capitals
  (`{label:upper}` a reading's name) for headings that follow the language of the panel. A
  `clock` sets its weekday and month in capitals with `"uppercase": true` (MONTAG · 28.
  SEPTEMBER)
- Liberation Sans ships with Libre Panel (`builtin:LiberationSans-Regular`, `-Bold`): its
  letters are as wide as Arial's, so a layout made for Arial stays in place
- The RAM modules (ring, big number, history) show the memory's name (`mem.name`) under their title
  as the CPU and GPU modules show theirs, and the System module lists it as a fourth row where there
  is room

**New: the SPUR II collection** (`"collection": "SPUR II"`, the screens of the private project
Libre Panel grew out of, for the 1920 × 480 bars, rebuilt as plain themes)
- *SPUR Classic* (`spur-classic`): SPUR II's classic screen, rebuilt from its geometry with the look
  and the finishes: two load charts with raised curves in flat frames, the CPU and GPU sections, RAM
  (its heading names the memory, its temperature is `mem.temp`) and network in staggered boxes,
  values as light in their milled grooves with SPUR II's glow, glowing headings, the faceted
  wordmark, the turning fans and the clock above, the grid and the depth dust
- *SPUR Horizon* (`spur-horizon`): the CPU's load growing up from a midline and the GPU's down
  from it across the whole panel, 70 seconds as a landscape with a mark every ten seconds and
  a dot at each curve's end, tiles below for CPU, GPU, RAM, network and what plays, the fans
  and the clock above
- *SPUR Header* (`spur-header`): SPUR II's game screen with the classic frame: the frame rate large
  and the 1% low in the header beside the game's logo (its name where it has none), the CPU's and
  GPU's load as charts, RAM and the GPU's temperatures (the memory's from `mem.temp`), and below,
  where the network was, a chart of the longest frame of each moment, who holds the frame rate down
  (in the colour of its chart) and the volume
- *SPUR Focus* (`spur-focus`): SPUR II's Focus screen for a game, the frame rate in 150 px with
  the game's logo or name over it and its course over 35 seconds beside it, the CPU's and
  GPU's load as small charts, and FRAMES (1% low, frame time, who holds the rate down), CPU,
  GPU and system below
- *SPUR Session* (`spur-session`): SPUR II's Session screen for a game: the time played, the
  average frame rate large with the frame rate now, the 1% low, who holds it down and the last
  ten minutes of the rate, the share of the time at each frame rate, and the highest
  temperatures, power and video memory since the game began beside what they are now (the
  `memory` service's `session.*`)
- *SPUR Cockpit* (`spur-cockpit`): SPUR II's Cockpit screen on its 40 px grid: the CPU's and
  GPU's load as two equal charts, the RAM as a ring beside them, and CPU, GPU, memory and
  network in four columns of equal width
- *SPUR Studio* (`spur-studio`): SPUR II's Studio screen made of the cards on a grid of 40 × 48
  cells that puts them within a few pixels of where SPUR II has them: the card slot in the
  middle (what plays, else the weather, with the line of light between them and a new track
  sliding in in 0.55 s), three ring instruments for the CPU, GPU and RAM (the RAM's FREE, TEMP
  and FREQ as SPUR II shows them, in place of USED, TOTAL and SWAP), the network card (a
  download while one runs) and, as plain widgets, the large clock with the seconds, the date
  and the volume. Its playback card counts down the time left

**New: plugins**
- Services do not poll: `host.on("sample", callback)` hands them every new snapshot of the readings
  (a slow callback gets the newest one, never a backlog), and what a service publishes reaches the
  next frame instead of the next reading, so `set_mode` or `show_theme` right after a `publish` is
  drawn with the value in. `host.on("fresh", callback)` (`snapshot=`, `keys=`) tells a service on
  the frame a reading of a source that follows on every frame (the volume, the fast load, what
  services publish) changed between two samples, and only then; it comes in the thread of `sample`,
  one callback after the other, and a slow one gets the newest with all the keys that changed
  meanwhile
- `host.publish_state(key, value)` keeps a dict or list as JSON with the time it was published,
  never smoothed and never in a graph's history; `snapshot.state(key)` and `context.state(key)`
  read it back. `host.want("media.*")` tells the sources that work on demand (what is playing,
  the volume, the load) that a service reads them
- `host.notify` says whether the message will show: it returns a `Delivery`, true when it will,
  else with the `reason`: the theme switches the kind off (`"theme"`), the screen shows it
  itself (`"screen"`) or no panel is connected (`"no-panel"`). A page sends one with
  `context.notify(...)`
- A toast style says how long a toast stays (`lifetime`) and how long one without its own time holds
  (`hold_s`), and keeps what it knows across theme switches; a transition can hide toasts while it
  plays (`toasts = "hide"`) and decide case by case what a switch does (`on_switch`), and a mode
  change that brings a transition of its own keeps it while a transition that follows switches
  plays; `context.image(key)` gives a published picture. A message on show when a screen comes that
  shows its kind itself goes on unseen and comes back with the next screen; without a queue
  (`"queue": false`), messages that come at the same moment are decided one after the other (a
  warning that comes with a volume change takes over from it at once)
- Editor pages: `context.background` says whether the background app serves the editor (the panel
  and the services run only there), `context.shown_frame()` gives the picture on the panel now,
  messages and transitions included, `context.log_tail(lines)` the end of the log the tray app
  writes, and `context.elevated` whether Libre Panel runs with the highest rights (a page then
  leaves what names a program, a library or a file to `config.toml`, as the app's Settings do). A
  page may answer with a file (`(status, bytes, type)`), and pages that write `config.toml` ask the
  app to follow it with `context.follow_config()`. Pages get the app's colours (its teal and amber,
  its grey) and its typeface, Barlow, so that a page inside the app looks like part of it;
  `/static/editor.css` keeps its names. `GET /api/sensors` also lists the pictures a source has
  (`media.cover`, `media.app_icon`, `game.logo`), marked `"picture": true`, for an image's `"@key"`
- `set_config_value` writes lists too (`"services.enabled"`) and replaces a list that runs over
  several lines, the new `set_config_tables` writes an array of tables such as
  `[[services.autopilot.rules]]`, and `edit_config` makes several such changes in one write.
  They keep the rest of `config.toml`, compare the new file with the old one, and refuse what
  they cannot edit safely
- A sensor source can win over sources before it for some keys (`overrides`), and gets the
  loaded configuration in `follow_config(config)`, when it is made and whenever `config.toml`
  changes while the panel runs
- Light and finishes: light edges the panel light glints on
  (`libre_panel.render.look.LightEdge`), from a widget type's `edges()` or a screen's
  `context.light_edge()`; finishes of their own with `libre_panel.render.finish.register`;
  `libre_panel.render.facets.groove_bar` and `groove_ring`, the milled groove of a bar or a
  ring (a floor of exactly the colour and a bevel lit from the top left), cached
- `libre_panel.clock()`, the clock of `now` (`time.perf_counter`); `snapshot.now` is the wall time
  of the frame that is planned, not of the moment its drawing begins, so a seconds clock ticks on
  the frame that is due
- The main loop draws one frame at a time through `MainLoop.step(now)` (in `libre_panel.app`), with
  the sensor hub, display, host and clock given: tests and plugins' test benches drive the real loop
  frame by frame instead of copying it
- `libre_panel.services.fancontrol`: FanControl's curves, fans and the sensor each curve reads,
  from its configuration file (found from the environment or `fancontrol = "..."`; opened for
  reading only)

**New: tools**
- `tools/compare_reference.py` draws a theme with given readings and compares it with a picture
  of the same screen: the share of pixels that match, overall and per region, the pictures
  side by side, their difference and enlarged crops
- `tools/motion_bench.py` leaves the warm-up out (`--warmup`), times the frames a sweep of light
  runs over on their own line, and takes `--dust`, `--finish facet` and `--fans N`: it runs
  each theme with and without that look, side by side frame by frame, and prints what the look
  adds to a frame
- `tools/readme_media.py` makes the GIFs, videos and posters of the README, the website and
  forum posts from recipes, with demo values only, and `tools/check_pages.py` checks that the
  README, the website and the release notes show only what a recipe makes and puts the website
  together

**Fixes**
- The app's local server (127.0.0.1) answered every program of every user of the PC: a `GET` needed
  nothing, a `POST` only the header `X-Libre-Panel: 1`, which any program can send. Every request
  now needs a secret token that is new at each start of Libre Panel, in the header
  `X-Libre-Panel: <token>`, `GET` as well; only the app's own files come without it. It reaches the
  app in the address (`#token=…`, which a browser never sends to a server), and the programs of your
  own account (`libre-panel quit`, the window the tray opens) in `private/editor.json` in the
  settings folder, which only you can open. A bookmark of an earlier run's address says the token is
  missing and what to do, and a request that a browser sends from a page of another origin is
  refused. See [Running in the background](docs/BACKGROUND.md#who-can-talk-to-the-app)
- On Windows another program could bind the app's local port too and receive its requests; the port
  is Libre Panel's alone now
- A Libre Panel that starts with the highest rights (`libre-panel autostart enable --elevated`) runs
  what `config.toml` and the plugins in its settings folder name: `autostart enable --elevated` and
  the log now warn when other users can change that folder (one made directly under `C:\` can be
  changed by every user of the PC; see [Windows: starting with the highest
  rights](docs/BACKGROUND.md#windows-starting-with-the-highest-rights))
- PresentMon is no longer looked for in the downloads folder: Libre Panel may run as administrator,
  and it started any `PresentMon*.exe` found there. Name it in `[sensors.presentmon] path`, put it
  in `PATH`, or install it
- PresentMon began when a theme first showed the frame rate, too late for a game with an anti-cheat,
  which refuses a new recording session while the game runs. It now runs for as long as the `game`
  service is on or a theme shows `game.*`, ends with Libre Panel however that ends (a Windows job),
  and waits longer and longer after a start that fails (no administrator rights)
- LibreHardwareMonitor's web server on this PC is asked directly, past a proxy set for the system,
  which could not reach it. When the web server stops answering, its readings go after 5 seconds
  (`stale_seconds` under `[sensors.librehardwaremonitor]`; 0 keeps them) and the panel shows "--",
  not the last numbers for ever; the log says so, and when they are back
- The music module's cover (an image widget with `"src": "@media.cover"`) was looked for only while
  something else asked for it, and an old cover could stay on show with the next track. An image
  widget that shows a picture of a source (in `src` or on a line of `slides`) counts as reading it
  now
- A NaN or infinite reading (a payload "nan" from MQTT or Home Assistant) showed as "nan" and left
  the bars and rings of its sensor empty for good, and an integer too large for a float (400 digits)
  made its widgets fail with a warning at every frame. Both are no reading now: the numbers show
  "--", what needs the reading hides, a graph has a gap (and a weather code that is no number is a
  cloud)
- A `config.toml` with a table or a list of the wrong kind (`device = "turing-5"` where `[device]`
  belongs, `weather = true`) or not saved as UTF-8 ended the app at its start. It is an error of the
  config now: the app starts, says what is wrong, and goes on once the file is fixed
- A theme file of the wrong shape (a string where an object belongs, a list as a widget's `type`,
  `1e999` for a whole number) stopped the panel loop instead of being refused like any other mistake
  in a theme; named by a service or a mode, it took the panel down every few seconds. Now the panel
  keeps its theme and the log says why
- Saving a theme that could not be written (text with half an emoji in it, a full disk) emptied its
  `theme.json` first. Such text is refused with a message now, and a theme is written whole or not
  at all
- Two changes to `config.toml` at the same moment (the tray's brightness while the app saves a
  setting) undid each other; a change now waits for the one under way
- Services follow `config.toml` whenever the panel loop starts and whenever the file loads, also
  when its theme does not: a service switched on, off or given other options while the panel was
  paused, in a `config.toml` that did not load at the start, or saved together with a theme name
  that does not exist, stayed as it was until the file changed once more
- A panel loop that could not start (an unknown `driver` in `config.toml`) left the sensor sources
  it had started running, and the app tries again every 30 seconds, so their threads piled up. The
  display is made first now
- While the panel was unplugged, every message of the services (a music message with its cover among
  them) piled up in the main loop for as long as that lasted. The newest 20 wait in the services'
  queue now and show when the panel is back
- A notice on the card (the default look) with a `payload["color"]` that is a palette name
  (`"@net"`, as the plugin docs have it) or a colour nobody can read was not shown at all. The card
  takes the accent as the band does now (`#rrggbb`, `@name` or a tuple, else the level's)
- A theme with a slideshow of a folder kept every picture it had shown, each as fitted to its box:
  2000 photos of a bar's size took 7 GB. A renderer keeps up to 64 MB of them now and reads the
  others again when their turn comes
- Video mode: a graph whose sensor goes missing or reads nothing moves on with a gap (it repeated
  the same window, and with `per_frame` ran on as a flat line), and where many widgets move, what
  lies under a graph is no longer laid anew on most frames
- Moving a theme to another panel: Pico no longer fails on the 5.2", 8" and 12.3" panels
  (`glow_radius` must be 0 to 64: the glow, shadow and backdrop blur stop at 64 now), a `moon`
  widget and a text's `max_width` scale with the panel, and a rule in the last column of a much
  smaller panel (the 0.96") stays on its frame
- Modules keep the alpha of a palette colour (a translucent `track`, `surface` or `line` was made
  opaque)
- A page that stayed open while Libre Panel was started again (a browser tab, which has the
  token of the run before) said "Libre Panel does not answer … this page tries again by
  itself", which it never would: the server refuses it, and the bar now shows the server's
  sentence about how to open Libre Panel again
- A character that the bundled fonts have no glyph for came out as a box: a track, an artist,
  a hardware or place name or a notice in Cyrillic, Greek, Chinese, Japanese, Korean, Arabic,
  Hebrew or Thai, an emoji, ♪ or →. It is drawn with a font of the computer now, found once, in
  the size and weight of the text and on its baseline (Segoe UI, Yu Gothic, Microsoft YaHei,
  Malgun Gothic and the like on Windows; what fontconfig names, else Noto Sans or DejaVu Sans,
  on Linux), in widgets, cards, lists, notices and the lettering of `facet` and `acrylic`. Text
  the bundled fonts have is drawn exactly as before. A computer with no font for a script still
  shows boxes for it: install one (docs/THEMES.md)
- The card toast cut a long notice (a track and its artist, a device's name) off at the edge of
  its card in the middle of a letter; it ends with "…" now, the width counted in the font that
  draws each letter
- Arabic is laid out whole: letter spacing, equal-width digits and the lettering of `facet` and
  `acrylic` took its letters one by one, which cannot join them. Where Pillow has libraqm (the
  Linux builds; the Windows ones have not) Arabic joins and Hebrew reads from the right; without
  it the letters of both stand in the order they are written, from the left
- A whole number of 400 digits in an MQTT message, or in a state or an attribute of Home Assistant,
  was too large for a float and raised in the thread that reads the broker; it is read as infinity
  now, as `1e400` always was, and shows as no value
- The pictures of the library's modules in the app made a renderer each and did not close it, as
  the other previews do (a renderer that is not closed keeps what its plugin parts hold until the
  collector runs, which the background app keeps from running for hours); every preview of the
  editor, plugin screens and widgets among them, closes its renderer and frees it at once
- Design, in German: *Wettersymbol* and *Monatskalender* broke in the middle of a syllable in the
  library's three columns of single widgets (*Wettersymb-ol*); the catalog marks where a compound
  may break now (*Wetter-symbol*, *Monats-kalender*), and a typed word finds the name as before

**Changes**
- Windows: game frame rates are on by default (`presentmon` among the default
  sources); PresentMon runs only while a theme shows `game.*`
- macOS is no longer supported: no download, no tests, no macOS code. Windows and Linux are. Nobody
  downloaded the macOS builds of any release. Gone with it: the disk image and the menu bar app, the
  LaunchAgent, and reading the volume and the player through `osascript`. A system that has no
  autostart (neither Windows nor an XDG desktop) now says "not supported on this system" to
  `libre-panel autostart` and in the app, instead of getting a file that does nothing
- The old browser editor is gone; the app replaces it. A bookmark of `/classic/` leads to the
  app, and plugins' editor pages open inside it (*Pages* in *Design*, or Ctrl+K)
- For editor pages and scripts that call the app's API: every request carries the token of the run
  in `X-Libre-Panel`, `GET` as well as `POST` (`kit.js`'s `api()` does, `withToken()` puts it in the
  address of a picture, `static/token.js` has `authHeaders()` for any other `fetch`); a script
  outside the browser reads it from `private/editor.json` in the settings folder (see Fixes).
  Without it the answer is 403, also for a route that does not exist. `make_server()` has a `token`
  of its own, and `libre_panel.editor.access` the rest. The routes of the server are one list,
  `editor.server.ROUTES`
- The theme a new install starts with depends on the panel: Lumen on the 1920×480 bars (the 8.8" and
  9.2"), Libre Default on every other panel. A `config.toml` without a `theme` means "the panel's
  own default", so `libre-panel config init` and the app's first write no longer put
  `theme = "libre-default"` into it; a comment says what the default is and how to name another. The
  panel is the one `device.model` names, else (with `model = "auto"`) the TURZX USB panel on the
  bus, found by its ids and not opened, else the panel that connects: the theme then changes once,
  with the usual transition. A theme in `config.toml`, also the `theme = "libre-default"` that 0.4
  wrote, and `libre-panel run --theme` always win. The app, the tray and the console API report the
  theme the panel really shows (`default_theme` in the panel's state, `default` in `GET /api/pages`)
- The video mode turns itself on: `video.mode` is `"auto"` by default, which streams to a 9.2"
  (the panel it is proven on) as soon as ffmpeg is found (the downloads carry one) and
  `local_clip` names the panel's standby clip. `libre-panel doctor` and the log say what is
  missing. A `mode = "off"` in `config.toml` stays off
- The downloads carry the programs their features run, in a `tools` folder next to the program,
  so that nothing else has to be installed: **ffmpeg** (a GPL build with libx264) in all of them
  for the video mode, **PresentMon** 2.6 for the game's frame rate and the installer of the
  **PawnIO** driver for the CPU's sensors in the Windows ones. The programs are not in the
  repository: `packaging/fetch_tools.py` fetches them when a download is built and checks every
  file against a SHA-256 written into the script (ffmpeg also for being the GPL build with libx264
  and without non-free parts, with its licence text). The release's CI then proves, for the
  program folder, the installed setup and the AppImage, that ffmpeg lists libx264 and encodes the
  video mode's stream, that PresentMon starts and that the app finds both before anything on the
  PATH. The licences: ffmpeg GPL-3.0-or-later, PresentMon MIT, PawnIO's driver GPL-2.0-or-later
  with an exception (its installer says it may be passed on unmodified, which the build checks).
  Their texts are in `tools/licenses`, the exact sources (FFmpeg's commit and the build recipe's)
  in `tools/SOURCES.txt` and [NOTICE.md](NOTICE.md). A pip install has none of it:
  install ffmpeg yourself (and PresentMon for game frame rates), or name them in `video.ffmpeg` and
  `[sensors.presentmon] path`, which win over the download's own too. More:
  [docs/CONFIGURATION.md](docs/CONFIGURATION.md#programs-that-come-with-the-downloads)
- PresentMon 2.6 names the per-frame waits `MsCPUBusy` and so on by default: both that and the
  names of 2.3 and `--v2_metrics` are read, so `game.limiter` works with the PresentMon that comes
  with the download and with the one you name yourself
- Windows: the GPU, temperatures, power and fans showed nothing unless `librehardwaremonitor` was
  listed in `config.toml`. New configurations now start with
  `providers = ["load", "audio", "librehardwaremonitor", "psutil"]` (on Linux
  `["load", "audio", "linux", "psutil"]`, elsewhere `["load", "psutil"]`), and an unset list means
  the same.
  Where Libre Panel cannot read LibreHardwareMonitor itself, that one must run as administrator with
  *Options → Remote Web Server → Run*; where it does not run, asking costs nothing (one second at
  most, waits that grow to half a minute, one line in the log) and those readings show "--". A
  `config.toml` from 0.4 or earlier that names psutil alone (what those versions wrote) gets the new
  list too, and so does, on Linux, the `["load", "audio", "psutil"]` that builds of 0.5 wrote
  before the Linux source; any other list is left as it is
- Windows downloads: with `mode = "auto"` the library inside Libre Panel is read first; a
  LibreHardwareMonitor web server that happens to run only fills in what Libre Panel cannot
  read (the CPU's readings without administrator rights). Drive temperatures (`temp.nvme.*`)
  come only from the web server for now: set `mode = "webserver"` to keep them, or to read only
  it
- `numpy` is a new requirement (light, dust and facets draw whole layers at a time). Python 3.11 to
  3.14 stay supported
- SPUR II's screens are kept as a legacy set: the SPUR II theme of 0.4 and the screens of the
  project it came from carry `"collection": "SPUR II"`, and galleries show Libre Panel's own themes
  first and SPUR II's apart (*SPUR II · Legacy*), for those who want to see where Libre Panel
  started. SPUR II and Studio read the sensors twice a second and their numbers glide; SPUR II's
  graphs span 36 seconds in video mode, moving 25 pixels a second. The graphs of Slate, Libre
  Default and Column have a window in seconds for video mode too; on the serial panels these themes
  run on, nothing changes
- The 9.2" (`turing-9.2-usb`) is listed as supported: stills and the video
  mode at 50 fps have run on it for hours on end

## 0.4.2 — 2026-10-10

A fix for video mode (the 9.2" panel with `[video] mode = "on"`): graphs no
longer stop moving a few seconds after the start.

**Fixes**
- Video mode: graphs that move a pixel per frame (`per_frame`) stood still
  about three seconds after the start and after every theme switch, while
  numbers and bars went on; scrolling graphs were drawn again on every frame
  instead of once per reading, which kept the helper thread busy

## 0.4.1 — 2026-10-10

Upside down for panels mounted the other way round, and fixes from the first
reports: Turing rev. C panels (2.1", 5", 8.8", and the 5" sold as UsbPCMonitor)
are no longer taken for another size and no longer freeze after a while; a
panel whose size is not the theme's no longer crashes Libre Panel; Bazzite
shows the real disk; and the fixes of a review of the whole code. The rev. C
fixes follow one user's logs: reports from more rev. C owners are welcome.

**New**
- Upside down, for a panel mounted the other way round: `rotate = 180` under
  `[device]`, or "Upside down" in the tray menu and in the editor's panel menu.
  Off unless chosen; works with every panel. Only the panel's picture is
  turned: themes, the editor's preview and the PNG file stay the right way up

**Fixes**
- A 5" rev. C panel sold as UsbPCMonitor 5" was taken for the round 2.1": its
  USB serial number (CT21INCH asleep, 20080411 awake) fits several sizes. The
  theme's size now decides, failing that the 5", and `libre-panel doctor`
  asks which panel it is (#3)
- `libre-panel doctor` uses the panel and port set in the configuration
- A panel set up as the wrong kind (a rev. A model on a rev. C panel's port)
  no longer stays dark without a word: Libre Panel names the models that fit
- Waking a rev. C panel works with `port` set to its sleeping port
- A rev. C panel froze after 20 seconds to a few minutes: it loses an update
  whose closing bytes fill a 250-byte block or are split over two, answers
  "needReSend:1" and shows nothing new (found by gwendal-h for
  turing-smart-screen-python). Such updates now go out in two parts, and should
  the panel still ask, the whole frame follows (#3)
- An awake rev. C panel is used as it is: Libre Panel no longer opens the port
  of its sleeping side, which may stay on the bus, or another device's (#3)
- A panel set in the configuration whose size is not the theme's crashed
  Libre Panel (`unknown color specifier: '@bg'`) with every built-in theme;
  the frame is scaled to fit again (#3)
- UsbPCMonitor 5" and 7" set up in the configuration are found, although they
  report the serial number of the Turing 3.5"
- A misspelt or misconfigured sensor source no longer stops the panel: it is
  left out, with an error in the log
- Two NVMe drives (or GPUs) whose sensors Linux names alike: the temperatures
  and fans of both show (`temp.nvme.composite`, `temp.nvme.composite_2`)
- Bazzite, Silverblue and other Fedora Atomic systems: the disk shows its real
  use, not that of the small read-only image at `/` (always 100 %)
- Modules take every colour a theme may hold: a short one (`#fff`), a name or
  `rgb()` in the palette stopped the whole theme
- Calendar: events that repeat since many years (daily since 2010) show again
- CI also runs on Python 3.14

**Changes**
- To find out why a panel stops changing: with `-v` the log shows what a
  rev. C panel answers (when that changes) and a summary of its updates every
  minute; `kill -USR1 <pid>` prints where every thread is (Linux, macOS)
- Serial panels are now called "USB serial panels (virtual COM port)" in the
  docs, `libre-panel models` and `doctor`: they plug in with USB(-C) like the
  others and only show up as a COM port

## 0.4.0 — 2026-10-08

Fifteen new modules, 25 in all: every temperature, core, drive and the
busiest programs; clocks for any time zone, the sun and the moon,
countdowns; what is playing, your calendar, Home Assistant and MQTT values,
slideshows and the frame rate of your game. Music on Windows and the game
frame rate (PresentMon) have not yet run on a real machine: reports welcome.

**More modules**
- Temperatures and fans: every sensor as a bar, CPU and GPU first, warm and
  hot in the look's warning colours; the fans beside them or as tiles below
- CPU cores: the load of every core as tiles or columns, the history when big
- Drives: every drive, how full and how much is free; reading and writing
- Processes: the busiest programs by processor time or memory
- Network details: IP address, ping, rates and today's traffic
- Battery: charge, charging or not, time left; "No battery" on a desktop
- Dashboard: readings of your choice as tiles
- Widget type `list`: readings by name or pattern (`temp.*`), as rows, bars,
  columns or tiles, as many as fit; a reading under two names is shown once
- Sun & moon: sunrise and sunset under the day's arc, the moon's phase,
  daylight and the next full moon; computed for the place in `[weather]`,
  no internet needed
- Analog clock, world clock (rows, tiles or clock faces) and clocks in any
  time zone (`timezone`)
- Countdown to a day or a moment, every year with "12-24"
- Picture and slideshow: pictures from the theme folder fill the module and
  take turns; the editor adds them
- Widget types `analog`, `countdown` and `moon`; pictures can `fit`
  (contain, cover), round their corners and take turns (`slides`)
- Music: what is playing with its cover and progress (Windows media
  controls, MPRIS players on Linux, Spotify and Music on macOS)
- Agenda: the next events of your calendars
- Game FPS: the frame rate of the game being played, its 1% lows and frame
  time, through Intel's PresentMon on Windows (not yet tried with real games)

**Sensors**
- Every core (`cpu.core.<n>.load`), every drive (`disk.<n>.*`), the busiest
  programs (`proc.cpu.<n>.*`, `proc.mem.<n>.*`), IP address, ping and
  today's traffic, battery state and time left
- LibreHardwareMonitor: every temperature and fan under a friendly key
  (`temp.cpu.package`, `fan.gpu.gpu_fan_1`)
- Costly readings (processes, ping) are only taken while a theme shows them
- `sun.*` and `moon.*`: sunrise, sunset, daylight, the moon's phase
- Calendars (`.ics` addresses and files, with repeating events), Home
  Assistant and MQTT as sources; their readings work in every widget
- Sensor sources can have pictures (`@media.cover` in an image widget)
- `{value:clock}` shows a length as 3:07

## 0.3.0 — 2026-10-08

Modules: building blocks that snap onto a grid and show more the larger they
are (a big weather module shows the days and hours ahead), six looks, and an
editor where a theme takes two minutes.

**Modules**
- Building blocks that fill cells of a grid and lay themselves out for their
  size, like home-screen widgets: clock, calendar, weather, ring, big number,
  history, bars, network, system and title. The larger a module, the more it
  shows: a CPU ring of one cell shows the load, two cells add the
  processor's name, temperature and power, three a history graph
- A theme's `grid` (automatic by default: 8×2 on a 9.2" bar, 3×2 on a 3.5"
  panel, clear of strips the bezel hides) and its `style`: cards (glass,
  flat, outline, none), corners, glow, backdrop and fonts. Six looks set
  palette and style at once: Arctic, Neon, Graphite, Paper, Sunset, Mono
- A module whose readings are missing shows something else: the disk instead
  of a GPU, a calendar sheet instead of the weather
- Text can be held to a width (`max_width`): a smaller font or "…"
- `needs` takes several conditions
- The weather module shows a forecast when there is room: days or hours
  (or both on a big one), as columns beside or under the weather now, or as
  rows in a tall module. The editor sets it: automatic, days, hours, both,
  off, and the hours between two columns
- The calendar module shows the month's days when it is large; a big weather
  module without weather does the same
- The weather now comes with its forecast: `weather.hour.<n>.*` for the next
  24 hours and `weather.day.<n>.*` for seven days, counted from the moment
  they are read, with weekday names in the language
- Widget type `calendar`: the month as a grid, today marked
- A weather icon can follow any code (`sensor`, e.g. tomorrow's), at night
  with the moon where the forecast says so

**Editor**
- A module library with live pictures in the theme's look: drag a module
  onto free cells (they light up) or click it to add it where there is room
- Modules move by cells, swap places when dropped on each other, and grow or
  shrink at their edges and corners, laid out again while dragging; the
  arrow keys move them by a cell
- Module settings as plain choices: what it shows, title, colour, what to
  show when readings are missing, card, size; *Detach* turns a module into
  single widgets
- Six looks in one click; the theme settings get the grid and the module
  style (cards, corners, glow, backdrop, fonts)
- *New* starts from layouts for the chosen panel (overview, performance,
  calm) in a chosen look, or from an empty grid or a free layout
- Switching the panel moves modules onto the new grid without overlaps

## 0.2.0 — 2026-10-07

Studio, a second theme after SPUR II; themes that fit each PC by themselves;
and drivers for the serial panels.

**Panels**
- Drivers for serial panels: Turing Smart Screen 3.5" and UsbPCMonitor 3.5",
  5" and 7" (rev. A; the UsbPCMonitor says its size), XuanFang 3.5" and
  flagship (rev. B), Turing 2.1", 5" and 8.8" (rev. C; a sleeping panel is
  woken), Kipye Qiye 3.5" (rev. D), WeAct Display FS V1 3.5" and 0.96".
  Found by their USB ids and serial numbers, or name the port with
  `device.port`. Only the changed part of a frame is sent. `libre-panel
  doctor` checks serial panels too. They follow the protocols of
  turing-smart-screen-python and have not yet been tried on a panel, so they
  are listed as "unverified"

**Themes and rendering**
- Built-in theme Studio for 8.8" and 9.2" bars, after SPUR II's Studio
  screen: a large clock, a card with the weather of your location (a
  calendar sheet while there is none), rings for CPU, memory and GPU (the
  disk on a PC without GPU readings) and the names of your own hardware
- `needs` on any widget: show it only while a sensor has a value (or, with
  `!`, while it has none), so a card, its labels and icons go with their
  readings. Themes fit each PC without editing: no GPU readings, no GPU
  section
- Built-in theme Pico for tiny panels (160×80, WeAct 0.96"): CPU with
  temperature and memory
- Graphs can move a pixel per frame in video mode (`per_frame`, editor:
  *per frame (video mode)*), as SPUR II draws them: every frame adds the
  gliding value as a point, so the curve moves visibly even when readings
  come once a second. The SPUR II theme uses it; its graphs show the last
  18 s in video mode and 5 minutes otherwise
- Frames where one widget changes every frame cost less: what lies under it
  is kept per region instead of being laid again

## 0.1.0 — 2026-10-01

The first release of Libre Panel.

**Panels**
- Panel catalog: all Turing/TURZX sizes from 2.1" to 12.3" plus compatible
  brands; choose the panel from a menu, layouts rescale
- Driver for Turing V1.x USB panels (PNG path) with reconnect and clear error
  messages; `libre-panel doctor` checks a panel end to end and writes a report,
  including a ruler card that measures pixels hidden behind the bezel
- The panel catalog knows the strip a bezel hides (9.2": 18 px); the editor
  shows it as a guide
- The main loop waits for a missing panel and survives unplugging; with the
  default driver a panel that appears later is picked up without a restart
- Video mode for TURZX USB panels: frames go to the panel's H.264 decoder at
  up to 50 fps (needs ffmpeg), with flow control, ffmpeg restarts, reconnects
  and recovery from a hung decoder (the panel is restarted, as SPUR II does;
  after three restarts in a row it asks to replug); a slow first start of
  ffmpeg is waited for, and an ffmpeg behind a package manager's shim
  (Chocolatey, scoop) is ended with it. It saves nothing on the panel.
  There, values glide until the next reading, graphs scroll on every frame,
  and every frame is drawn at its planned time, so animations run evenly

**Themes and rendering**
- Theme format `libre-panel-theme/1`: text, metric, bar, gauge, graph, clock,
  image, weather, icon and rect widgets; colour rules; safe format strings
- Graphics engine: bundled fonts (Barlow, JetBrains Mono), palettes, glow and
  shadows, gradients, segmented bars, smooth graphs, frosted glass, 21 line
  icons with live weather symbols, equal-width digits, values that glide
- Fast frames: only the parts that change are drawn again (pixel-identical to
  a full redraw), slow pieces are prepared in the background so the frame
  rate holds, gauges are drawn from cached parts
- Built-in themes: SPUR II, Libre Default, Orbit (round), Slate (5"),
  Column (3.5" portrait)

**Editor**
- Visual editor in the browser with the same renderer as the panel: snapping
  and guides, multi-select, align/distribute, undo/redo, copy/paste, layers
  with lock and hide, building blocks, palette and font pickers, zoom,
  import/export, "show on panel"

**Background app**
- `libre-panel tray`: tray icon with status, theme, brightness, pause,
  start with system, settings folder, log and quit; the editor has the same
  controls; runs without an icon where there is no tray
- `libre-panel autostart enable|disable|status`: Windows `Run` key, XDG
  autostart entry, macOS LaunchAgent
- Only one Libre Panel drives the panel; starting it again opens the running
  editor. A broken config or theme no longer stops it: it resumes when the
  file is fixed
- `libre-panel quit`, `libre-panel udev-rules`
- Windows: shutting down or signing out stops Libre Panel cleanly instead of
  cutting it off

**Downloads**
- Windows setup (per user, German/English, start menu, optional start at
  login, clean uninstall) and a portable zip
- macOS disk image with *Libre Panel.app* (menu bar app)
- Linux AppImage and a tarball
- Each one is installed, started and removed in the release workflow
- Without a panel, frames go to the settings folder (an app started at login
  has no usable working directory); Quit reliably ends the app on every
  system (a race with the X11 tray and the macOS menu bar was fixed)

**Languages**
- English and German: editor, tray menu, panel messages, and on the panel
  weekday and month names ("Sonntag, 27. September") and weather
  descriptions; `language = "auto"` follows the system, switch in the editor

**Plugins**
- Plugin API 1 ([docs/PLUGINS.md](docs/PLUGINS.md)): plugins install with pip
  or as a folder in the settings folder (for the downloads); `libre-panel
  plugins` shows what loads
- Services: long-running plugins that publish readings and images, show
  another theme for a while (with a priority when several ask), switch
  modes, post messages and hear about events; `[services]` in config.toml,
  applied while running
- Modes (`[modes.<name>]`) with their own frame rate and theme, e.g. fewer
  frames while a game runs; tray and editor show the active mode
- Screens: a theme can name a plugin screen that draws the whole frame in
  code, with the theme's widgets on top; chosen in the editor with its options
- Widget types from plugins: placed and edited in the editor like built-in
  widgets (fields, building blocks, effects), checked when a theme loads
- Toasts: short messages from services on the panel, in the theme's colours,
  one after the other or taking over at once; the same key refreshes one in
  place, a higher rank takes over, and themes and screens leave out kinds
  they do not want. The theme picks the corner, the hold time, the queueing
  and the style (the built-in card or a plugin's); the editor has it under
  *Theme → Messages*
- Transitions between themes and modes: fade (default), slide, cut, or from
  a plugin, which can take parameters from the service and the theme's
  colours; a transition decides whether a switch meanwhile waits, follows
  or restarts it, and whether toasts wait, go on or come again afterwards
- Theme requests can be limited to one mode (an autopilot only in normal
  mode); editor pages see the panel's readings, the services and the config
- Editor pages: a plugin's own page in the theme editor (under *Pages*),
  with its API and the editor's look (`/static/kit.js`)
- Plugins can bring themes (read-only, like the built-in ones) and sensor
  sources, also as a folder; sources that are cheap to read can follow on
  every frame. Opaque plugin screens without widgets go to the panel
  without compositing
- Windows: `libre-panel autostart enable --elevated` starts Libre Panel at
  login with the highest rights (Task Scheduler), for sensor plugins that
  read the hardware themselves; set up and removed only as administrator

**Sensors**
- psutil, LibreHardwareMonitor (checked against real output), demo;
  Open-Meteo weather (off by default)
