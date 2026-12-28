# Lumen

A native Pomodoro timer for Windows, written in Rust. Name your task, track focus time for the day, and keep the timer above your work or tucked away in the system tray.

[**Download for Windows x64**](https://github.com/averagegoober/lumen-pomodoro/releases/latest)

<p align="center">
  <img src="lite.png" width="300" alt="Lumen Lite with a 25-minute focus timer">
  <img src="settings.png" width="300" alt="Timer settings and accent color presets">
</p>

## Choose an edition

| Download | Best for | Rendering |
| --- | --- | --- |
| [LumenLite.exe](https://github.com/averagegoober/lumen-pomodoro/releases/latest/download/LumenLite.exe) | Low memory use | Cached glass background and a transparent Windows bitmap |
| [Lumen.exe](https://github.com/averagegoober/lumen-pomodoro/releases/latest/download/Lumen.exe) | Live glass effects | wgpu, DirectX 12, WGSL refraction and Windows acrylic where supported |

Download one executable and run it directly. No installer or Rust toolchain is required. Both editions share settings and progress, so close one before opening the other. The Windows builds are unsigned.

## Start a focus session

1. Click **Add a task** and enter what you want to work on.
2. Select **Start**. Use **Pause** and **Resume** to step away. The left arrow resets the current interval. The right control skips to the next phase.
3. At the chime, start your break. The defaults are **25 minutes of focus**, **5 minutes of rest**, and a **15-minute break after four completed focus sessions**.
4. Use the sliders icon to edit the durations, break frequency and color. Click a number to type or drag to adjust. Choose a preset or click the rectangular swatch for a custom color.

Each completed focus interval fills one dot. Skipping a session leaves the dots unchanged. Time already spent focusing still counts toward the daily total, even if you reset or skip. Each phase waits for you to start it. Sleep counts toward the current interval only.

### Window controls

<img src="compact.png" width="204" alt="Compact mode during a short break" align="right">

- Drag the logo area to move the window.
- Use the pin to keep Lumen on top.
- Use the small window icon to toggle compact mode. Expand to edit settings.
- Minimize to the system tray and click the clock icon to restore.
- Close to save progress and quit. The timer reopens paused.

Windows notification and audio preferences affect session alerts. Acrylic also depends on Windows transparency settings.

<br clear="right">

## Local data

Your task text, settings, progress and daily total are stored in plain JSON at `%LOCALAPPDATA%\Lumen\state.json`. Lumen saves changes locally and checkpoints active sessions about every 15 seconds.

## Memory use

| Edition and state | Working set | Private commit |
| --- | ---: | ---: |
| Lite idle | 23.3 MiB | 6.5 MiB |
| Lite running | 23.8 MiB | 6.9 MiB |
| Lite running in tray | 22.1 MiB | 5.2 MiB |
| GPU idle | 172.0 MiB | 176.4 MiB |

These are five-second samples from one Windows laptop. Hardware, display scale and drivers affect results. The GPU build requests the high-performance adapter, which may increase battery usage. Lite releases its frame buffers when hidden in the tray.

## Build from source

On Windows, install stable Rust and the build tools for your Rust target. Run these commands in PowerShell from the repository root.

~~~powershell
# Lite
cargo test --locked --no-default-features
cargo rustc --locked --release --no-default-features -- -C strip=symbols
Copy-Item target/release/lumen.exe LumenLite.exe

# GPU
cargo test --locked
cargo rustc --locked --release -- -C strip=symbols
Copy-Item target/release/lumen.exe Lumen.exe
~~~

### Windows checks

Run these separately with PowerShell 7. The Lite smoke test uses an isolated profile and triggers one Windows notification and sound. Keep the pointer clear of the test window.

~~~powershell
pwsh -File ./smoke.ps1 -Lite
pwsh -File ./smoke.ps1 -Lite -Benchmark
pwsh -File ./measure.ps1 GPU release
~~~

The timer tests cover irregular updates, pause and resume, skipped sessions, custom break cycles and simulated suspend.
