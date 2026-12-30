# be-strom-dashboard-qt

Qt 6 Widgets version of `be-strom-dashboard`. MQTT is handled by the Rust
crate [`be-strom-mqtt-sub-cpp`](../be-strom-mqtt-sub-cpp), which CMake builds
with cargo and links statically.

## Prerequisites

- Qt 6.11.2 **llvm-mingw** kit (`C:\Qt6\6.11.2\llvm-mingw_64`), plus the
  `llvm-mingw1706_64` toolchain, CMake and Ninja from `C:\Qt6\Tools`
- Rust with the matching target: `rustup target add x86_64-pc-windows-gnullvm`

The Rust library and its cxx glue must use the same C++ standard library as
Qt (libc++ for llvm-mingw), so CMake points cargo at `CMAKE_CXX_COMPILER` and
picks the Rust target from the toolchain (gnullvm for llvm-mingw, msvc for
MSVC).

## Build & run

```sh
cmake --preset qt-llvm-mingw
cmake --build --preset qt-llvm-mingw
build/qt-llvm-mingw/be-strom-dashboard-qt.exe
```

Or open the folder in Qt Creator and select the `qt-llvm-mingw` preset.
After linking, `windeployqt` copies the Qt and libc++ DLLs next to the exe
(disable with `-DDEPLOY_QT=OFF`).

Configuration uses the same environment variables as the egui dashboard:
`MQTT_HOST` (default `localhost`), `MQTT_PORT` (`1883`) and `MQTT_TOPIC`
(`be-strom/data`).

## Layout

- `src/mqtt_client.*`: a `QObject` that wraps `bestrom::subscribe()` and
  turns handler callbacks (on the Rust thread) into queued Qt signals
- `src/dashboard_window.*`: the UI (header, voltage, three phase cards,
  total power, load balance, plus a waiting/error page)
