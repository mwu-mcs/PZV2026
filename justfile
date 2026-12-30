# BE-Strom: Modbus → MQTT publisher and two dashboards (egui / Qt).
#
#   just pub                  # start the publisher
#   just dashboard            # egui dashboard
#   just dashboard-qt         # Qt dashboard
#   just mqtt_host=10.0.0.5 dashboard

set windows-shell := ["pwsh.exe", "-NoLogo", "-NoProfile", "-Command"]

# MQTT broker, shared by all recipes (override: just mqtt_host=... <recipe>)
mqtt_host := env("MQTT_HOST", "10.234.1.100")
mqtt_port := env("MQTT_PORT", "1883")

export MQTT_HOST := mqtt_host
export MQTT_PORT := mqtt_port

qt_preset := "qt-llvm-mingw"
qt_dir := "be-strom-dashboard-qt"

# List recipes
default:
    @just --list

# Run the Modbus → MQTT publisher (be-strom-modbus-mqtt-pub)
pub:
    cargo run --release --manifest-path be-strom-modbus-mqtt-pub/Cargo.toml

# Run the egui dashboard (be-strom-dashboard)
dashboard:
    cargo run --release --manifest-path be-strom-dashboard/Cargo.toml

# Configure and build the Qt dashboard
build-qt:
    cd {{ qt_dir }} && cmake --preset {{ qt_preset }} && cmake --build --preset {{ qt_preset }}

# Build and run the Qt dashboard (be-strom-dashboard-qt)
dashboard-qt: build-qt
    & "{{ qt_dir }}/build/{{ qt_preset }}/be-strom-dashboard-qt.exe"

# Build the reveal.js presentation (presentation/slides.html)
slides:
    cd presentation && pandoc slides.md -t revealjs -s --slide-level=2 -c style.css -B footer.html -V theme=white -V slideNumber="'c/t'" -V transition=slide -o slides.html
