# WiSUN Smart Meter (Rust)

This service reads instant power and cumulative energy from a Wi-SUN smart meter and writes the data to InfluxDB (or a local file backend).

## Requirements

- Linux (Raspberry Pi expected)
- [mise](https://mise.jdx.dev/) for toolchain management
- Wi-SUN USB dongle: [RL7023 Stick-D/IPS](https://www.tessera.co.jp/product/rfmodul/rl7023stick-d_ips.html)
- InfluxDB 2.x (when using `STORAGE_BACKEND=influxdb`)

## Setup (with mise)

1. Install the Rust toolchain defined in `.mise.toml`.
2. Create `.env`.
3. Build and run, or register as a systemd service.

```sh
mise install
```

## Environment Variables (`.env`)

Example:

```env
# Wi-SUN (required)
SENSOR_ID=smartmeter-home-01
SERIAL_PORT=/dev/ttyUSB0
SERIAL_BAUDRATE=115200
RBID=xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
RBPWD=xxxxxxxxxxxx
INTERVAL=5

# Storage backend: influxdb | file
STORAGE_BACKEND=influxdb

# InfluxDB (required when STORAGE_BACKEND=influxdb)
INFLUXDB_URL=http://127.0.0.1:8086
INFLUXDB_ORG=your-org
INFLUXDB_BUCKET=wisun
INFLUXDB_TOKEN=your-token

# File backend (optional, used when STORAGE_BACKEND=file)
FILE_OUTPUT_PATH=log/wisun-measurements.jsonl

# Retry / reconnect tuning (optional)
RETRY_MAX=5
RETRY_BACKOFF_MS=500
RECONNECT_MAX=10
RECONNECT_BACKOFF_MS=1000
MAX_SEND_FAILURES=360
BOOTSTRAP_TIMEOUT_SEC=120
JOIN_TIMEOUT_SEC=60

# Logging (optional)
LOG_DIR=log
LOG_FILE_NAME=wisun-meter.log
RUST_LOG=info
```

## Run

```sh
mise exec -- cargo run --release
```

## Test

```sh
mise exec -- cargo test
```

## Build Release Binary

```sh
mise exec -- cargo build --release
```

## Build with cargo-make

Install cargo-make and run predefined tasks:

```sh
cargo install cargo-make
cargo make build
```

Raspberry Pi (32-bit armhf) cross-build with zigbuild:

```sh
cargo install cargo-zigbuild
cargo make build-rsp
```

`build` and `build-rsp` run `cargo fmt --all` before build.

## Build by Target (macOS vs Raspberry Pi)

Use one of the following patterns depending on where the binary will run.

1. Build for your current machine (host target):

```sh
mise exec -- cargo build --release
```

2. Build for Raspberry Pi OS 64-bit:

```sh
mise exec -- cargo build --release --target aarch64-unknown-linux-gnu
```

3. Build for Raspberry Pi OS 32-bit:

```sh
mise exec -- cargo build --release --target armv7-unknown-linux-gnueabihf
```

4. Build for macOS Apple Silicon:

```sh
mise exec -- cargo build --release --target aarch64-apple-darwin
```

Output paths:

- Host build: `target/release/WiSUN-SmartMeter`
- Cross-target build: `target/<target-triple>/release/WiSUN-SmartMeter`

Note:

- If you build directly on Raspberry Pi, host build is usually enough.
- If you cross-compile on macOS for Linux targets, you may need an additional linker/sysroot setup.

## systemd Example (Raspberry Pi)

This repository includes:

- `service.sh` (starts `target/release/WiSUN-SmartMeter`)
- `wisun-meter.service` (systemd unit)

Place files under `/home/pi/WiSUN-SmartMeter`, then:

```sh
mise exec -- cargo build --release
sudo cp wisun-meter.service /etc/systemd/system/wisun-meter.service
sudo systemctl daemon-reload
sudo systemctl enable wisun-meter.service
sudo systemctl restart wisun-meter.service
sudo systemctl status wisun-meter.service
```
