// The website's live panel, the worker's side: Libre Panel's own renderer (panel.wasm.gz,
// rust/web) drawing the app's themes into the page's canvas, off the page's thread.
//
// The program is WebAssembly on WASI. What it reads is in memory here: the app's themes and
// fonts and the demo's readings (panel.pack.gz, tools/web_panel.py); its clock and its time
// zone are the visitor's; it writes nothing. The page tells it which theme on which panel,
// the load, and when to draw (site.js): nothing is drawn while the panel is out of sight.
//
// What only some themes read and is heavy (the earth's maps) is not in the pack: the pack
// lists it (later.json), and it is fetched when such a theme is first shown.
"use strict";

// -- a WASI (preview 1) for a program that only reads ---------------------------------------

function makeWasi(files, options) {
  options = options || {};
  const log = options.log || ((line) => console.log(line));
  const seen = options.opened || null;
  const ERR = { ok: 0, badf: 8, inval: 28, noent: 44, nosys: 52, notdir: 54 };
  const DIR = 3, FILE = 4, CHAR = 2;
  const dirs = new Map([["/", new Set()]]);
  /// A file's folders, from the top down to its own: what a listing and a stat find.
  function listed(path) {
    const parts = path.split("/").filter(Boolean);
    let at = "/";
    for (let i = 0; i < parts.length; i++) {
      dirs.get(at).add(parts[i]);
      at = at === "/" ? "/" + parts[i] : at + "/" + parts[i];
      if (i < parts.length - 1 && !dirs.has(at)) dirs.set(at, new Set());
    }
  }
  for (const path of files.keys()) listed(path);
  const open = new Map([[3, { path: "/", dir: true, pos: 0 }]]);
  const encoder = new TextEncoder(), decoder = new TextDecoder();
  let nextFd = 4;
  let memory = null;
  const view = () => new DataView(memory.buffer);
  const bytes = (ptr, len) => new Uint8Array(memory.buffer, ptr, len);
  const text = (ptr, len) => decoder.decode(bytes(ptr, len));
  const pending = { 1: "", 2: "" };

  function resolve(base, path) {
    const out = base === "/" ? [] : base.split("/").filter(Boolean);
    for (const part of path.split("/")) {
      if (!part || part === ".") continue;
      if (part === "..") out.pop();
      else out.push(part);
    }
    return "/" + out.join("/");
  }
  function stat(ptr, path) {
    const v = view();
    const isDir = dirs.has(path);
    const file = files.get(path);
    if (!isDir && !file) return ERR.noent;
    for (let i = 0; i < 64; i += 8) v.setBigUint64(ptr + i, 0n, true);
    v.setUint8(ptr + 16, isDir ? DIR : FILE);
    v.setBigUint64(ptr + 24, 1n, true);
    v.setBigUint64(ptr + 32, BigInt(isDir ? 0 : file.length), true);
    return ERR.ok;
  }
  const calls = {
    environ_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return ERR.ok;
    },
    environ_get() { return ERR.ok; },
    clock_time_get(id, precision, out) {
      const ms = id === 0 ? Date.now() : performance.now();
      view().setBigUint64(out, BigInt(Math.round(ms * 1e6)), true);
      return ERR.ok;
    },
    random_get(ptr, len) {
      const block = bytes(ptr, len);
      for (let i = 0; i < len; i += 65536) {
        crypto.getRandomValues(block.subarray(i, Math.min(len, i + 65536)));
      }
      return ERR.ok;
    },
    proc_exit(code) { throw new Error("the program stopped (" + code + ")"); },
    sched_yield() { return ERR.ok; },
    poll_oneoff(subs, events, count, done) {
      // (a wait: none here, the worker's own timer paces the frames)
      const v = view();
      for (let i = 0; i < count; i++) {
        const at = events + i * 32;
        v.setBigUint64(at, v.getBigUint64(subs + i * 48, true), true);
        v.setUint16(at + 8, 0, true);
        v.setUint8(at + 10, v.getUint8(subs + i * 48 + 8));
      }
      v.setUint32(done, count, true);
      return ERR.ok;
    },
    fd_write(fd, iovs, count, written) {
      const v = view();
      let total = 0;
      for (let i = 0; i < count; i++) {
        const ptr = v.getUint32(iovs + i * 8, true), len = v.getUint32(iovs + i * 8 + 4, true);
        if (fd === 1 || fd === 2) {
          pending[fd] += text(ptr, len);
          const lines = pending[fd].split("\n");
          pending[fd] = lines.pop();
          lines.forEach(log);
        }
        total += len;
      }
      v.setUint32(written, total, true);
      return fd === 1 || fd === 2 ? ERR.ok : ERR.badf;
    },
    fd_read(fd, iovs, count, read) {
      const entry = open.get(fd);
      if (!entry || entry.dir) {
        if (fd !== 0) return ERR.badf;
        view().setUint32(read, 0, true);
        return ERR.ok;
      }
      const v = view();
      let total = 0;
      for (let i = 0; i < count; i++) {
        const ptr = v.getUint32(iovs + i * 8, true), len = v.getUint32(iovs + i * 8 + 4, true);
        const take = Math.min(len, entry.data.length - entry.pos);
        if (take <= 0) break;
        bytes(ptr, take).set(entry.data.subarray(entry.pos, entry.pos + take));
        entry.pos += take;
        total += take;
      }
      v.setUint32(read, total, true);
      return ERR.ok;
    },
    fd_seek(fd, offset, whence, out) {
      const entry = open.get(fd);
      if (!entry || entry.dir) return ERR.badf;
      const base = whence === 0 ? 0 : whence === 1 ? entry.pos : entry.data.length;
      const pos = base + Number(offset);
      if (pos < 0) return ERR.inval;
      entry.pos = pos;
      view().setBigUint64(out, BigInt(pos), true);
      return ERR.ok;
    },
    fd_close(fd) { return open.delete(fd) ? ERR.ok : ERR.badf; },
    fd_fdstat_get(fd, out) {
      const v = view();
      const entry = open.get(fd);
      if (!entry && fd > 2) return ERR.badf;
      for (let i = 0; i < 24; i += 8) v.setBigUint64(out + i, 0n, true);
      v.setUint8(out, fd <= 2 ? CHAR : entry.dir ? DIR : FILE);
      v.setBigUint64(out + 8, 0xffffffffffffffffn, true);
      v.setBigUint64(out + 16, 0xffffffffffffffffn, true);
      return ERR.ok;
    },
    fd_fdstat_set_flags() { return ERR.ok; },
    fd_filestat_get(fd, out) {
      const entry = open.get(fd);
      return entry ? stat(out, entry.path) : ERR.badf;
    },
    fd_prestat_get(fd, out) {
      if (fd !== 3) return ERR.badf;
      view().setUint8(out, 0);
      view().setUint32(out + 4, 1, true);
      return ERR.ok;
    },
    fd_prestat_dir_name(fd, ptr, len) {
      if (fd !== 3) return ERR.badf;
      bytes(ptr, len).set(encoder.encode("/").subarray(0, len));
      return ERR.ok;
    },
    fd_readdir(fd, buf, len, cookie, used) {
      const entry = open.get(fd);
      if (!entry || !entry.dir) return ERR.badf;
      const names = [...dirs.get(entry.path)].sort();
      let at = 0;
      for (let i = Number(cookie); i < names.length && at < len; i++) {
        const name = encoder.encode(names[i]);
        const head = new DataView(new ArrayBuffer(24));
        head.setBigUint64(0, BigInt(i + 1), true);
        head.setBigUint64(8, BigInt(i + 1), true);
        head.setUint32(16, name.length, true);
        head.setUint8(20, dirs.has(resolve(entry.path, names[i])) ? DIR : FILE);
        const record = new Uint8Array(24 + name.length);
        record.set(new Uint8Array(head.buffer));
        record.set(name, 24);
        const take = Math.min(record.length, len - at);
        bytes(buf + at, take).set(record.subarray(0, take));
        at += take;
      }
      view().setUint32(used, at, true);
      return ERR.ok;
    },
    path_filestat_get(fd, flags, ptr, len, out) {
      const entry = open.get(fd);
      if (!entry || !entry.dir) return ERR.badf;
      return stat(out, resolve(entry.path, text(ptr, len)));
    },
    path_open(fd, dirflags, ptr, len, oflags, rights, inheriting, fdflags, out) {
      const entry = open.get(fd);
      if (!entry || !entry.dir) return ERR.badf;
      const path = resolve(entry.path, text(ptr, len));
      if (oflags & 1 || oflags & 8) return ERR.nosys; // (nothing is written here)
      if (dirs.has(path)) {
        open.set(nextFd, { path, dir: true, pos: 0 });
      } else if (files.has(path)) {
        if (oflags & 2) return ERR.notdir;
        if (seen) seen.add(path);
        open.set(nextFd, { path, dir: false, pos: 0, data: files.get(path) });
      } else {
        return ERR.noent;
      }
      view().setUint32(out, nextFd++, true);
      return ERR.ok;
    },
    path_readlink() { return ERR.inval; },
  };
  return {
    imports: { wasi_snapshot_preview1: calls },
    start(instance) {
      memory = instance.exports.memory;
      if (instance.exports._initialize) instance.exports._initialize();
    },
    listed,
  };
}

