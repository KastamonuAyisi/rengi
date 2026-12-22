# rengi
[![Sponsor](https://img.shields.io/badge/Sponsor-KastamonuAyisi-ff69b4?logo=github&style=flat-square)](https://github.com/sponsors/KastamonuAyisi) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

`rengi` is a tiny, fully offline command line tool that converts between colour
codes (HEX ⇄ RGB ⇄ HSL) and renders a true-colour square preview of the result
right inside your terminal.

- **Zero dependencies** — only the Rust standard library (`std`).
- **Fully local** — no network requests, no telemetry, no file system writes, no
  shelling out, no API keys.
- **Single binary** — builds in a couple of seconds and installs anywhere.

## What it does

Given a colour in any common notation, `rengi` prints the same colour in the
other notations, plus a small ANSI preview block so you can eyeball it:

```
$ rengi '#cba6f7'
  HEX  #cba6f7
  RGB  rgb(203, 166, 247)
  HSL  hsl(267, 84%, 81%)

  Preview:
  <a 20x10 coloured square>
```

Supported input formats:

| Format | Examples |
| ------ | -------- |
| HEX    | `#cba6f7`, `cba6f7`, `#cf6`, `#cf6f` (alpha is ignored) |
| RGB    | `rgb(203,166,247)`, `rgb(203 166 247)`, `rgba(203,166,247,0.8)`, `rgb(80%, 65%, 97%)` |
| HSL    | `hsl(267,84%,81%)`, `hsl(267deg 84% 81%)`, `hsla(267,84%,81%,0.8)` |
| Names  | `red`, `orange`, `teal`, `skyblue`, … (common CSS colour names) |

## Installation

### From source with Cargo (recommended)

```sh
git clone https://github.com/<your-user>/rengi.git
cd rengi
cargo install --path .
```

`cargo install --path .` puts the `rengi` binary in `~/.cargo/bin`.

### Or just build it in place

```sh
cargo build --release
./target/release/rengi '#cba6f7'
```

No external crates are downloaded, so the build works offline as well.

## Usage

```sh
# HEX -> RGB / HSL
rengi '#cba6f7'

# RGB input, spaces optional
rengi 'rgb(203,166,247)'

# HSL input
rengi 'hsl(267,84%,81%)'

# A random colour
rengi --random

# Machine readable output for scripts and pipelines
rengi '#cba6f7' --json
# {"hex":"#cba6f7","rgb":[203,166,247],"hsl":{"h":267.41,"s":83.51,"l":80.98}}

# No ANSI escapes (also respected via the NO_COLOR environment variable)
rengi '#cba6f7' --no-color
```

### Options

| Flag | Description |
| ---- | ----------- |
| `-r`, `--random` | Pick a random colour and convert it |
| `--json` | Print a single-line JSON object instead of the pretty report |
| `--no-color`, `--plain` | Disable ANSI colour and the preview square |
| `-h`, `--help` | Show help |
| `-V`, `--version` | Show version |

Colour output is also disabled automatically when stdout is not a terminal or
when `TERM=dumb`.

### Exit codes

| Code | Meaning |
| ---- | ------- |
| `0` | Success |
| `2` | Invalid colour string or bad command line option |

## Development

```sh
cargo test            # unit tests (parsing, conversion, round-trips, CLI args)
cargo build --release # optimised binary at target/release/rengi
```

## License

MIT — see [LICENSE](LICENSE).

`rengi` is free and open source software, free to use for anything, personal or
commercial, with no strings attached. If it saves you a few seconds now and
then, a voluntary donation through
[GitHub Sponsors](https://github.com/sponsors) is very welcome — but never
required. Enjoy!