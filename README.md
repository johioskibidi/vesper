# Vesper

Vesper is a zero-interpreter, ahead-of-time native programming language and toolchain with an
ultra-simple entry syntax, a full language core, a native C runtime, Vesper Engine + Studio, the
Vesper AI Agent, a standard library, examples, and one-folder packaging for Android, Windows,
macOS, and Linux.

> **v0.1.0 status:** real compiler, runtime, CLI, Engine server (written in Vesper), Studio UI, AI
> agent, and installers — with clearly documented preview pieces and limits. Read
> [GUIDE.md](GUIDE.md#15-limits-and-honest-status) before relying on it for production or
> large-scale game projects.

## Quick look

```vesper
"Hello World"
1 + 2 * 5 - 1

ui = enabled
fullscreentoggle(f11) = true
game = enable

fn on_hello() { print("Hello from Vesper!") }
window("Starter", 900, 600)
button("Run", 24, 24, 160, 40, on_hello, "#2563eb", "#ffffff")
```

```sh
vesper run examples/01_hello_math/project.vspep
vesper compile examples/02_roblox_gui/project.vspep
vesper engine
vesper agent --setup
vesper doctor
```

`vesper` with no arguments lists every command and option.

## Installers (in `installers/`)

| File | Platform |
|---|---|
| `Vesper-Engine-0.1.0-Setup.exe` | Windows x64 — installs `vesper`, `vesper-engine`, Studio, starter project, stdlib, examples, guide |
| `vesper-0.1.0-linux-x86_64.tar.gz` | Linux x86_64 — static `vesper` + `vesper-engine`, `install.sh`, Studio, starter, stdlib, examples, guide |
| `Vesper-Engine-0.1.0.dmg` | macOS x86_64 — `Vesper Engine.app` (cross-compiled engine + Studio assets + guide) |

All source and installers live in this repository; no GitHub Releases are required.

## What is included

- **Compiler / CLI** (`compiler/`): Rust, zero external crates. Lexer → parser → type checker →
  C code generator → Clang native executable. No interpreter.
- **Runtime** (`compiler/runtime/`): strings, files, HTTP client/server, JSON, crypto, threads,
  Win32 UI and 2D game canvas, LAN multiplayer, console/media fallbacks.
- **Language**: `let`/`var`/`const`, functions, defaults, generics, structs, classes, inheritance,
  interfaces, `List<T>`, arrays, string templates, `async`/`await`, `spawn`, mutexes, unsafe
  pointers, imports, `.vspep` projects, `.rs` migration mode.
- **Vesper Engine** (`engine/src/*.vsp`): project/file/run/build HTTP server and AI proxy written in
  Vesper; compiled to native Windows and Linux binaries.
- **Studio** (`engine/studio/index.html`): single-file dark IDE with Explorer, editor tabs,
  interactive Scene Preview (Studio demo canvas), Scene/Inspector, Terminal, Run/Build and the AI
  panel (Base URL, optional API Key, Protocol, Fetch Models, Model, Reasoning Low/Medium/High/Deep,
  file/image attachments, active-file context, chat).
- **Vesper AI Agent** (`vesper agent`): OpenAI- and Anthropic-compatible, Fetch Models, reasoning
  levels, file/image attachments, setup/config, interactive chat commands.
- **Standard library**: `stdlib/firebase.vsp` (Auth + Realtime Database REST helpers) plus the
  built-in function set.
- **Examples** (`examples/`): Hello/Math, Roblox-style GUI, Media Player, Files & Network, LAN
  Multiplayer, Voxel Sandbox (2D isometric canvas), Simple Web Browser, Firebase Chat.
- **Full guide**: [GUIDE.md](GUIDE.md).

## Requirements to compile new apps

Running compiled apps and Engine needs nothing extra. Compiling needs `clang`; cross-OS builds use
`zig`; APK packaging uses JDK + Android SDK (`--skip-mobile` skips it); the AI agent uses `curl`.
`vesper doctor` checks everything.

## Repository layout

```
compiler/          Rust toolchain source, C runtime, installer stub asset
engine/            Vesper Engine source, Studio HTML, starter project, built Engine binaries
installer-stub/    Self-extracting Windows installer stub (Rust)
tools/dmgmaker/    Go DMG helper source + prebuilt helpers in tools/bin
stdlib/            firebase.vsp
examples/          01..08 example projects
installers/        Engine / Linux distribution installers
tests/             smoke.vsp language regression sample
GUIDE.md           complete guide
```

## License

MIT — see [LICENSE](LICENSE).