// -- the files ---------------------------------------------------------------------------------

/// The pack taken apart (tools/web_panel.py's pack): a file's bytes by its path.
function unpack(data) {
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  if (String.fromCharCode(...data.subarray(0, 4)) !== "LPK1") throw new Error("not a pack");
  const count = view.getUint32(4, true);
  const decoder = new TextDecoder();
  const index = [];
  let at = 8;
  for (let i = 0; i < count; i++) {
    const length = view.getUint16(at, true);
    const path = decoder.decode(data.subarray(at + 2, at + 2 + length));
    index.push([path, view.getUint32(at + 2 + length, true)]);
    at += 6 + length;
  }
  const files = new Map();
  for (const [path, size] of index) {
    files.set("/" + path, data.subarray(at, at + size));
    at += size;
  }
  return files;
}

/// A time zone's file (TZif, version 1) for a zone that keeps one offset from UTC, in seconds
/// east of it: 44 bytes of header (the name, the version and six counts), then one kind of
/// time (its offset, no summer time, its name the first) and the letters of that name.
function fixedZone(seconds) {
  const data = new Uint8Array(44 + 6 + 4);
  const view = new DataView(data.buffer);
  data.set([0x54, 0x5a, 0x69, 0x66]); // "TZif"
  view.setUint32(36, 1); // kinds of time
  view.setUint32(40, 4); // letters of names
  view.setInt32(44, seconds);
  data.set([0x2d, 0x30, 0x30, 0], 50); // "-00": a zone without a name of its own
  return data;
}

