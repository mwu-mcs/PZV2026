---
title: "BE-Strom"
subtitle: "Vom Modbus-Zähler zum Dashboard"
date: "2026"
lang: de-CH
title-slide-attributes:
  data-background-color: "#00978F"
---

# Überblick {data-background-color="#006E68"}

## Was wir gebaut haben

Ein Zähler am Feldbus → Live-Dashboards auf dem Desktop.

```
 ┌──────────────┐ Modbus TCP ┌──────────────┐   MQTT   ┌─────────────┐
 │ UR20-3EM     │◄──────────►│ Modbus→MQTT  │─────────►│ MQTT-Broker │
 │ Energiezähler│   alle 3 s │ Bridge (Rust)│   JSON   │             │
 └──────────────┘            └──────────────┘          └──────┬──────┘
                                                  subscribe   │
                          ┌───────────────────────────────────┤
                          ▼                                   ▼
                ┌───────────────────┐               ┌───────────────────┐
                │ egui-Dashboard    │               │ Qt-Dashboard (C++)│
                │ (Rust)            │               │ + C++-Bridge      │
                └─────────┬─────────┘               └─────────┬─────────┘
                          └────── be-strom-mqtt-sub (Rust) ───┘
```

## Die Bausteine

| Crate / Ordner              | Aufgabe                                          |
|-----------------------------|--------------------------------------------------|
| `be-strom-modbus-mqtt-pub`  | Liest den Zähler, publiziert JSON über MQTT      |
| `be-strom-mqtt-sub`         | Wiederverwendbare Rust-Subscriber-Bibliothek     |
| `be-strom-mqtt-sub-cpp`     | C++-Bindings für den Subscriber (cxx)            |
| `be-strom-dashboard`        | Dashboard in Rust / egui                         |
| `be-strom-dashboard-qt`     | Dashboard in C++ / Qt 6 Widgets                  |

`just pub` · `just dashboard` · `just dashboard-qt`

# Modbus {data-background-color="#006E68"}

## Was ist Modbus?

- Industrieprotokoll aus dem Jahr **1979** (Modicon-SPS)
- Bis heute die *Lingua franca* von Zählern, Antrieben, SPS und I/O-Modulen
- Offen, einfach, lizenzfrei
- Varianten: **Modbus RTU** (seriell, RS-485) und **Modbus TCP** (Ethernet, Port 502)

::: notes
Alt, aber überall: Fast jedes Industriegerät spricht Modbus.
:::

## Wie Modbus funktioniert

- **Client / Server** (früher Master / Slave): Der Client fragt, der Server antwortet
- Kein Push: Der Client muss **pollen**
- Die Daten liegen in vier Tabellen aus 16-Bit-Registern bzw. Bits:

| Tabelle           | Zugriff        | Grösse |
|-------------------|----------------|--------|
| Coils             | lesen/schreiben| 1 Bit  |
| Discrete Inputs   | nur lesen      | 1 Bit  |
| Holding Registers | lesen/schreiben| 16 Bit |
| Input Registers   | nur lesen      | 16 Bit |

## Eine Modbus-Anfrage

«Lies 7 Input-Register ab Adresse 0x0000»:

```
Client ──► Funktion 0x04, Start 0x0000, Anzahl 7
Server ──► 7 × 16-Bit-Rohwerte
```

- Nur Rohzahlen: **keine Einheiten, keine Namen, keine Typen**
- Was ein Register bedeutet und wie es skaliert wird, steht im **Gerätehandbuch**
- Eine Anfrage, eine Antwort: Jeder Leser braucht eine eigene Verbindung

# MQTT {data-background-color="#006E68"}

## Was ist MQTT?

- Schlankes **Publish/Subscribe**-Messaging-Protokoll (1999, IBM)
- OASIS-/ISO-Standard, das De-facto-Protokoll für **IoT**
- Läuft über TCP (Port 1883, mit TLS 8883)
- Kleiner Header, funktioniert auch über langsame oder instabile Verbindungen

## Wie MQTT funktioniert

```
 Publisher ──publish("be-strom/data", payload)──►  Broker
                                                     │
            ┌──────── subscribe("be-strom/data") ────┤
            ▼                                        ▼
       Subscriber A                             Subscriber B
```

- Ein zentraler **Broker** (z. B. Mosquitto) verteilt alle Nachrichten
- Nachrichten gehen an **Topics** (`be-strom/data`, Wildcards `+` / `#`)
- Publisher und Subscriber kennen sich nicht
- Die Nutzlast sind beliebige Bytes; wir verwenden **JSON**

## Genutzte MQTT-Funktionen

