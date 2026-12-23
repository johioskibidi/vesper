# Vesper — Complete Guide (v0.1.0)

This is the full guide for Vesper: the command line toolchain, the Vesper language, the native
runtime, Vesper Engine + Studio, the Vesper AI Agent, the standard library, every example, and
the packaging/installer system.

> **Read this first — honest scope.** Vesper v0.1.0 is a real, working ahead-of-time compiler and
> runtime, but it is a first release, not a finished AAA game engine. Sections in this guide mark
> clearly what is fully implemented, what is a preview shell, and what is not built yet. See
> [Limits and honest status](#15-limits-and-honest-status).

---

## Contents

1. [What Vesper is](#1-what-vesper-is)
2. [Install](#2-install)
3. [Quick start and CLI](#3-quick-start-and-cli)
4. [Vesper language](#4-vesper-language)
5. [Built-in functions](#5-built-in-functions)
6. [UI and 2D game canvas](#6-ui-and-2d-game-canvas)
7. [LAN multiplayer](#7-lan-multiplayer)
8. [Vesper Engine and Studio](#8-vesper-engine-and-studio)
9. [Vesper AI Agent (CLI)](#9-vesper-ai-agent-cli)
10. [AI inside Studio](#10-ai-inside-studio)
11. [Standard library and Firebase chat](#11-standard-library-and-firebase-chat)
12. [Examples](#12-examples)
13. [Building and packaging apps](#13-building-and-packaging-apps)
14. [Vesper Engine installers and repository layout](#14-vesper-engine-installers-and-repository-layout)
15. [Limits and honest status](#15-limits-and-honest-status)
16. [Troubleshooting](#16-troubleshooting)
17. [Build from source](#17-build-from-source)

---

## 1. What Vesper is

Vesper is a programming language and toolchain with these parts:

| Part | What it does | Status |
|---|---|---|
| `vesper` CLI | Run, compile, package, Engine launcher, AI agent, new project, format, doctor | Working |
| Compiler | Lexer, parser, type checker, AST → C code generator, then Clang/native | Working (Rust, zero external crates) |
| Runtime | Strings, files, HTTP, JSON, crypto, threads, UI, 2D canvas, LAN, HTTP server | Working (C, embedded into apps) |
| `.vsp` language | Classes, interfaces, generics, structs, lists, async/await, spawn, mutex, unsafe pointers, imports | Working |
| Vesper Engine | Project server written in Vesper for `.vspep` projects, file API, run/build API, AI proxy | Working |
| Studio | Single-file browser UI (Explorer, editor, Scene Preview, Inspector, Terminal, AI panel) | Working UI; the 3D viewport is a Studio preview demo, not a 3D engine |
| Vesper AI Agent | OpenAI- and Anthropic-compatible assistant, Fetch Models, reasoning levels, file/image attachments | Working (tested against a local mock API, not against paid providers) |
| Packaging | One folder containing `.apk`, Windows installer, macOS `.dmg`, Linux `.tar.gz` | Working; APK is a WebView preview shell |
| Standard library | Built-in functions plus `stdlib/firebase.vsp` | Working (see limits) |
| Examples | 8 runnable examples | All compile and run headless; LAN tested with two processes |

**No interpreter.** `vesper run` compiles your `.vsp` file ahead of time to a native executable
with Clang and then launches it. `vesper compile` produces standalone native programs and
installers.

**Output language.** The compiler emits C from the Vesper AST, then Clang compiles it to machine
code. Apps need no Vesper toolchain to run.

**Platform today.** The build machine in this release is Windows x64. Native Windows UI and game
canvas are implemented with Win32. Linux and macOS native app builds compile with Zig (cross-OS);
their UI/game builtins use a console fallback, while the HTTP server and console programs work.

---

## 2. Install

All installers are stored in the repository under `installers/`.

### 2.1 Windows — Vesper Engine setup

File: `installers/Vesper-Engine-0.1.0-Setup.exe`

1. Double-click it. It opens a small installer, shows the install folder, and asks you to press
   Enter or type another folder.
2. After installing, it creates a Desktop shortcut and a Start Menu entry named **Vesper Engine**
   and offers to launch it.
3. The installer can add the install folder to your user `PATH`, so `vesper` works in a new
   terminal.

Silent install (used by scripts):

```bat
Vesper-Engine-0.1.0-Setup.exe /S /dir=C:\Users\you\Vesper Engine
```

After installation the folder contains:

```
vesper.exe             Command line toolchain
vesper-engine.exe      Vesper Engine server (written in Vesper, AOT-compiled)
studio\index.html      Studio UI
starter\               Starter project (copied to %USERPROFILE%\.vesper\projects\starter on first run)
stdlib\firebase.vsp    Standard library helpers
examples\              All example projects
GUIDE.md               This guide
vsp-dmg.exe            DMG packaging helper
```

Open a new terminal and run:

```sh
vesper version
vesper doctor
vesper engine
```

### 2.2 Linux — tar.gz install

File: `installers/vesper-0.1.0-linux-x86_64.tar.gz`

```sh
tar -xzf vesper-0.1.0-linux-x86_64.tar.gz
cd vesper-0.1.0-linux
sh install.sh
```

`install.sh` copies files to `${XDG_DATA_HOME:-$HOME/.local/share}/vesper` and links
`vesper` and `vesper-engine` into `~/.local/bin`. Add `~/.local/bin` to your `PATH` if it is not
already there. Then:

```sh
vesper version
vesper engine --no-open
```

The archive contains the statically linked `vesper` CLI, the statically linked `vesper-engine`
server, `studio/index.html`, `starter/`, `stdlib/`, `examples/`, `vsp-dmg` (Linux DMG helper),
and this guide.

To compile `.vsp` apps on Linux, install Clang (`sudo apt install clang`). The Android APK step
needs Java + Android SDK build-tools/platform. `--skip-mobile` skips the APK.

### 2.3 macOS — DMG

File: `installers/Vesper-Engine-0.1.0.dmg`

Open the DMG, drag **Vesper Engine** to Applications, and launch it. The app starts the Engine
server and opens Studio in your default browser at `http://127.0.0.1:4317/`.

The DMG contains an x86_64 macOS app bundle (the Engine binary is cross-compiled with Zig; the
Studio UI is the same single-file HTML app). It was built on Windows and **has not been launched
on a physical Mac in this release** — see [Limits](#15-limits-and-honest-status). The `.app`
includes `studio/`, `starter/`, `stdlib/`, `examples/`, `GUIDE.md`, and `vsp-dmg`.

### 2.4 Requirements to compile programs

Running compiled apps needs nothing extra. Compiling `.vsp` code needs:

| Tool | Needed for | Notes |
|---|---|---|
| Clang (`clang` on PATH, or `VSP_CC`) | All native builds on the host | LLVM/Clang; Windows: LLVM installer, MSYS2, or llvm-mingw |
| Zig 0.17.x (`zig` on PATH, or `VSP_ZIG`) | Cross-building Linux and macOS binaries from Windows | Optional; if missing, the Linux archive falls back to an install-time C build script and the DMG falls back to a build-on-first-run launcher |
| JDK (`java`, `javac`, `jar`, `keytool`) + Android SDK (`aapt2`, `d8`, `apksigner`, `zipalign`, platform `android.jar`) | Android APK packaging | Set `ANDROID_HOME`; or use `--skip-mobile` |
| `curl` | Vesper AI Agent (CLI); Engine AI on Linux/macOS | Windows Engine AI uses built-in WinHTTP |
| `vsp-dmg` helper | `.dmg` packaging | Included in the repo at `tools/bin/vsp-dmg.exe`; installed with Engine |

Run `vesper doctor` to check every tool.

### 2.5 Running from the repository (without installing)

```sh
# From the repository root, using the built release CLI:
compiler/target/x86_64-pc-windows-gnu/release/vesper.exe doctor
compiler/target/x86_64-pc-windows-gnu/release/vesper.exe run examples/01_hello_math/project.vspep
```

The repository keeps the Engine binary at `engine/vesper-engine.exe`, Studio at
`engine/studio/index.html`, and the starter project at `engine/starter/`, so `vesper engine` works
from a source checkout too.

---

## 3. Quick start and CLI

Run `vesper` with no arguments to list every command and option.

```
vesper <command> [options]
```

| Command | What it does |
|---|---|
| `vesper run <file> [--headless] [-- app args]` | Compile AOT, then execute. Accepts `.vsp`, `.vspep`, `.rs` (migration mode) |
| `vesper compile <file> [options]` | Prompt for App Name + Android Package Name, then build all four outputs in one folder |
| `vesper engine [project.vspep\|folder] [options]` | Start Vesper Engine Studio |
| `vesper agent [prompt...] [options]` | Vesper AI Agent (one-shot or interactive) |
| `vesper new <name>` | Create `<name>/` with `<name>.vspep`, `src/main.vsp`, README |
| `vesper fmt <file.vsp>` | Trim trailing whitespace |
| `vesper doctor` | Check Clang, Zig, Java, Android SDK, DMG helper, curl, Engine binary |
| `vesper version` | Print the version |
| `vesper help [command]` | General help or help for one command |
| `vesper bundle ...` | Developer helper: package a staging folder into Windows installer + Linux tar + DMG |

### 3.1 `vesper run`

```sh
vesper run examples/01_hello_math/project.vspep
vesper run examples/02_roblox_gui/project.vspep --headless
vesper run examples/05_lan_multiplayer/project.vspep --headless -- client 127.0.0.1
vesper run myfile.rs                 # migration mode
vesper run myfile.vsp -- --port 8080 # pass app arguments after --
```

- `--headless` sets `VSP_HEADLESS=1` in the app. It is **not** passed to your `arg()` values.
- App arguments go after `--` and are read with `argcount()` / `arg(i)`.
- The first argument (`arg(0)`) is the executable name; user arguments start at `arg(1)`.
- Headless mode:
  - UI calls print `[UI] ...` lines instead of opening windows.
  - Media calls print `[media] open ...`.
  - `gfx_loop` runs one frame and returns.
  - The HTTP server and LAN still work normally.

### 3.2 `vesper compile`

```sh
vesper compile path/to/app.vsp
vesper compile path/to/project.vspep --name "My App" --package com.example.myapp --out dist/myapp --no-prompt
vesper compile path/to/app.vsp --skip-mobile
```

Without `--name` / `--package` (and without `--no-prompt`) Vesper asks:

```
App Name [default]: My App
Android Package Name [com.vesper.myapp]: com.example.myapp
```

It validates the Android package (at least two dot-separated segments, letters/digits/underscore,
not Java keywords) and writes all outputs into one folder (default `dist/<slug>`).

### 3.3 `vesper engine`

```sh
vesper engine                                # ./project.vspep, else bundled starter (user-writable copy)
vesper engine examples/06_voxel_sandbox/project.vspep --dev --port 4400
vesper engine myproject --no-open
vesper engine myproject --build              # build all installers and exit
```

- `--port N` (default 4317), `--no-open`, `--dev` (badge changes to development), `--build`.
- `--watch` is accepted but is **not** a file watcher in v0.1; it only enables dev mode and says so.
- On first run with no project, the bundled starter is copied to
  `%USERPROFILE%\.vesper\projects\starter` (Windows) or `~/.vesper/projects/starter` and opened, so
  Studio always has a writable project.
- `vesper engine` sets `VSP_VESPER_EXE` so Studio's Run/Build buttons call the same `vesper`.

### 3.4 Other commands

```sh
vesper new my-game
# creates my-game/my-game.vspep, my-game/src/main.vsp, my-game/README.md
vesper fmt src/main.vsp
vesper doctor
```

`vesper new` creates a project with `entry = "src/main.vsp"`. `--build`/`compile` on `.vspep`
uses the entry from the project file and the project name as the default app name.

---

## 4. Vesper language

Source files use `.vsp` (UTF-8). Comments start with `//` (project files also accept `#`).
Statements are separated by newlines or `;`.

### 4.1 Ultra-simple statements

```vesper
"Hello World"          // a standalone string prints itself
1 + 2 * 5 - 1          // bare math prints itself (prints 10)

ui = enabled
fullscreentoggle(f11) = true
game = enable
```

These three settings are real builtins: `ui = enabled` prepares the native window for widgets,
`fullscreentoggle(f11) = true` makes F11 toggle fullscreen, and `game = enable` prepares the game
canvas. Media shortcuts: `playvideo(src)`, `playaudio(src)`, `playimage(src)`.

### 4.2 Variables and types

```vesper
let name = "Nova"      // immutable
var score = 10         // mutable
const LIMIT = 100

let i: int = 7
let f: float = 3.5
let ok: bool = true
let text: string = "hi"
```

Types: `int` (64-bit), `float` (64-bit), `bool`, `string`, `void`, arrays `[T]`/`T[]`, lists
`List<T>`, pointers `*T`, structs, classes, interfaces, function types for callbacks.

String templates: `"Hello, ${name}! Score=${score + 1}"`.

Operators: `+ - * / % **` (power), comparisons, `&& || !`, `& | ^ ~ << >>`, assignment
`= += -= *= /= %=`, `++ --`, ternary `cond ? a : b`, `as` casts, `&x` address-of, `*p` deref.

### 4.3 Control flow

```vesper
if score > 10 {
  print("high")
} else if score > 5 {
  print("mid")
} else {
  print("low")
}

while score > 0 {
  score -= 1
}

for i in 0..5 { print(i) }     // 0,1,2,3,4
for i in 0..=5 { print(i) }    // 0..5 inclusive

break
continue

// match and loop exist in the parser; the common form is if/else + while/for.
```

> Syntax note: do not wrap a complete `if` condition in parentheses that continue with an
> operator, for example `if (a) || (b) {` parses as a parenthesized condition followed by `{`.
> Write `if a || b {` instead. Parentheses around function calls are normal.

### 4.4 Functions

```vesper
fn add(a: int, b: int = 10) -> int {
  return a + b
}

fn greet(who: string) {        // no return type = void
  print("Hello " + who)
}

print(add(5))        // 15
print(add(b = 3, a = 4))  // 7

fn identity<T>(x: T) -> T { return x }
print(identity<int>(7))
print(identity("vesper"))
```

Callbacks are written as `fn(...) { ... }` and passed to `button`, `onclick`, `gfx_loop`,
`httpserve`, `spawn`.

### 4.5 Structs, classes, interfaces

```vesper
interface Named {
  fn label() -> string
}

struct Point {
  x: float
  y: float
}

class Animal {
  name: string = "?"
  fn init(name: string) { self.name = name }
  fn speak() -> string { return self.name + " makes a sound" }
}

class Dog extends Animal implements Named {
  fn init(name: string) { self.name = name }
  fn speak() -> string { return self.name + " barks" }
  fn label() -> string { return "dog:" + self.name }
}

let p = Point { x = 1.5, y = 2.0 }
let d = new Dog("Rex")
print(d.speak())   // Rex barks
print(d.label())   // dog:Rex
```

### 4.6 Lists and arrays

```vesper
let nums = new List<int>()
nums.push(10)
nums.push(20)
nums.set(1, 99)
print(nums.get(1))     // 99
print(nums.len())      // 2
print(nums[1])         // 99 (index syntax works)

let names = new List<string>()
names.push("a")
names.push("b")
print(names.pop())     // b
print(names.join("-")) // a
names.clear()

let arr = [3, 6, 9]
arr[0] = 5
print(arr[0] + len(arr))   // 8
```

`split(text, sep)` returns `List<string>`.

### 4.7 Async, spawn, threads, mutex

```vesper
async fn slow_square(x: int) -> int {
  sleep(20)
  return x * x
}

let task = slow_square(9)
print(await task)          // 81

let th = spawn(fn() -> int {
  sleep(10)
  return 42
})
print(await th)            // 42

var counter = 0
var m = mutex()
let t1 = spawn(fn() {
  var i = 0
  while i < 1000 {
    lock(m)
    counter = counter + 1
    unlock(m)
    i = i + 1
  }
})
await t1
print(counter)             // 1000
```

`spawn` runs a callback on a new native thread. `await` waits for the result (int, float, bool,
string, or void).

### 4.8 Unsafe and pointers

```vesper
unsafe {
  let ptr: *int = alloc(8) as *int
  *ptr = 12345
  print(*ptr)
  free(ptr)
}
```

`alloc(bytes)` allocates raw memory; `free(p)` releases it. Pointers are not memory-safe.

### 4.9 Imports and projects

```vesper
import "scene.vsp"
```

Imports are resolved relative to the importing file and from standard library folders
(`./stdlib`, next to the executable, `VSP_STDLIB`). Every imported file is merged once; top-level
statements of imported files run before the importing file's statements. Functions and classes
are visible across files.

### 4.10 `.vspep` project files

A project file is a small INI-like file:

```ini
# My project
[project]
name = Starter Scene
entry = src/main.vsp
version = 0.1.0
scripts = src/main.vsp, src/scene.vsp

[window]
width = 1280
height = 720
```

- `entry` is the main `.vsp` file run/compiled.
- `scripts` lists the project's `.vsp` files for the compiler/Studio. Studio also discovers `.vsp`
  files in the project root and `src/`.
- `version` is used in packaging metadata.
- `[window]` width/height are stored project settings (Studio preview).

### 4.11 `.rs` migration mode

`vesper run file.rs` and `vesper compile file.rs` accept Rust source and apply a small translator
(`compiler/src/migrate.rs`) for common starter patterns (functions, `println!`, `let`, basic
arithmetic). It is **not** a general Rust compiler; unsupported Rust produces parse errors. Use
`.vsp` for real projects.

---

## 5. Built-in functions

Run `vesper help` for CLI help. The language builtins:

### Console and system

| Function | Description |
|---|---|
| `print(x)` / `println(x)` / `say(x)` | Print a value or string with newline |
| `assert(cond)` | Check a condition |
| `input(prompt)` / `readline(prompt)` | Read a line from the terminal |
| `exit(code)` | Exit the app |
| `sleep(ms)` | Sleep milliseconds |
| `time()` | Seconds since epoch (float) |
| `clock()` | Milliseconds counter (int) |
| `random()` | Float in [0, 1) |
| `randomint(lo, hi)` | Random integer |
| `env(name)` | Environment variable or `""` |
| `appdir()` | Folder that contains the running executable |
| `cwd()` | Current working directory |
| `argcount()` / `arg(i)` | App arguments; `arg(0)` is the executable |
| `openurl(url)` | Open a URL/file with the system handler |
| `shell(cmd)` / `shelloutput(cmd)` | Run a shell command; `shelloutput` returns stdout |
| `listdir(path)` | Newline-separated names of entries in a folder |

### Files and HTTP

| Function | Description |
|---|---|
| `readfile(path_or_url)` | Read a text file; URLs use HTTP(S) |
| `writefile(path, data)` | Write text (creates parent folders); returns bool |
| `appendfile(path, data)` | Append text; returns bool |
| `fileexists(path)` | True if the file exists |
| `deletefile(path)` | Delete a file; returns bool |
| `downloadfile(url, savepath)` | Download to a file; returns saved path (empty on failure) |
| `httpget(url)` | GET a URL, return body |
| `httppost(url, body, content_type)` | POST a body |
| `httprequest(method, url, headers, body)` | Full HTTP request; headers separated by CRLF (`\r\n`) |
| `httpserve(port, handler)` | Start a small local HTTP server (loopback only). `handler(request) -> string` returns `"<status> <content-type>\n<body>"` |

`httpserve` serves on `127.0.0.1` and adds permissive CORS headers. It handles one request at a
time and accepts bodies up to 32 MB. On Windows, `httprequest` uses WinHTTP; on Linux/macOS it
uses `curl`.

### Strings, encoding, crypto, JSON

| Function | Description |
|---|---|
| `len(x)` | Length of string or collection |
| `str(x)`, `int(x)`, `float(x)`, `bool(x)` | Conversions |
| `upper`, `lower`, `trim` | Case and whitespace |
| `substr(text, start, length)` | Substring (`length` optional; -1 = to end) |
| `contains`, `startswith`, `endswith`, `indexof` | Search (indexof returns -1 when missing) |
| `replace(text, from, to)` | Replace all |
| `split(text, sep)` | Split into `List<string>` |
| `join(list, sep)`, `chr(code)`, `ord(text)` | Join / character codes |
| `urlencode`, `urldecode`, `jsonescape`, `striptags` | Encoding and HTML-to-text |
| `base64encode`, `base64decode` | Base64 |
| `sha256`, `sha512`, `hmacsha256(key, data)` | Hashes / MAC |
| `pbkdf2(password, salt, iterations)` | Key derivation |
| `randomhex(bytes)`, `uuid()` | Random values |
| `hex(n)`, `bin(n)` | Number formatting |
| `jsonget(json, path)` | Raw JSON value at path, e.g. `"a.b[2]"`; `""` = root |
| `jsonstr(json, path)` | JSON string decoded (missing path returns `""`) |
| `jsonint`, `jsonfloat`, `jsonbool` | Typed JSON values at path |
| `jsonarraylen(json, path)` | Length of JSON array at path (`""` = root) |
| `jsonarrayget(raw_array, index)` | Raw JSON element of an array string (e.g. `jsonget(json, "items")`) |

### Math

`abs`, `min`, `max`, `clamp(x, lo, hi)`, `sqrt`, `pow(a, b)`, `sin`, `cos`, `tan`, `asin`, `acos`,
`atan`, `atan2(y, x)`, `floor`, `ceil`, `round`, `log`, `log10`, `exp`.

### Memory and concurrency

`alloc(bytes)`, `free(ptr)`, `mutex()`, `lock(m)`, `unlock(m)`, `spawn(fn)`, `await task`.
`async fn` functions can be awaited directly.

---

## 6. UI and 2D game canvas

### 6.1 UI builtins (native Win32 window; console fallback on Linux/macOS)

```vesper
ui = enabled
fullscreentoggle(f11) = true

fn on_click() { print("clicked") }

window("My App", 900, 600)
frame(20, 20, 400, 200, "#111c33")
label("Hello", 40, 40, 24, "#ffffff", 300, 36)
let name_box = inputbox("Your name", 40, 90, 280, 36, "")
let go_btn = button("Go", 40, 140, 140, 40, on_click, "#2563eb", "#ffffff")
let out_box = textbox("Output here", 460, 40, 400, 300, true)
settext(out_box, "Updated text")
setcolor(go_btn, "#7c3aed")
```

Signatures:

| Call | Arguments |
|---|---|
| `window(title, width, height)` | Create the main window |
| `frame(x, y, width, height, color)` | Colored rectangle panel |
| `label(text, x, y, size, color, width, height)` | Text label |
| `button(text, x, y, width, height, callback, color, textcolor)` | Button; invokes `callback` on click |
| `inputbox(placeholder, x, y, width, height, value)` | Editable text input; read with `inputvalue(widget)` |
| `textbox(text, x, y, width, height, readonly)` | Multi-line read-only/editable text box |
| `begincolumn(x, y, width, itemheight, gap)` / `beginrow(...)` / `endlayout()` | Simple auto-layout |
| `onclick(widget, callback)` | Attach a click callback |
| `inputvalue(widget)` | Read widget text |
| `settext(widget, text)` / `setcolor(widget, color)` | Update widget |
| `show(widget, bool)` / `hide(widget)` | Visibility |
| `settitle(text)` / `closewindow()` | Window title / close |

Colors are `"#rgb"` or `"#rrggbb"`. On Windows widgets are drawn with Win32 GDI and clicks run
your Vesper callbacks. On Linux/macOS the same calls print `[UI] ...` lines to the terminal and
no native window opens.

### 6.2 2D game canvas (`gfx_*`)

```vesper
game = enable
gfx_settitle("My Game")

var x = 100.0
fn update(dt: float) {
  if gfx_key(d) { x = x + 200.0 * dt }
  gfx_clear("#0b1222")
  gfx_rect(x, 200.0, 60.0, 60.0, "#38bdf8")
  gfx_text("WASD to move", 20.0, 20.0, 20.0, "#ffffff")
  if gfx_key(escape) { gfx_quit() }
}
gfx_loop(update)
```

| Function | Description |
|---|---|
| `gfx_loop(update)` | Open a 1280×720 Win32 canvas and call `update(dt)` each frame; in headless mode calls `update(0.016)` once |
| `gfx_clear(color)` | Fill background |
| `gfx_rect(x, y, w, h, color)` | Filled rectangle |
| `gfx_circle(x, y, r, color)` | Filled circle |
| `gfx_line(x1, y1, x2, y2, width, color)` | Line |
| `gfx_poly(x1, y1, x2, y2, x3, y3, color)` | Filled triangle (3 points) |
| `gfx_text(text, x, y, size, color)` | Text |
| `gfx_key(key)` | Is key down; letters `a`–`z`, digits, `up`, `down`, `left`, `right`, `space`, `enter`, `shift`, `ctrl`, `escape` |
| `gfx_mousex()`, `gfx_mousey()`, `gfx_mousedown()` | Mouse state (canvas coordinates) |
| `gfxwidth()`, `gfxheight()` | Canvas size (1280×720) |
| `gfx_settitle(title)`, `gfx_quit()` | Title / exit loop |

This is a 2D drawing API. `gfx_poly` draws triangles, so pseudo-3D/isometric scenes are possible
(see the voxel sandbox example), but there is **no 3D mesh, lighting, physics, or shader engine**.

### 6.3 Media

`playvideo(src)`, `playaudio(src)`, `playimage(src)` open the file/URL with the operating system's
default handler on Windows. In headless mode they print `[media] open <src>`. On Linux/macOS they
use `xdg-open`/`open` when available.

---

## 7. LAN multiplayer

Built-ins for LAN play:

| Function | Description |
|---|---|
| `openlan(port)` | Host a game on a TCP port (prints local IPv4 addresses); returns bool |
| `joinlan(host, port)` | Connect to a host; returns bool |
| `lansend(message)` | Send a message frame to all peers; returns number of peers reached |
| `lanrecv()` | Return the next available message, or `""` if none |
| `lanclients()` | Number of connected peers on the host |
| `lanclose()` | Close the server/connections |

Messages are length-prefixed UTF-8 strings; one `lanrecv()` returns one whole message. The host
exposes itself on all network interfaces, so devices on the same Wi-Fi/LAN can connect with the
host's IPv4 address. Windows Firewall may ask for permission the first time; allow private
networks. This uses raw TCP on your LAN — it is not an internet matchmaking service and has no
encryption/authentication.

See `examples/05_lan_multiplayer/` for a host + client demo that was tested with two local
processes.

---

## 8. Vesper Engine and Studio

Vesper Engine is the project server **written in Vesper** (`engine/src/main.vsp`, `util.vsp`,
`ai.vsp`) and compiled AOT to `vesper-engine`. It serves a local Studio UI, manages a project's
files, runs/builds the project through `vesper`, and proxies AI requests.

### 8.1 Starting Engine

```sh
vesper engine                                   # starter project, http://127.0.0.1:4317/
vesper engine path/to/project.vspep --dev
vesper engine path/to/project.vspep --port 4400 --no-open
vesper engine path/to/project --no-open         # folder containing project.vspep
```

You can also start `vesper-engine.exe` directly:

```sh
vesper-engine --project C:\path\to\project.vspep --port 4317 --no-open
```

Environment variables:

| Variable | Meaning |
|---|---|
| `VSP_STUDIO` | Path to `studio/index.html` |
| `VSP_ENGINE_PROJECT` | Default project if `--project` is absent |
| `VSP_ENGINE_PORT` | Default port if `--port` is absent |
| `VSP_DEV=1` | Development mode badge |
| `VSP_VESPER_EXE` | `vesper` executable used by Run/Build (set automatically by `vesper engine`) |

When Studio opens at `http://127.0.0.1:4317/`, it loads `GET /` (the Studio HTML).

### 8.2 Studio tour

- **Top bar**: project name, mode badge, Save, Run, Build, + File, AI panel toggle.
- **Menu bar**: File (new file, save, save project, rename project, reload), Edit (trim trailing
  spaces), View (toggle AI, reset preview camera, auto-rotate), Run (headless run, build), Help
  (About, shortcuts, preview-vs-real limits).
- **Explorer** (left): project `.vsp` files grouped by folder. A dot marks unsaved changes. Buttons:
  New file, Save project, Reload. Creating `src/player.vsp` writes the file into the project and
  adds it to the project script list.
- **Scene Preview** (center top): an interactive Studio **demo** canvas — isometric voxel island
  with spawn crystal, player, golden tree, sun, camera; drag to orbit, scroll to zoom, buttons for
  Orbit / Grid / Shade / reset / fit. This viewport is rendered by Studio JavaScript for visual
  presentation; it is **not** connected to the compiled Vesper runtime and is not a 3D engine.
- **Editor** (center): tabs for open files, line-number gutter, monospace editor, Tab indents two
  spaces, Ctrl+S saves. The engine's file API reads/writes files relative to the project folder and
  rejects `..`, absolute paths, drive letters and other traversal attempts.
- **Terminal** (center bottom): shows the output of Run and Build. Run calls `vesper run <entry>
  --headless` in the project folder and prints output. Build calls `vesper compile <entry> --name
  <project> --package <auto package> --out build --no-prompt`. Since the Engine server handles one
  request at a time and calls the CLI synchronously, the browser waits until it finishes; GUI
  programs that stay open should be launched from a terminal with `vesper run`.
- **Scene / Inspector** (right): Studio preview objects (World, Voxel Island, Spawn Point, Player,
  Golden Tree, Sun, Camera). Select an object to edit its name, position, color and visibility in
  the preview. The Inspector states clearly that these are Studio preview objects.
- **AI panel** (far right; hidden automatically on narrow windows, toggle with **✦ AI**).
- **Status bar**: AOT/native indicator, active file, cursor line/column, engine version + port.

### 8.3 Engine HTTP API

The Engine server exposes these endpoints on `127.0.0.1:<port>` (JSON with permissive CORS):

| Method + path | Purpose |
|---|---|
| `GET /` | Studio HTML |
| `GET /api/health` | `{ok, engine, version, mode, aot, project, port, ai}` |
| `GET /api/project` | Project metadata and scripts |
| `GET /api/file?path=...` | Read a file (`path` URL-encoded) |
| `POST /api/file/read` | Body `{path}` → `{ok, path, content}` |
| `POST /api/file` | Body `{path, content}` → save file |
| `POST /api/project` | Body `{name, entry, version, scripts, window:{width,height}}` → save `.vspep` |
| `POST /api/run` | Body `{entry}` → `{ok, output, command}` (headless run) |
| `POST /api/build` | Body `{entry}` → `{ok, output, outDir, package}` (all installers) |
| `POST /api/ai/models` | Body `{base_url, api_key, model, protocol}` → `{ok, protocol, models}` |
| `POST /api/ai/chat` | Body below → `{ok, text}` or `{ok:false, error}` |

`/api/ai/chat` body:

```json
{
  "base_url": "https://api.openai.com/v1",
  "api_key": "sk-...",
  "model": "gpt-4o-mini",
  "protocol": "auto",
  "reasoning": "medium",
  "messages": [{"role": "user", "content": "earlier message"}],
  "prompt": "Fix the button callback",
  "active_path": "src/main.vsp",
  "active_content": "...editor content...",
  "files": [{"name": "notes.vsp", "content": "..."}],
  "images": [{"mime": "image/png", "data": "<base64>"}]
}
```

A response is HTTP 200 with `{"ok":true,"text":"..."}` or `{"ok":false,"error":"..."}`.

### 8.4 Starter project

`engine/starter/project.vspep` has two scripts (`src/main.vsp` and `src/scene.vsp`). The entry
imports the scene helper, sets `ui = enabled`, `fullscreentoggle(f11) = true`, `game = enable`,
prints scene summary lines, and lays out a small window with a button. It is a safe project to
press **Run** on (it finishes immediately and prints terminal-style output).

### 8.5 Limits of Engine/Studio

- The server is single-threaded; long Build requests block other Studio API calls until done.
- Run is **headless**. Studio does not embed a live game window or hot reload.
- The Scene Preview and Inspector are Studio-only demos. `.vspep` files do not declare scene
  objects, and there is no 3D scene runtime or physics.
- Studio is a single HTML/CSS/JS file (no build step, no external CDN). The Engine backend, project
  logic, AI proxy, HTTP API and file/build/run handling are written in Vesper.

---

## 9. Vesper AI Agent (CLI)

`vesper agent` is a coding assistant that works against any chat endpoint that follows the
OpenAI Chat Completions API or the Anthropic Messages API. It uses `curl` for HTTP(S).

### 9.1 Setup

```sh
vesper agent --setup
```

Prompts (press Enter to keep the current value):

1. **Base URL** — e.g. `https://api.openai.com/v1`, `https://api.anthropic.com`,
   `http://localhost:11434/v1`, `http://localhost:1234/v1`
2. **API Key** — optional for local models (blank keeps current)
3. **Model** — e.g. `gpt-4o-mini`, `claude-sonnet-4-5`, `llama3.1`
4. **Protocol** — `auto`, `openai`, or `anthropic`
5. **Reasoning level** — `low`, `medium`, `high`, `deep`

Settings are saved to `%USERPROFILE%\.vesper\agent.json` (Windows) or
`~/.vesper/agent.json` (Unix). The API key is stored in plain text there; protect that file.

Show settings: `vesper agent --config` (the key is masked).

Environment overrides: `VSP_AI_BASE_URL`, `VSP_AI_API_KEY`, `VSP_AI_MODEL`,
`VSP_AI_PROTOCOL`, `VSP_AI_REASONING`, `VSP_CURL`, `VSP_AI_INSECURE=1` (skip TLS verification for
local self-signed endpoints; CLI only).

### 9.2 Fetch Models

```sh
vesper agent --models
```

Calls `GET <base>/models` (OpenAI style) or `GET <base>/v1/models` (Anthropic style), then prints
the sorted model IDs. Errors show the API message (HTTP status and `error.message`) or a network
error. Anthropic-style discovery is supported; if a proxy does not implement `/models`, type a
model name manually.

### 9.3 One-shot prompts, files, images

```sh
vesper agent "Explain async/await in Vesper" --reasoning high
vesper agent "Review this file" --file src/main.vsp --image screenshot.png
vesper agent "Write a LAN lobby" --model gpt-4o-mini --protocol openai --reasoning deep
```

- `--file PATH` / `-f` / `--attach`: attach text/code (up to 2 MB each) inside a fenced block in
  the user message. Repeatable.
- `--image PATH` / `-i`: attach PNG/JPEG/GIF/WebP (up to 12 MB each) as base64 image content.
  Repeatable. OpenAI uses `image_url` data URLs; Anthropic uses `image` blocks with `source.type =
  base64`.
- `--chat` forces interactive mode even when a prompt is given.
- One-shot prints only the model's text reply.

### 9.4 Interactive chat

```sh
vesper agent --chat
```

Commands inside chat:

| Command | Effect |
|---|---|
| `/models` | Fetch and print models from the endpoint |
| `/model NAME` | Change model |
| `/reasoning low\|medium\|high\|deep` | Change reasoning level |
| `/attach PATH` | Queue a text file for the next message |
| `/image PATH` | Queue an image for the next message |
| `/clear` | Clear conversation history |
| `/config` | Show settings (masked key) |
| `/help`, `/exit` | Help / quit |

The last 24 history entries are sent; attachments clear after each sent message. Ctrl+D/Ctrl+C
exit.

### 9.5 Protocols, reasoning, compatibility

**Auto protocol selection**: explicit `--protocol`/config wins. Otherwise an Anthropic protocol is
used when the Base URL contains `anthropic` or the model name starts with `claude`; all other
cases use OpenAI.

**Base URL normalization**:

- If the URL has no path after the host (e.g. `https://api.openai.com`), Vesper appends `/v1` for
  OpenAI; Anthropic endpoints use `/v1/messages` or `/v1/models`.
- If you already include a path (e.g. `https://api.openai.com/v1`, `http://localhost:11434/v1`),
  it is kept.
- OpenAI leaf endpoints: `/chat/completions`, `/models`. Anthropic: `/messages`, `/models`.

**Authentication headers**:

- OpenAI: `Authorization: Bearer <key>` (only if a key is set).
- Anthropic: `x-api-key: <key>` and `anthropic-version: 2023-06-01`.

**Reasoning levels** (both CLI and Studio):

| Level | System prompt guidance | OpenAI `reasoning_effort` | Anthropic `max_tokens` | Anthropic extended thinking |
|---|---|---|---|---|
| Low | "Reasoning level: LOW" | `low` | 1536 | no |
| Medium | "Reasoning level: MEDIUM" | `medium` | 3072 | no |
| High | "Reasoning level: HIGH" | `high` | 6144 | enabled, budget 2048 (native Anthropic only) |
| Deep | "Reasoning level: DEEP" | `high` | 8192 | enabled, budget 4096 (native Anthropic only) |

- `reasoning_effort` is sent only when the Base URL contains `api.openai.com` or the model starts
  with `o1`, `o3`, `o4`, or `gpt-5`. Other OpenAI-compatible servers get the reasoning instruction
  in the system prompt only, because many reject unknown fields.
- Anthropic extended thinking (`"thinking":{"type":"enabled","budget_tokens":...}`) is sent only
  for `api.anthropic.com` with a model starting with `claude` and level high/deep. Some
  Anthropic-compatible proxies do not support this; if one rejects it, use low/medium or the
  OpenAI protocol.
- Deep maps to OpenAI's highest standard effort `high`; there is no separate "deep" API field.

**Provider examples** (configure with `vesper agent --setup`):

| Endpoint | Base URL | Protocol | Model example | Key |
|---|---|---|---|---|
| OpenAI | `https://api.openai.com/v1` | openai/auto | `gpt-4o-mini` | required |
| Anthropic | `https://api.anthropic.com` | anthropic/auto | `claude-sonnet-4-5` | required |
| Ollama | `http://localhost:11434/v1` | openai | `llama3.1` | blank |
| LM Studio | `http://localhost:1234/v1` | openai | loaded model name | blank |
| llama.cpp server | `http://localhost:8080/v1` | openai | loaded model | blank |

**Agent tests in this release**: the CLI was tested against a local mock HTTP server for model
fetching, OpenAI chat, Anthropic chat, auth headers, reasoning parameters, text/image attachments,
interactive commands, and connection errors. It was not tested against a paid OpenAI or Anthropic
account in this environment (no keys were provided). Some reasoning models reject extra fields
such as `max_tokens` or `temperature`; Vesper sends only `model`, `messages`, optional
`reasoning_effort`, and for Anthropic `max_tokens`/`system`/optional `thinking`.

---

## 10. AI inside Studio

The **Vesper AI Agent** panel in Studio mirrors the CLI features.

1. **Base URL** — OpenAI- or Anthropic-compatible endpoint.
2. **API Key** — password field with Show/Hide; optional for local models. Stored only in this
   browser's `localStorage` (key `vesper.studio.ai.v1`); sent only to your local Engine server.
3. **Protocol** — Auto-detect, OpenAI-compatible, Anthropic-compatible.
4. **Reasoning** — Low / Medium / High / Deep.
5. **Model** — free text plus suggestions from **Fetch Models**. Fetch calls the Engine's
   `/api/ai/models`; success shows a status line and fills the model dropdown; failure shows the
   API or network error.
6. **Attach file / Attach image** — buttons open file pickers (up to 8 text files ≤2 MB each, up
   to 4 images ≤8 MB each, PNG/JPEG/GIF/WebP). Attachments appear as removable chips. You can also
   paste an image while focus is inside the AI panel.
7. **Send active file** (checkbox, on by default) — sends the active editor file path and content
   as context so the model can edit or explain your code.
8. **Send** (or Ctrl+Enter) — sends `messages` (last 16 turns of chat history), the new prompt,
   attachments, active file context, and settings to `/api/ai/chat`.

The Engine builds the provider request in Vesper (`engine/src/ai.vsp`), using the same protocol
normalization, auth headers, reasoning mapping, image handling, and system prompt as the CLI. The
system prompt explains Vesper syntax, UI/gfx/LAN/HTTP built-ins, honest v0.1 limits, and asks for
complete code fixes. The chat pane renders plain text with basic Markdown: fenced code blocks,
inline code, bold, headings, and bullets. Conversation clear (⌫) keeps settings and attachments.

Errors (missing key, bad Base URL, 404 model, network failure, API error message) appear in the
chat as an error bubble and in the connection status line.

---

## 11. Standard library and Firebase chat

Language built-ins (section 5) are always available. `stdlib/firebase.vsp` adds Firebase REST
helpers. Import it from a project script:

```vesper
import "firebase.vsp"
```

### 11.1 Functions

| Function | REST call |
|---|---|
| `firebase_push(base, path, token, body_json)` | `POST <base>/<path>.json` — creates a keyed child |
| `firebase_get(base, path, token)` | `GET <base>/<path>.json` |
| `firebase_set(base, path, token, body_json)` | `PUT <base>/<path>.json` — replace value |
| `firebase_update(base, path, token, body_json)` | `PATCH <base>/<path>.json` — merge fields |
| `firebase_delete(base, path, token)` | `DELETE <base>/<path>.json` |
| `fb_url(base, path, token)` | Build a REST URL (adds `?auth=<token>` when a token is given) |
| `fb_headers()` | Returns `Content-Type: application/json` |
| `firebase_signup(api_key, email, password)` | Auth REST: `accounts:signUp` |
| `firebase_signin(api_key, email, password)` | Auth REST: `accounts:signInWithPassword` |
| `firebase_token(auth_json)` | Read `idToken` from an auth response |

`base` is your Realtime Database URL such as `https://my-app-default-rtdb.firebaseio.com`.
Auth uses the `?auth=` query parameter with either a database secret (legacy) or a Firebase Auth
ID token from `firebase_token(firebase_signin(...))`.

### 11.2 Realtime Database rules for testing

For local testing only, allow access to `messages`:

```json
{
  "rules": {
    "messages": {
      ".read": true,
      ".write": true
    }
  }
}
```

Do not ship open rules in public apps. Use Firebase Auth (`firebase_signin`) and rules such as
`".read": "auth != null"`.

### 11.3 Chat example

`examples/08_firebase_chat/` implements a Discord/WhatsApp-style chat window with channels,
messages, an input box, and a Send button.

- **Demo mode** (no `FIREBASE_DB_URL`): messages are stored locally, works offline.
- **Live mode**: set `FIREBASE_DB_URL` and optionally `FIREBASE_TOKEN`, then run. Sending reads the
  current `messages` JSON array with `firebase_get`, appends `{user, text, at}`, writes it back
  with `firebase_set`, and refreshes shows the array with `chat_render_text()`. That is REST
  read/write polling, not a WebSocket subscription.

```sh
vesper run examples/08_firebase_chat/project.vspep --headless
FIREBASE_DB_URL=https://my-app-default-rtdb.firebaseio.com vesper run examples/08_firebase_chat/project.vspep
```

Live Firebase was not tested against a real project in this environment; the demo mode and HTTP
request code paths were tested.

---

## 12. Examples

All examples are under `examples/`. Every directory has a `project.vspep` and `.vsp` scripts. All
were compiled and run headless in this release (results noted).

| # | Folder | What it shows | Run |
|---|---|---|---|
| 01 | `01_hello_math` | Standalone strings/math, variables, templates, loops, functions | `vesper run examples/01_hello_math/project.vspep` |
| 02 | `02_roblox_gui` | Roblox-style lobby HUD: top bar, lobby panel, leaderboard, input, buttons, hotbar | `vesper run examples/02_roblox_gui/project.vspep` |
| 03 | `03_media_player` | Media player layout + `playimage`/`playaudio`/`playvideo` | `vesper run examples/03_media_player/project.vspep --headless` |
| 04 | `04_files_network` | File write/append/read/list/delete, SHA-256, Base64, JSON, optional `httpget`/`downloadfile` | `vesper run examples/04_files_network/project.vspep --headless [-- URL]` |
| 05 | `05_lan_multiplayer` | TCP LAN host and client using `openlan`/`joinlan`/`lansend`/`lanrecv` | two terminals, see below |
| 06 | `06_voxel_sandbox` | Interactive 2D isometric voxel sandbox: WASD move, Space raise tile, E lower, pseudo-3D cubes, HUD | `vesper run examples/06_voxel_sandbox/project.vspep` |
| 07 | `07_web_browser` | URL bar, `openurl` external browser, `httpget` + `striptags` plain-text page viewer | `vesper run examples/07_web_browser/project.vspep --headless` |
| 08 | `08_firebase_chat` | Discord/WhatsApp-style chat UI, offline demo + optional Firebase REST | `vesper run examples/08_firebase_chat/project.vspep --headless` |

### LAN example

```sh
# terminal 1 (host)
vesper run examples/05_lan_multiplayer/project.vspep --headless -- host

# terminal 2 (client)
vesper run examples/05_lan_multiplayer/project.vspep --headless -- client 127.0.0.1
```

Host prints `HOST_READY`, accepts the player, receives `hello host, this is player 2`, replies
`welcome to the lobby, player 2`, and reports 1 connected client. On a real LAN use the host's IPv4
address printed by `openlan`.

### Notes per example

- **01**: prints `Hello World`, `10`, loop squares, greeting.
- **02**: in headless mode prints every widget and the simulated click event. In normal mode a
  native Windows window opens with working buttons.
- **03**: supply your own `assets/cover.png`, `assets/theme.mp3`, `assets/demo.mp4` to play real
  media on Windows. Headless logs the media calls.
- **04**: creates `vesper_note.txt` in `%TEMP%`/`$TMPDIR`, prints file/crypto/JSON results, deletes
  it. Pass a URL after `--` to test live HTTP and `downloadfile` (not tested against the internet
  here).
- **05**: host waits up to 20 s; client retries connect up to ~6 s. Tested with two processes on
  127.0.0.1.
- **06**: the canvas opens 1280×720. Rendering uses triangles for isometric cubes. In headless
  mode one frame runs and it prints world stats.
- **07**: "Fetch text" loads plain text via `httpget`/`striptags`; "Open in browser" calls
  `openurl`. It is not a full HTML/CSS browser engine.
- **08**: demo mode is offline; live mode uses the Firebase helpers and polling.

---

## 13. Building and packaging apps

```sh
vesper compile path/to/entry.vsp
# or
vesper compile path/to/project.vspep --name "My App" --package com.example.myapp --out dist/myapp
```

Outputs in one folder (`dist/<slug>` by default):

| File | What it is |
|---|---|
| `<slug>.apk` | Signed Android APK (WebView preview shell) |
| `<slug>-setup.exe` | Self-extracting Windows installer with a native x64 executable |
| `<slug>.dmg` | macOS UDIF disk image containing `<App>.app` with a cross-compiled Mach-O x86_64 binary (or a build-on-run launcher if Zig was missing) |
| `<slug>-linux-x86_64.tar.gz` | Linux archive with a statically linked x86_64 executable (or C source + build script fallback) |
| `BUILD-INFO.txt` | Build manifest: name, package, entry, version, file names, notes |

### 13.1 Windows installer

`<slug>-setup.exe` is a self-extracting installer stub with a payload appended. On launch it:

- shows the app name, asks for/presses Enter on the install folder (per-user Programs folder by
  default; `--out` does not affect install path),
- extracts `<slug>.exe`, creates a Desktop shortcut and a Start Menu shortcut,
- optionally adds the install folder to the user PATH (used by the Engine installer),
- offers to launch the app.

Silent mode: `/S /dir=<folder>` (use a folder with no spaces or quote it from cmd). The installer
exit code is 0 on success. It was tested by installing the Hello Vesper sample: the installed exe
printed `Hello World` and `10`.

### 13.2 Android APK (preview shell)

The APK is a real, installable, signed Android package built with the Android SDK tools:

- `aapt2` compiles resources and AndroidManifest (`minSdkVersion 24`, `targetSdkVersion 35`,
  `INTERNET` permission).
- A small Java `MainActivity` hosts a WebView that loads `assets/www/index.html`.
- The HTML page is a styled Vesper preview shell: it shows the app name, package, version, and the
  entry script source, and states that native Vesper AOT for Android is not available in v0.1.
- `d8` builds `classes.dex`; `zipalign` aligns; `apksigner` signs with a generated local debug
  keystore (v1+v2) and verifies the signature.

Verified here with `aapt2 dump badging` (package `com.test.hello`, versions, permissions) and
`apksigner verify` (`Verifies`). **The APK does not run Vesper native code and was not installed on
an Android device/emulator in this release.** If Android SDK/JDK are not available, compile fails
at the APK step unless you pass `--skip-mobile` (which writes `<slug>.apk.skipped`).

### 13.3 Windows app executable

The generated C (app + runtime) is compiled with Clang to a native x64 console executable. It is
self-contained except for standard Windows DLLs. The installer embeds this exe.

### 13.4 Linux tar.gz

When Zig is available, `zig cc -target x86_64-linux-musl` produces a statically linked ELF. The
archive contains `install.sh`, `payload/<slug>`, and `README.txt`. `sh install.sh` copies the
binary to `${XDG_DATA_HOME:-$HOME/.local/share}/vesper/apps/<slug>` and links
`~/.local/bin/<slug>`. If Zig is missing and WSL gcc fails, the archive instead includes the
generated C source and `install.sh` compiles it locally with `gcc` at install time.

The archive from the Hello Vesper test contained a statically linked x86_64 ELF at
`payload/hello-vesper`.

### 13.5 macOS DMG

When Zig is available, `zig cc -target x86_64-macos` produces a Mach-O executable for
`<App>.app/Contents/MacOS/<App>` with `Info.plist`. The `vsp-dmg` helper builds a compressed UDIF
disk image (`koly` trailer, `blkx` resource fork data). Without Zig, the bundle contains a launcher
script that builds the C source with `zig cc` on first run. App icons are generic (no `.icns`).
macOS binaries/DMGs were not launched on real macOS here.

### 13.6 Packaging prerequisites and flags

- Run `vesper doctor` first.
- On a normal repo checkout, `vsp-dmg` is found through `VSP_DMG_TOOL`, next to `vesper`, or under
  `tools/bin/vsp-dmg.exe`.
- `ZIG` is found from `VSP_ZIG`, next to the exe, `tools/zig/zig.exe`, or PATH. Tested with Zig
  0.17.1.
- Flags: `--name`, `--package`, `--out`, `--no-prompt`, `--skip-mobile`, `--release`/`--debug`
  (accepted; packaging always optimizes).
- The source packaged into the APK preview is the entry file's source text.

---

## 14. Vesper Engine installers and repository layout

Installers committed in `installers/`:

| File | Contents |
|---|---|
| `Vesper-Engine-0.1.0-Setup.exe` | Windows installer: `vesper.exe`, `vesper-engine.exe`, `studio/index.html`, `starter/`, `stdlib/`, `examples/`, `GUIDE.md`, `vsp-dmg.exe`; adds install folder to user PATH (new terminals) |
| `vesper-0.1.0-linux-x86_64.tar.gz` | Linux archive with static `vesper`, `vesper-engine`, `vsp-dmg`, `install.sh`, Studio, starter, stdlib, examples, guide |
| `Vesper-Engine-0.1.0.dmg` | macOS disk image with `Vesper Engine.app` (Engine server binary + launcher + Studio + starter + stdlib + examples + guide + `vsp-dmg`) |

The Windows installer is built with `vesper bundle` from a staging folder using the same
self-extracting stub as app installers. The Linux archive uses `tar`; the DMG uses `vsp-dmg`.

### Repository layout

```
compiler/                Rust CLI + compiler (std-only) and embedded C runtime
  src/                   lexer, parser, ast, types, codegen, calls, builtins, native, loader, migrate,
                         packaging, agent, json, main
  runtime/               vesper_runtime.h/.c, vesper_http.c, vesper_ui.c
  assets/                vesper-installer-stub.exe
engine/                  Vesper Engine (written in Vesper)
  src/main.vsp           server, routing, project/file/run/build, startup
  src/ai.vsp             AI proxy (OpenAI + Anthropic)
  src/util.vsp           helpers, JSON field helpers, HTTP parsing
  studio/index.html      Studio UI (single file, no external assets)
  starter/               Starter project (.vspep + src/main.vsp + src/scene.vsp)
  vesper-engine.exe      Built Windows Engine binary
  vesper-engine-linux    Built Linux Engine binary
installer-stub/          Rust self-extracting installer stub source
tools/dmgmaker/          Go DMG helper source (vendored deps)
tools/bin/               Prebuilt vsp-dmg.exe (Windows), vsp-dmg-linux, vsp-dmg-darwin
stdlib/firebase.vsp      Firebase REST helpers
examples/                Eight example projects
installers/              Final installers for Engine / Linux distribution
tests/smoke.vsp          Language smoke test (also kept as a regression sample)
GUIDE.md                 This guide
```

---

## 15. Limits and honest status

Vesper v0.1.0 does **not** deliver some of the earliest aspirational claims. These are known and
intentional to state plainly:

- **Not "faster than Rust".** No benchmark suite or proof is included. Vesper compiles through C
  and Clang; performance depends on the generated C and runtime. No speed comparison is claimed.
- **Not a GTA 5/6, Minecraft, or Roblox-scale engine.** Engine/Studio provides project management,
  a code editor, headless run, installer build, AI assistance, and a 2D canvas API with a
  Studio-only 3D-style preview. There is no 3D renderer, physics engine, asset pipeline, scene
  runtime, or networking stack for large multiplayer games.
- **Not a full web browser.** Example 07 opens URLs in the system browser and shows plain text
  extracted with `striptags`; it is not an HTML/CSS/JS rendering engine.
- **Android is a preview shell.** The APK is real and signed, but it hosts a WebView page describing
  the app; it does not run AOT-compiled Vesper code natively.
- **Linux/macOS UI is a console fallback.** Native windows, buttons, and game canvas are Win32
  only. Console apps, LAN, HTTP server, and Engine Studio work on Linux/macOS binaries.
- **Mac binaries and DMG are unverified on physical Macs.** They are cross-compiled (Mach-O x86_64)
  and packaged on Windows. The Engine app is not code-signed/notarized; Gatekeeper may require
  right-click → Open or manual approval.
- **Linux binaries were tested under WSL (Ubuntu)**: `install.sh`, installed `vesper version`/
  `doctor`, `vesper engine` startup, HTTP health, Studio HTML, and file API all worked. A desktop
  Linux session and compiling new apps on Linux (needs Clang) were not exercised.
- **Firebase is REST polling.** `stdlib/firebase.vsp` provides Auth and Realtime Database REST
  helpers. There are no WebSocket subscriptions, no Firestore SDK, no Cloud Functions, and no
  WebRTC connectors.
- **No WebRTC / realtime P2P connectors** are implemented. LAN multiplayer is raw TCP with no
  encryption or matchmaking.
- **Class/interface/generic depth is bounded.** Common forms are tested (inheritance, interface
  method, generic identity function, generic lists of int/string). This is not a full Rust-level
  type system; e.g. some advanced generic compositions or `match`/`enum`/`try` syntax may not be
  implemented even if tokens exist.
- **Migration mode** for `.rs` handles common starter snippets only.
- **Engine Studio UI is HTML/CSS/JS**, not written in Vesper. The Engine backend, API, AI proxy,
  and project logic are written in Vesper. This split is intentional because browsers render HTML.
- **Studio Scene Preview is a demo**: scene objects in the Scene/Inspector panel are not saved to
  `.vspep` and do not affect the compiled app.
- **AI providers were tested with a local mock server**, not paid OpenAI/Anthropic accounts. Real
  accounts may have model-specific restrictions (e.g. reasoning models rejecting some fields,
  Anthropic proxies rejecting extended thinking).
- **Installer signing**: Windows installers are unsigned (SmartScreen may warn). macOS app is
  unsigned. Android uses a debug keystore, not a release keystore.
- **Zig and language toolchains are not bundled** in the installers except the built Engine
  binaries. Compiling new apps on a user machine requires Clang (plus Zig/JDK/Android SDK for
  cross-OS/APK builds); run `vesper doctor`.
- **`--watch` is not a file watcher**, and Studio Run is headless only.

---

## 16. Troubleshooting

| Problem | Fix |
|---|---|
| `vesper: unknown command` | Run `vesper` to list commands |
| `Clang was not found` | Install LLVM/Clang and ensure `clang` is on PATH, or set `VSP_CC` to `clang.exe` |
| `Zig was not found` during compile | Install Zig 0.17.x, set `VSP_ZIG`, or accept the Linux/macOS fallback scripts |
| Android APK packaging failed | Install JDK + Android SDK build-tools + platform, set `ANDROID_HOME`, or use `--skip-mobile` |
| `DMG helper 'vsp-dmg' was not found` | Set `VSP_DMG_TOOL` to `tools/bin/vsp-dmg.exe` or place `vsp-dmg.exe` next to `vesper.exe` |
| `vesper engine` says `vesper-engine` not found | Install Vesper Engine, or in a checkout keep `engine/vesper-engine.exe`, or set `VSP_ENGINE_EXE` |
| Studio shows "studio/index.html was not found" | Set `VSP_STUDIO` to the path of `studio/index.html` |
| Port 4317 in use | `vesper engine --port 4400` |
| Studio Run says `vesper` not found | Launch Studio via `vesper engine` (sets `VSP_VESPER_EXE`), or place `vesper` on PATH |
| AI returns 401/404 | Check API key, Base URL, model name, and protocol; use Fetch Models / `vesper agent --models` |
| AI returns "No response from ..." | Network/firewall/TLS issue; for local self-signed HTTPS CLI use `VSP_AI_INSECURE=1` |
| OpenAI local server rejects request fields | Use protocol openai and low/medium reasoning; Vesper only sends `reasoning_effort` for OpenAI/GPT-5/o-series |
| Anthropic proxy rejects thinking | Use reasoning low/medium or protocol openai |
| Windows installer shows SmartScreen warning | Installer is unsigned; choose "More info → Run anyway" if you trust the repository build |
| LAN client cannot connect | Use host's LAN IPv4, allow through Windows Firewall (private), same network, port 7911 opened |
| `jsonstr` on missing key | Fixed in v0.1.0 runtime: missing paths now return `""` |
| `if (a) || (b) {` parse error | Remove the outer parentheses around the first comparison: `if a || b {` |
| `cannot assign to 'x' because it is a let/const binding` | Declare mutable variables with `var` |

---

## 17. Build from source

Repository root: `D:\Vesper` (or any clone).

### 17.1 Compiler / CLI (Rust, no crates)

```sh
cd compiler
cargo build --release --target x86_64-pc-windows-gnu
# Binary: compiler/target/x86_64-pc-windows-gnu/release/vesper.exe
```

On Windows GNU target you need a MinGW linker (`x86_64-w64-mingw32-gcc`) and `.cargo/config.toml`
uses `rustflags = ["-C", "target-feature=+crt-static"]` for a self-contained exe. On Linux, build
normally with `cargo build --release` (musl target was built here with `rust-lld` as linker).

### 17.2 Runtime / compiler tests

```sh
./compiler/target/x86_64-pc-windows-gnu/release/vesper.exe run tests/smoke.vsp --headless
```

The runtime C sources are embedded into the compiler with `include_str!`; edit them and rebuild
the compiler.

### 17.3 Installer stub

```sh
cd installer-stub
cargo build --release --target x86_64-pc-windows-gnu
# copy target/.../release/vesper-installer-stub.exe to compiler/assets/vesper-installer-stub.exe
```

The stub accepts `/S`, `/dir=<folder>`, extracts the appended payload, creates Desktop + Start
Menu shortcuts, optionally adds PATH (`addpath` in manifest), and launches the app. The manifest
keys are `name`, `exe`, `shortcut`, `addpath`, `launch`.

### 17.4 DMG helper (Go)

```sh
cd tools/dmgmaker
go build -mod=vendor -o ../bin/vsp-dmg.exe .
GOOS=linux GOARCH=amd64 go build -mod=vendor -o ../bin/vsp-dmg-linux .
GOOS=darwin GOARCH=amd64 go build -mod=vendor -o ../bin/vsp-dmg-darwin .
```

The helper writes UDIF DMGs and forces file modes so `install.sh`/app launchers stay executable.

### 17.5 Build Engine and Studio

```sh
# Windows Engine binary
vesper compile engine/src/main.vsp --name "Vesper Engine" --package com.vesper.engine --out engine/build --no-prompt

# Or recompile with the CLI run path; the Windows build is at engine/vesper-engine.exe
# Studio is engine/studio/index.html (edit directly; refresh the browser)
```

To test Engine from source without installing:

```sh
vesper engine engine/starter/project.vspep --no-open --port 4317
```

### 17.6 Rebuild installers

```sh
# Stage folders + guide, then:
vesper bundle --stage <stage-win> --name "Vesper Engine" --exe vesper-engine.exe --out installers --addpath
# Linux: tar -czf installers/vesper-0.1.0-linux-x86_64.tar.gz vesper-0.1.0-linux
# macOS: vsp-dmg -name "Vesper Engine" -out installers/Vesper-Engine-0.1.0.dmg -source "<stage-mac>/Vesper Engine.app"
```

### 17.7 License

MIT — see `LICENSE`.