/// A file of the site as its bytes; one that is gzip (a server may have opened it already)
/// opened here.
async function fetched(url) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(url + ": " + answer.status);
  const data = new Uint8Array(await answer.arrayBuffer());
  if (data[0] !== 0x1f || data[1] !== 0x8b) return data;
  const opened = new Response(new Blob([data]).stream().pipeThrough(new DecompressionStream("gzip")));
  return new Uint8Array(await opened.arrayBuffer());
}

// -- the panel ---------------------------------------------------------------------------------

/// The program started on its files: what the page asks of it, as functions.
async function makePanel(program, files, options) {
  options = options || {};
  // The visitor's time zone, where a computer keeps its own: what a theme works out of the
  // moment itself (the earth's light, the time in other places) starts from the visitor's
  // clock. It keeps the offset that clock has now.
  if (!files.has("/etc/localtime")) {
    const east = "offset" in options ? options.offset : -new Date().getTimezoneOffset() * 60;
    files.set("/etc/localtime", fixedZone(east));
  }
  const wasi = makeWasi(files, options);
  const { instance } = await WebAssembly.instantiate(program, wasi.imports);
  wasi.start(instance);
  const x = instance.exports;
  const encoder = new TextEncoder(), decoder = new TextDecoder();
  const said = () => decoder.decode(new Uint8Array(x.memory.buffer, x.lp_said(), x.lp_said_len()));
  function asked(call, data, ...more) {
    const text = encoder.encode(JSON.stringify(data));
    const ptr = x.lp_alloc(text.length);
    new Uint8Array(x.memory.buffer, ptr, text.length).set(text);
    const failed = call(ptr, text.length, ...more);
    x.lp_free(ptr, text.length);
    const answer = said();
    if (failed) throw new Error(answer);
    return answer ? JSON.parse(answer) : null;
  }
  asked(x.lp_start, {
    fonts: "/fonts", themes: "/themes", locale: "/locale", demo: "/demo",
    language: options.language || "en",
  });
  return {
    /// A theme on a panel; what is shown: {theme, width, height, round, transition}.
    show(what, now) { return asked(x.lp_show, what, now); },
    load(value) { x.lp_load(value); },
    /// A file that came after the start: the program finds it from now on.
    add(path, data) {
      files.set(path, data);
      wasi.listed(path);
    },
    /// What went wrong while the theme on show drew, each once (a widget left out, a picture
    /// not read).
    warnings: () => (x.lp_warnings && !x.lp_warnings() ? JSON.parse(said()) : []),
    /// The processor's load the panel shows, 0 to 1; below 0 where it has none.
    level: () => (x.lp_level ? x.lp_level() : -1),
    /// The frame at `now` (seconds): its RGBA pixels in the program's memory, for at once.
    frame(now, localMs) {
      const ptr = x.lp_frame(now, localMs);
      if (!ptr) throw new Error(said());
      const width = x.lp_width(), height = x.lp_height();
      return { width, height, pixels: new Uint8ClampedArray(x.memory.buffer, ptr, width * height * 4) };
    },
    memory: () => x.memory.buffer.byteLength,
  };
}