- **QoS**-Stufen: 0 = höchstens einmal, 1 = mindestens einmal, 2 = genau einmal
- **Keep-alive**-Pings erkennen tote Verbindungen
- **Clean Session**: Der Subscriber abonniert nach jedem Verbindungsaufbau neu
- Hier nicht genutzt: Retained Messages, Last Will, TLS

## Modbus vs. MQTT

|                 | Modbus                     | MQTT                          |
|-----------------|----------------------------|-------------------------------|
| Muster          | Request / Response         | Publish / Subscribe           |
| Datenfluss      | Client pollt               | Broker pusht                  |
| Daten           | rohe 16-Bit-Register       | beliebige Nutzlast (hier JSON)|
| Empfänger       | jeder pollt das Gerät      | beliebig viele über Broker    |
| Zuhause         | Feldebene                  | IT / Cloud / IoT              |

**→ Eine Bridge verbindet beide Welten.**

# Die Modbus → MQTT Bridge {data-background-color="#006E68"}

## `be-strom-modbus-mqtt-pub`

Ein kleiner asynchroner Rust-Dienst (Tokio, `tokio-modbus`, `rumqttc`).

Alle **3 Sekunden**:

1. Verbindung zum Zähler unter `10.234.1.82:502` (Modbus TCP)
2. **Geräte-ID** lesen: 7 Input-Register ab `0x1000` (ASCII)
3. **Messwerte** lesen: 7 Input-Register ab `0x0000`
4. Verbindung trennen
5. In physikalische Einheiten umrechnen und als JSON auf `be-strom/data` publizieren (QoS 1)

## Registerbelegung und Skalierung

| Register   | Feld          | Formel               | Einheit |
|------------|---------------|----------------------|---------|
| `0x0000`   | Spannung      | `raw / 92.16`        | V       |
| `0x0001–3` | Strom 1–3     | `raw / 27648 × 100`  | A       |
| `0x0004–6` | Leistung 1–3  | `raw / 92.16 × 100`  | W       |

- `27648` = Vollausschlag des 1-A-Strombereichs
- `× 100` = Übersetzungsverhältnis des eingebauten Stromwandlers

## Die Nutzlast

```json
{
  "device":    "UR20-3EM...",
  "voltage":   {"value": 230.123, "unit": "V"},
  "current_1": {"value":   1.234, "unit": "A"},
  "current_2": {"value":   1.234, "unit": "A"},
  "current_3": {"value":   1.234, "unit": "A"},
  "power_1":   {"value": 284.000, "unit": "W"},
  "power_2":   {"value": 284.000, "unit": "W"},
  "power_3":   {"value": 284.000, "unit": "W"}
}
```

Selbstbeschreibend: Namen und Einheiten reisen mit den Werten.

## Robustheit

- Ein fehlgeschlagenes Lesen oder Publizieren wird **geloggt**, der nächste Takt versucht es erneut
- Der MQTT-Client **verbindet sich selbstständig neu**
- Die MQTT-Event-Loop läuft in einem eigenen Task, Publizieren blockiert das Pollen nie
- Broker über `MQTT_HOST` / `MQTT_PORT` konfigurierbar

# Die MQTT-Subscriber-Bibliothek {data-background-color="#006E68"}

## `be-strom-mqtt-sub`

Eine wiederverwendbare Rust-Bibliothek: **«Gib mir die Zählerdaten, MQTT interessiert mich nicht.»**

- Verbindet sich mit dem Broker und abonniert `be-strom/data`
- Dekodiert das JSON in eine typisierte `DeviceData`-Struktur
- Meldet alles als **Events** an einen Callback
- Wird von beiden Dashboards genutzt

## Events

| Event          | Bedeutung                                        |
|----------------|--------------------------------------------------|
| `Connected`    | Mit dem Broker verbunden, Abonnement gesendet    |
| `Data`         | Nachricht empfangen und dekodiert                |
| `Disconnected` | Verbindung verloren, neuer Versuch folgt         |
| `Error`        | Nicht fataler Fehler, z. B. ungültiges JSON      |

## Verhalten

- Läuft in einem **eigenen Hintergrund-Thread** mit eigener kleiner Async-Runtime
  → Aufrufer brauchen weder Async-Code noch Tokio
- **Verbindet sich automatisch neu** nach einer konfigurierbaren Wartezeit
- Konfigurierbar: Host, Port, Topic, Client-ID, Keep-alive, Wartezeit
  (mit sinnvollen Standardwerten)
- Liefert ein **Handle**: Stoppen oder Freigeben beendet den Thread sauber,
  auch mitten in der Wartezeit vor einem Neuverbinden
- Mit Tests abgedeckt (Verbindungsabbruch + promptes Stoppen, JSON-Roundtrip)

# Die C++-Bridge {data-background-color="#006E68"}

## `be-strom-mqtt-sub-cpp`

Macht den Rust-Subscriber aus **C++** nutzbar (hier: im Qt-Dashboard).

