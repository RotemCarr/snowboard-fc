# Snowboard

Snowboard is a custom RP2350A flight controller, built to replace the flight controller in a SpeedyBee F405 V4 stack and drive its 4-in-1 ESC. This repository holds everything for it: the KiCad hardware project, the Zephyr board definition, and the firmware.

| | |
| --- | --- |
| Hardware | Rev 3, ordered from JLCPCB (fabrication and full assembly) |
| Firmware | Snowboard Rev 3 board definition (see below) |
| Zephyr | v4.4.2 |
| Hardware spec | [RFC 0001 / SNB-HW-001](docs/rfcs/0001-flight-controller-hardware.md) |
| Firmware architecture | [RFC 0002](docs/rfcs/0002-firmware-architecture.md) |

## Repository layout

```
snowboard-fc/
├── west.yml                # west manifest: pins Zephyr and its modules
├── zephyr/module.yml       # registers this repo as a Zephyr module
├── boards/snowboard/       # Zephyr board definition (snowboard/rp2350a/m33)
├── app/                    # firmware application (becomes apps/fc, RFC 0002 §2.2)
├── hardware/               # KiCad project, fab outputs, pin map, schematic PDF
└── docs/rfcs/              # design records
```

RFC 0002 adds `apps/bringup/` (self-test firmware), `drivers/` (DShot, CRSF), `dts/bindings/` and `lib/fc/` (flight logic) as they are written.

## Getting started

### Prerequisites

- [Zephyr's host dependencies](https://docs.zephyrproject.org/latest/develop/getting_started/index.html) and the Zephyr SDK
- `west` (`pip install west`)
- [`rustup`](https://rustup.rs), for the [Rust flight logic](#rust-flight-logic) that `apps/fc` uses

### Set up a workspace

This repository is the manifest of a west workspace. Zephyr and its modules are fetched next to it and are not part of the repository.

```sh
west init -m https://github.com/RotemCarr/snowboard-fc.git snowboard-workspace
cd snowboard-workspace
west update
pip install -r zephyr/scripts/requirements.txt
west zephyr-export
```

The result:

```
snowboard-workspace/
├── snowboard-fc/     # this repository
├── zephyr/
├── modules/
└── build/
```

### Build

From the workspace root:

```sh
west build -b snowboard/rp2350a/m33 snowboard-fc/apps/fc
```

### Rust flight logic

`fc/arming.h` and `fc/axis_stats.h` have two implementations: C in `lib/fc/src/` and Rust in `lib/fc/rust/`. `CONFIG_FC_RUST=y` selects Rust; `apps/fc` sets it in `prj.conf`. The pure logic is in `src/` and its C interface in `src/ffi/`; the Zephyr build runs cargo, generates the C headers from the Rust code with cbindgen, and links the library. Callers do not change. To build with the C versions instead:

```sh
west build -b snowboard/rp2350a/m33_0 snowboard-fc/apps/fc -- -DCONFIG_FC_RUST=n
```

`lib/fc/rust/rust-toolchain.toml` pins the Rust version, and rustup installs it on first use. A behaviour change must be made in both implementations; each suite in `tests/lib/fc` that covers such a module runs against both. `cargo test` in `lib/fc/rust` runs the Rust unit tests on the host.

### Flash

Hold BOOTSEL while connecting USB, so the RP2350 mounts as a drive, then:

```sh
west flash -r uf2
```

With a Raspberry Pi Debug Probe on the SWD connector (J4), use `west flash -r probe-rs` or `west flash -r openocd`; `west debug` works the same way.

The board definition in `boards/snowboard/` describes Snowboard Rev 3 itself, following `hardware/docs/pinmap.md`: the ICM-42688 IMU on SPI0, the CRSF receiver on UART0 (J3), the battery, current and RSSI ADC channels, the status LED, buzzer and RGB LED, and the aux UART (PIO2) and I2C pads. The console is on USB (CDC ACM). DShot, the CRSF receiver node and flash partitions are still TODO in `snowboard.dtsi`; they are added with their drivers.

## Testing

Unit tests live in `tests/` and run on Zephyr's `native_sim` board, built with the host GCC, so no Zephyr SDK or hardware is needed. The `Dockerfile` provides the environment for this.

### Build the image

From the workspace root:

```sh
docker build -t snowboard-sim \
  --build-arg ZEPHYR_REF=v4.5.0 \
  --build-arg UID=$(id -u) --build-arg GID=$(id -g) \
  snowboard-fc
```

`ZEPHYR_REF` selects which Zephyr revision's Python requirements are installed and should match the revision in `west.yml`. `UID` and `GID` make files written to the mounted workspace belong to you.

### Run the tests

Start a container from the workspace root, which is mounted at `/workspace`. The named `snowboard-ccache` volume keeps the compiler cache between runs:

```sh
docker run --rm -it \
  -v "$PWD":/workspace \
  -v snowboard-ccache:/home/dev/.ccache \
  snowboard-sim
```

Inside the container, run every test suite with Twister:

```sh
west twister -T snowboard-fc/tests -p native_sim/native/64 --inline-logs
```

Twister finds each suite by its `testcase.yaml`, builds it, runs it and reports the results. To run one scenario, select it by the name in its `testcase.yaml`:

```sh
west twister -T snowboard-fc/tests -p native_sim/native/64 -s lib.fc.arming
```

Results are written to `twister-out/` in the workspace root; earlier runs are kept as `twister-out.1`, `twister-out.2` and so on. `twister-out/twister.json` holds the full report, and each suite's build directory, including its `handler.log`, is under `twister-out/`.

To browse the results, run `tools/twister-dashboard/serve.sh` on the host from the workspace root. It opens a local dashboard of every `twister-out*` run.

## Hardware

Open `hardware/snowboard_fc.kicad_pro` in KiCad 7 or newer. `hardware/README.md` covers the board, its RP2350 core (copied from Raspberry Pi's Minimal design), ordering, and planned changes for the next revision.

| File | Content |
| --- | --- |
| `hardware/docs/schematic-rev3.pdf` | All schematic sheets |
| `hardware/docs/pinmap.md` | RP2350A pin map, generated from the schematic |
| `hardware/fab/rev3/` | Files exactly as ordered from JLCPCB |

## Conventions

- **Pin changes** update the schematic, `EXPECTED` in `hardware/tools/gen_pinmap.py`, the board devicetree and SNB-HW-001 section 7 in one commit. Regenerate the pin map with `python3 tools/gen_pinmap.py` from `hardware/`; it fails if the schematic and the expected assignments disagree.
- **Design decisions** go into a new RFC in `docs/rfcs/`, numbered sequentially. Accepted RFCs are not rewritten; a later RFC supersedes them.
- **Tags** are prefixed by kind: `hw-rev3` for a hardware revision as ordered, `fw-v0.1.0` for a firmware release.
- **Zephyr is never modified in place.** Patches go to a fork referenced from `west.yml`, or into this repository as patch files applied with `west patch`.
- **Flight safety:** firmware never writes flash while armed, and test-only capabilities (such as spinning motors from the shell) exist only in the bring-up app.

## Licence

The RP2350 core block in the hardware design is derived from Raspberry Pi's RP2350A Minimal design under the MIT licence; see `hardware/LICENSE-RaspberryPi-RP2350-Minimal.txt`. No licence has been chosen yet for the rest of this repository.