/// The time on the visitor's wall, as milliseconds since 1970 began there.
function wallClock() {
  const now = new Date();
  return now.getTime() - now.getTimezoneOffset() * 60000;
}

// -- the panel's light behind its frame --------------------------------------------------------

// How far the light reaches past the frame, as a multiple of the panel's width and height
// (site.css stretches the canvas by the same: .glow).
function spreadOf(width, height) {
  const ratio = width / height;
  return ratio >= 2.2 ? [1.2, 2] : ratio < 0.6 ? [2, 1.2] : [1.5, 1.5];
}

/// The light of a picture, for a canvas the page lays behind the panel's frame, larger than
/// the frame: the picture in a few cells, each the mean of its part, softened in place and
/// in time and fading out to the canvas's edge, then drawn smoothly at a size that the page
/// need hardly stretch (a browser may stretch a canvas without smoothing it). No blur of the
/// browser's is needed for it, which would be worked out anew with every change.
function makeLight(canvas) {
  const CELLS = 150, PIXELS = 180000, EASE = 0.22;
  const context = canvas.getContext("2d");
  let cols = 0, rows = 0, small = null, smallContext = null, image = null;
  let now = null, aim = null, drawn = null, falloff = null, soft = null;

  function laid(width, height, round) {
    const [sx, sy] = spreadOf(width, height);
    cols = Math.max(4, Math.min(40, Math.round(Math.sqrt((CELLS * width * sx) / (height * sy)))));
    rows = Math.max(4, Math.min(40, Math.round(CELLS / cols)));
    const up = Math.floor(Math.sqrt(PIXELS / (cols * rows)));
    canvas.width = cols * up;
    canvas.height = rows * up;
    small = new OffscreenCanvas(cols, rows);
    smallContext = small.getContext("2d");
    image = smallContext.createImageData(cols, rows);
    now = new Float32Array(cols * rows * 3);
    aim = new Float32Array(cols * rows * 3);
    drawn = null;
    falloff = new Float32Array(cols * rows);
    soft = [new Float32Array(cols * rows * 3), new Float32Array(cols * rows * 3)];
    const step = (edge, x) => {
      const t = Math.max(0, Math.min(1, x / edge));
      return t * t * (3 - 2 * t);
    };
    // full where the frame's edge lies under it, and out to nothing at its own edge
    const edgeX = (1 - 1 / sx) / 2, edgeY = (1 - 1 / sy) / 2;
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        const u = (x + 0.5) / cols, v = (y + 0.5) / rows;
        let fade = step(edgeX, Math.min(u, 1 - u)) * step(edgeY, Math.min(v, 1 - v));
        if (round) fade *= step(0.5, 1 - Math.hypot(u - 0.5, v - 0.5) * 2);
        falloff[y * cols + x] = fade;
      }
    }
  }

  // Each cell with its neighbours (1 2 1 each way), `from` into `to`.
  function softened(from, to) {
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        let r = 0, g = 0, b = 0;
        for (let dy = -1; dy <= 1; dy++) {
          const yy = Math.max(0, Math.min(rows - 1, y + dy));
          for (let dx = -1; dx <= 1; dx++) {
            const xx = Math.max(0, Math.min(cols - 1, x + dx));
            const weight = (dx ? 1 : 2) * (dy ? 1 : 2);
            const at = (yy * cols + xx) * 3;
            r += from[at] * weight;
            g += from[at + 1] * weight;
            b += from[at + 2] * weight;
          }
        }
        const at = (y * cols + x) * 3;
        to[at] = r / 16;
        to[at + 1] = g / 16;
        to[at + 2] = b / 16;
      }
    }
  }

  return {
    /// The light follows `frame`; `first` for a picture it has not seen the like of.
    follow(frame, round, first) {
      const { width, height, pixels } = frame;
      if (first || !now) laid(width, height, round);
      // each cell: the mean of some pixels of its part of the picture
      const stepX = Math.max(1, Math.floor(width / cols / 6)), stepY = Math.max(1, Math.floor(height / rows / 6));
      for (let cy = 0; cy < rows; cy++) {
        const top = Math.floor((cy * height) / rows), bottom = Math.floor(((cy + 1) * height) / rows);
        for (let cx = 0; cx < cols; cx++) {
          const left = Math.floor((cx * width) / cols), right = Math.floor(((cx + 1) * width) / cols);
          let r = 0, g = 0, b = 0, n = 0;
          for (let y = top; y < bottom; y += stepY) {
            for (let x = left; x < right; x += stepX) {
              const at = (y * width + x) * 4;
              r += pixels[at];
              g += pixels[at + 1];
              b += pixels[at + 2];
              n += 1;
            }
          }
          // light, not a copy: its colour fuller, and brighter
          const grey = (0.3 * r + 0.59 * g + 0.11 * b) / n;
          const cell = (cy * cols + cx) * 3;
          aim[cell] = Math.max(0, Math.min(255, (grey + (r / n - grey) * 1.8) * 1.3));
          aim[cell + 1] = Math.max(0, Math.min(255, (grey + (g / n - grey) * 1.8) * 1.3));
          aim[cell + 2] = Math.max(0, Math.min(255, (grey + (b / n - grey) * 1.8) * 1.3));
        }
      }
      let moved = 0;
      for (let i = 0; i < now.length; i++) {
        now[i] = first ? aim[i] : now[i] + (aim[i] - now[i]) * EASE;
        if (drawn) moved = Math.max(moved, Math.abs(now[i] - drawn[i]));
      }
      if (drawn && moved < 1) return; // (as it was: nothing to draw)
      drawn = Float32Array.from(now);
      // softened in place, twice: no cell stands out from its neighbours
      softened(now, soft[0]);
      softened(soft[0], soft[1]);
      for (let cell = 0; cell < cols * rows; cell++) {
        image.data[cell * 4] = soft[1][cell * 3];
        image.data[cell * 4 + 1] = soft[1][cell * 3 + 1];
        image.data[cell * 4 + 2] = soft[1][cell * 3 + 2];
        image.data[cell * 4 + 3] = 255 * falloff[cell];
      }
      smallContext.putImageData(image, 0, 0);
      context.clearRect(0, 0, canvas.width, canvas.height);
      context.imageSmoothingEnabled = true;
      context.imageSmoothingQuality = "high";
      context.drawImage(small, 0, 0, canvas.width, canvas.height);
    },
  };
}