- Gebaut mit [**cxx**](https://cxx.rs): sichere, typisierte Interop zwischen Rust und C++
- Stellt im Namespace `bestrom` bereit:
  - Strukturen `Config`, `DeviceData`, `Qty`
  - `default_config()`, `subscribe(config, handler)`
  - `Subscriber` mit `stop()`
- C++ leitet von `bestrom::EventHandler` ab, um Events zu empfangen

## Wie sie generiert wird

```
           src/bridge.rs  (#[cxx::bridge]-Deklaration)
                 │
       build.rs → cxx-build
                 │
   ┌─────────────┼──────────────────────────────┐
   ▼             ▼                              ▼
bridge.rs.h   rust/cxx.h                 statische Bibliothek
(C++-Typen,   (rust::String,             .a / .lib
 Funktionen)   rust::Box, …)             (Rust-Code + Glue)
```

- Die Schnittstelle wird **einmal** in Rust deklariert; cxx generiert beide Seiten
- Einziges handgeschriebenes C++: das Callback-Interface `event_handler.h`
- Rust-Fehler werden zu C++-Exceptions (`rust::Error`)
- CMake ruft `cargo` mit **demselben C++-Compiler** wie Qt auf (libc++ / llvm-mingw)

## Warum ein separates Crate?

- **Der Kern bleibt reines Rust**: kein C++-Compiler, kein `cxx`, kein FFI in
  `be-strom-mqtt-sub` → egui-Dashboard und Tests bauen mit einfachem `cargo`
- **Idiomatische APIs auf beiden Seiten**: Rust behält `enum Event`, `Duration`,
  Closures; C++ bekommt einfache Strukturen, Sekunden und eine virtuelle Handler-Klasse
- **Build-Themen sind isoliert**: `staticlib`, Rust-Target und passende
  C++-Toolchain betreffen nur C++-Nutzer
- **Klare Abhängigkeitsrichtung**: `cpp → core`, nie umgekehrt
- Der Preis: Typen sind gespiegelt, kleine `From`-Konvertierungen in einer Datei

# Die Dashboards {data-background-color="#006E68"}

## Zwei Dashboards, ein Look

Beide zeigen dieselben Daten mit demselben Layout und derselben Farbpalette:

- Kopfzeile: Geräte-ID, Zeit seit dem letzten Update, Verbindungsstatus
- Spannung
- Drei **Phasenkarten**: Strom und Leistung mit Lastbalken
  (grün < 50 %, gelb < 80 %, rot)
- **Gesamtleistung** und **Lastverteilung** zwischen den Phasen
- Warte-/Fehlerseite, solange noch keine Daten angekommen sind

## `be-strom-dashboard` (Rust / egui)

- Immediate-Mode-GUI mit **egui / eframe**
- Nutzt `be-strom-mqtt-sub` direkt
- Der Callback schreibt in einen gemeinsamen Zustand (`Arc<Mutex<…>>`),
  die UI liest ihn und zeichnet alle 500 ms neu
- ~400 Zeilen, ein einziges Binary, `cargo run`

## `be-strom-dashboard-qt` (C++ / Qt 6)

- Klassische **Qt-Widgets**-Anwendung
- Nutzt den Subscriber über die **C++-Bridge**
- `MqttClient` (ein `QObject`) wandelt Handler-Callbacks aus dem Rust-Thread
  in **Queued Qt-Signale** um → sichere Verarbeitung im GUI-Thread
- CMake baut das Rust-Crate mit cargo und linkt es statisch
- `windeployqt` macht die exe eigenständig lauffähig

## Ein Kern, zwei Welten

```
       be-strom-mqtt-sub  (MQTT, JSON, Reconnect, Threading)
            │                              │
            │                     be-strom-mqtt-sub-cpp (cxx)
            │                              │
   be-strom-dashboard (egui)     be-strom-dashboard-qt (Qt)
```

- MQTT-Logik **einmal** geschrieben und getestet
- Jede UI nutzt das Toolkit, das zu ihr passt

# Fazit {data-background-color="#006E68"}

## Kernaussagen

- **Modbus** holt die Daten aus dem Gerät, **MQTT** verteilt sie
- Eine kleine Bridge macht aus Rohregistern selbstbeschreibendes JSON
- Eine wiederverwendbare Subscriber-Bibliothek verbirgt MQTT vor den UIs
- **cxx** bringt denselben Rust-Code sicher nach C++ / Qt
- Zwei Dashboards bestätigen das Design: ein Kern, beliebige Frontends

## Fragen? {data-background-color="#00978F"}

```sh
just pub            # Modbus → MQTT Bridge
just dashboard      # egui-Dashboard
just dashboard-qt   # Qt-Dashboard
```