// -- the worker --------------------------------------------------------------------------------

if (typeof WorkerGlobalScope !== "undefined" && self instanceof WorkerGlobalScope) {
  // How long the panel rests after a frame, in frames' work: with 2, drawing never takes more
  // than a third of one processor core, however heavy the theme and however slow the machine.
  const REST = 2;
  let panel = null;
  let canvas = null, context = null, light = null, glowing = true, fresh = true;
  let running = false, timer = 0, interval = 40, due = 0;
  let shown = null;
  let times = [], drawn = 0, since = 0, level = -1;
  // The program's clock (what its motion goes by) is the worker's, less the time it stood
  // still: while a theme was opened and its first frame made. That frame takes many times a
  // later one (the theme's letters and lights are made for the first time, up to half a
  // second), and a clock that went on meanwhile would be past the beginning of the
  // transition into the theme, or past all of a short one, before its second frame.
  let stood = 0, opening = false, opened = null;
  const clock = (ms) => (ms - stood) / 1000;

  const tell = (message, transfer) => self.postMessage(message, transfer || []);

  // What comes later (the pack's later.json), by the kind of widget that reads it: its
  // files with their lengths, and the themes with such a widget, by their folders' names.
  let base = "", later = {}, choice = 0;
  const here = new Set(), coming = new Map();

  /// The files `theme` reads that are not here yet, each with its length. The program
  /// chooses the theme's version for the panel's size, so what any version of it reads is
  /// asked for.
  function missing(theme) {
    const found = new Map();
    for (const { files, themes } of Object.values(later)) {
      if (!themes.some((name) => name === theme || name.startsWith(theme + "-"))) continue;
      for (const [path, bytes] of Object.entries(files)) if (!here.has(path)) found.set(path, bytes);
    }
    return found;
  }

  /// A file of the site into the program's files, fetched once (again after it failed).
  function bring(path) {
    if (!coming.has(path)) {
      const fetching = fetched(base + path).then(
        (data) => {
          panel.add("/" + path, data);
          here.add(path);
        },
        (error) => {
          coming.delete(path);
          throw error;
        },
      );
      coming.set(path, fetching);
    }
    return coming.get(path);
  }

  function draw() {
    timer = 0;
    if (!running || !panel || !shown) return;
    const began = performance.now();
    const at = clock(began);
    let frame;
    try {
      frame = panel.frame(at, wallClock());
    } catch (error) {
      running = false;
      tell({ type: "error", message: String(error.message || error) });
      return;
    }
    const took = performance.now() - began;
    const image = new ImageData(frame.pixels, frame.width, frame.height);
    if (context) {
      if (canvas.width !== frame.width || canvas.height !== frame.height) {
        canvas.width = frame.width;
        canvas.height = frame.height;
      }
      context.putImageData(image, 0, 0);
      if (light && glowing && (fresh || drawn % 5 === 0)) {
        light.follow(frame, shown.round, fresh);
        fresh = false;
      }
    } else {
      // (a browser whose canvas stays with the page: the frame goes to it)
      const copy = frame.pixels.slice();
      tell({ type: "frame", width: frame.width, height: frame.height, pixels: copy.buffer }, [copy.buffer]);
    }
    drawn += 1;
    times.push(took);
    if (drawn % 5 === 0) {
      const shows = panel.level();
      if (Math.abs(shows - level) >= 0.01) tell({ type: "level", value: (level = shows) });
    }
    if (began - since >= 1000) {
      times.sort((a, b) => a - b);
      const frames = Math.round((times.length * 1000) / (began - since));
      tell({ type: "stats", ms: times[times.length >> 1], frames, memory: panel.memory() });
      times = [];
      since = began;
    }
    // the next frame on the beat, counted from when this one was due (a timer that comes
    // late does not slow the beat), and never without its rest
    const now = performance.now();
    const spent = now - began;
    if (opened && opened.first !== at) {
      // (how the theme opened, for whoever looks after the page: its second frame's moment
      // by the program's clock follows its first by a beat, however long the first took)
      tell({ type: "opened", theme: shown.theme, first: opened.first, second: at, ms: opened.ms });
      opened = null;
    }
    if (opening) {
      // (a theme's first frame: the clock stood still for it, and the next follows on the beat)
      opening = false;
      stood += spent;
      due = now + interval;
      opened = { first: at, ms: Math.round(spent) };
    } else {
      if (due < began - interval) due = began; // (begun anew, or fallen behind)
      due = Math.max(due + interval, now + spent * REST);
    }
    timer = setTimeout(draw, due - now);
  }

  function pace() {
    if (running && !timer) {
      since = performance.now();
      times = [];
      due = 0;
      timer = setTimeout(draw, 0);
    }
    if (!running && timer) {
      clearTimeout(timer);
      timer = 0;
    }
  }

  const handlers = {
    async init(message) {
      canvas = message.canvas || null;
      if (canvas) {
        context = canvas.getContext("2d", { alpha: false });
        // (a browser that hands a canvas over but cannot draw on it here: the page is told,
        // and shows its clip)
        if (!context) throw new Error("no 2d context on the canvas handed over");
      }
      if (message.glow && typeof OffscreenCanvas !== "undefined") light = makeLight(message.glow);
      interval = 1000 / (message.fps || 25);
      const began = performance.now();
      const [program, pack] = await Promise.all([
        fetched(message.base + "panel.wasm.gz"),
        fetched(message.base + "panel.pack.gz"),
      ]);
      const loaded = performance.now();
      const files = unpack(pack);
      panel = await makePanel(program, files, { language: message.language });
      base = message.base;
      const list = files.get("/later.json");
      if (list) later = JSON.parse(new TextDecoder().decode(list));
      tell({
        type: "ready",
        bytes: program.length + pack.length,
        loadMs: Math.round(loaded - began),
        startMs: Math.round(performance.now() - loaded),
      });
    },
    show(message) {
      const mine = ++choice;
      const files = missing(message.what.theme);
      if (!files.size) return reveal(message);
      // Its pictures first: the panel goes on with what it shows until they are here, and a
      // newer choice takes this one's place. Without them (a connection that broke) the theme
      // shows what it can, as the renderer draws it wherever a picture is missing.
      const bytes = [...files.values()].reduce((sum, each) => sum + each, 0);
      tell({ type: "fetching", id: message.id, bytes });
      const then = () => {
        if (mine === choice) inTurn(() => reveal(message), message.id);
      };
      Promise.all([...files.keys()].map(bring)).then(then, then);
    },
    load(message) { panel.load(message.value); },
    glow(message) { glowing = Boolean(message.on); },
    run(message) {
      running = Boolean(message.on);
      if (message.fps) interval = 1000 / message.fps;
      pace();
    },
  };

  /// A theme on a panel, with the app's transition from what the panel shows.
  function reveal(message) {
    const began = performance.now();
    const before = shown;
    shown = panel.show(message.what, clock(began));
    stood += performance.now() - began;
    // (another shape: the light is laid out anew; the same: it follows the change softly)
    fresh = !before || before.width !== shown.width || before.height !== shown.height;
    // the first frame at once: the page shows the theme as soon as it is there
    const wasRunning = running;
    running = true;
    opening = true;
    if (timer) clearTimeout(timer);
    draw();
    opening = false; // (a frame that failed)
    running = wasRunning;
    pace();
    tell({ type: "shown", shown, ms: Math.round(performance.now() - began), id: message.id });
    // (and what it could not draw, once it has drawn a while: for whoever looks after the page)
    const mine = choice;
    setTimeout(() => {
      if (mine !== choice || !panel) return;
      const warnings = panel.warnings();
      if (warnings.length) tell({ type: "warned", theme: shown.theme, warnings, id: message.id });
    }, 3000);
  }

  // In turn: a theme is not shown before the program has started.
  let queue = Promise.resolve();
  function inTurn(work, id) {
    queue = queue.then(work).catch((error) => tell({ type: "error", message: String(error.message || error), id }));
  }
  self.onmessage = (event) => {
    const handler = handlers[event.data.type];
    if (handler) inTurn(() => handler(event.data), event.data.id);
  };
}

if (typeof module !== "undefined") module.exports = { makeWasi, unpack, makePanel, wallClock, fixedZone };
