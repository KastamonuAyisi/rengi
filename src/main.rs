//! rengi — a tiny, offline HEX / RGB / HSL colour converter with a terminal preview.
//!
//! Pure standard library: no network access, no external commands, no file system writes.

use std::env;
use std::fmt;
use std::io::{IsTerminal, Write};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RESET: &str = "\x1b[0m";
const SWATCH_WIDTH: usize = 20;
const SWATCH_HEIGHT: usize = 10;

/// An sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Hue in `[0, 360)` degrees, saturation and lightness in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsl {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

/// Parse failure with the original input echoed back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub input: String,
    pub reason: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid colour \"{}\": {}", self.input, self.reason)
    }
}

impl std::error::Error for ParseError {}

fn err(input: &str, reason: &'static str) -> ParseError {
    ParseError { input: input.to_string(), reason }
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b }
    }

    /// `#rrggbb` (lowercase).
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// `rgb(r, g, b)`.
    pub fn to_rgb_string(self) -> String {
        format!("rgb({}, {}, {})", self.r, self.g, self.b)
    }

    /// Full precision HSL.
    pub fn to_hsl(self) -> Hsl {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let l = (max + min) / 2.0;

        let (h, s) = if d.abs() < f64::EPSILON {
            (0.0, 0.0)
        } else {
            let s = d / (1.0 - (2.0 * l - 1.0).abs());
            let h = if (max - r).abs() < f64::EPSILON {
                60.0 * (((g - b) / d) % 6.0)
            } else if (max - g).abs() < f64::EPSILON {
                60.0 * ((b - r) / d + 2.0)
            } else {
                60.0 * ((r - g) / d + 4.0)
            };
            (norm_hue(h), s)
        };

        Hsl { h, s: s.clamp(0.0, 1.0), l: l.clamp(0.0, 1.0) }
    }

    /// `hsl(267, 84%, 81%)` — rounded for humans.
    pub fn to_hsl_string(self) -> String {
        let hsl = self.to_hsl();
        let h = hsl.h.round() as i64 % 360;
        let s = (hsl.s * 100.0).round() as i64;
        let l = (hsl.l * 100.0).round() as i64;
        format!("hsl({}, {}%, {}%)", h, s, l)
    }
}

impl Hsl {
    /// Convert back to sRGB, clamping out-of-gamut values.
    pub fn to_rgb(self) -> Color {
        let h = norm_hue(self.h);
        let s = self.s.clamp(0.0, 1.0);
        let l = self.l.clamp(0.0, 1.0);

        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h / 60.0;
        let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());

        let (r1, g1, b1) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        let m = l - c / 2.0;
        let ch = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Color::new(ch(r1), ch(g1), ch(b1))
    }
}

fn norm_hue(h: f64) -> f64 {
    let x = h % 360.0;
    if x < 0.0 {
        x + 360.0
    } else {
        x
    }
}

// ---------------------------------------------------------------- parsing ---

/// CSS-ish colour names, lowercase.
const NAMED: &[(&str, (u8, u8, u8))] = &[
    ("aqua", (0, 255, 255)),
    ("beige", (245, 245, 220)),
    ("black", (0, 0, 0)),
    ("blue", (0, 0, 255)),
    ("brown", (165, 42, 42)),
    ("chocolate", (210, 105, 30)),
    ("coral", (255, 127, 80)),
    ("crimson", (220, 20, 60)),
    ("cyan", (0, 255, 255)),
    ("fuchsia", (255, 0, 255)),
    ("gold", (255, 215, 0)),
    ("gray", (128, 128, 128)),
    ("green", (0, 128, 0)),
    ("grey", (128, 128, 128)),
    ("hotpink", (255, 105, 180)),
    ("indigo", (75, 0, 130)),
    ("ivory", (255, 255, 240)),
    ("khaki", (240, 230, 140)),
    ("lavender", (230, 230, 250)),
    ("lime", (0, 255, 0)),
    ("magenta", (255, 0, 255)),
    ("maroon", (128, 0, 0)),
    ("navy", (0, 0, 128)),
    ("olive", (128, 128, 0)),
    ("orange", (255, 165, 0)),
    ("orchid", (218, 112, 214)),
    ("pink", (255, 192, 203)),
    ("plum", (221, 160, 221)),
    ("purple", (128, 0, 128)),
    ("red", (255, 0, 0)),
    ("salmon", (250, 128, 114)),
    ("seagreen", (46, 139, 87)),
    ("silver", (192, 192, 192)),
    ("skyblue", (135, 206, 235)),
    ("slategray", (112, 128, 144)),
    ("steelblue", (70, 130, 180)),
    ("tan", (210, 180, 140)),
    ("teal", (0, 128, 128)),
    ("tomato", (255, 99, 71)),
    ("turquoise", (64, 224, 208)),
    ("violet", (238, 130, 238)),
    ("white", (255, 255, 255)),
    ("yellow", (255, 255, 0)),
];

fn parse_number(tok: &str, units: &[&str]) -> Option<f64> {
    let mut t = tok.trim();
    if t.is_empty() {
        return None;
    }
    for u in units {
        if let Some(rest) = t.strip_suffix(*u) {
            t = rest.trim();
            break;
        }
    }
    match t.parse::<f64>() {
        Ok(v) if v.is_finite() => Some(v),
        _ => None,
    }
}

/// Splits `203,166,247` or `203 166 247` (and drops a `/ alpha` tail).
fn split_components(inner: &str) -> Vec<&str> {
    let body = inner.split('/').next().unwrap_or("").trim();
    // Empty comma components are positional omissions, not whitespace separators.
    if body.contains(',') {
        body.split(',').map(|p| p.trim()).collect()
    } else {
        body.split_whitespace().collect()
    }
}

fn strip_function<'a>(s: &'a str, names: &[&str]) -> Option<&'a str> {
    for name in names {
        if let Some(rest) = s.strip_prefix(name) {
            let rest = rest.trim_start();
            if let Some(inner) = rest.strip_prefix('(') {
                if let Some(inner) = inner.strip_suffix(')') {
                    return Some(inner.trim());
                }
            }
        }
    }
    None
}

fn parse_hex(body: &str, raw: &str) -> Result<Color, ParseError> {
    let digits: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(err(raw, "expected 3, 4, 6 or 8 hexadecimal digits, e.g. #cba6f7"));
    }
    let v: Vec<u8> = digits
        .chars()
        .map(|c| c.to_digit(16).expect("checked hex digit") as u8)
        .collect();

    match v.len() {
        3 | 4 => Ok(Color::new(v[0] * 16 + v[0], v[1] * 16 + v[1], v[2] * 16 + v[2])),
        6 | 8 => Ok(Color::new(v[0] * 16 + v[1], v[2] * 16 + v[3], v[4] * 16 + v[5])),
        _ => Err(err(raw, "hex needs 3, 4, 6 or 8 digits, e.g. #cba6f7")),
    }
}

fn parse_rgb_body(inner: &str, raw: &str) -> Result<Color, ParseError> {
    let parts = split_components(inner);
    if parts.len() < 3 || parts.iter().any(|part| part.is_empty()) {
        return Err(err(raw, "rgb() needs three components: rgb(r, g, b)"));
    }
    let mut ch = [0u8; 3];
    for (i, tok) in parts.iter().take(3).enumerate() {
        let value = if let Some(pct) = tok.strip_suffix('%') {
            let p = parse_number(pct, &[])
                .ok_or_else(|| err(raw, "rgb() percentage is not a number"))?;
            p / 100.0 * 255.0
        } else {
            parse_number(tok, &[])
                .ok_or_else(|| err(raw, "rgb() component is not a number"))?
        };
        if !(0.0..=255.0).contains(&value) {
            return Err(err(raw, "rgb() components must be within 0-255 (or 0%-100%)"));
        }
        ch[i] = value.round() as u8;
    }
    Ok(Color::new(ch[0], ch[1], ch[2]))
}

fn parse_hsl_body(inner: &str, raw: &str) -> Result<Color, ParseError> {
    let parts = split_components(inner);
    if parts.len() < 3 || parts.iter().any(|part| part.is_empty()) {
        return Err(err(raw, "hsl() needs three components: hsl(h, s%, l%)"));
    }
    let h = parse_number(parts[0], &["deg"])
        .ok_or_else(|| err(raw, "hsl() hue is not a number"))?;
    let read_pct = |tok: &str| -> Result<f64, ParseError> {
        let v = parse_number(tok, &["%"])
            .ok_or_else(|| err(raw, "hsl() saturation/lightness is not a number"))?;
        if !(0.0..=100.0).contains(&v) {
            return Err(err(raw, "hsl() saturation/lightness must be within 0%-100%"));
        }
        Ok(v / 100.0)
    };
    let s = read_pct(parts[1])?;
    let l = read_pct(parts[2])?;
    Ok(Hsl { h: norm_hue(h), s, l }.to_rgb())
}

fn named(name: &str) -> Option<Color> {
    NAMED
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, (r, g, b))| Color::new(*r, *g, *b))
}

/// Parses HEX (`#cba6f7`, `cba6f7`, `#cf6`), RGB (`rgb(203,166,247)`),
/// HSL (`hsl(267,84%,81%)`) and a set of CSS colour names.
pub fn parse(input: &str) -> Result<Color, ParseError> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err(err(input, "empty input"));
    }
    let s = raw.to_ascii_lowercase();

    if let Some(body) = s.strip_prefix('#') {
        return parse_hex(body, raw);
    }
    if let Some(inner) = strip_function(&s, &["rgb", "rgba"]) {
        return parse_rgb_body(inner, raw);
    }
    if let Some(inner) = strip_function(&s, &["hsl", "hsla"]) {
        return parse_hsl_body(inner, raw);
    }
    if let Some(c) = named(&s) {
        return Ok(c);
    }
    parse_hex(&s, raw)
}

// --------------------------------------------------------------- randomness ---

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Entropy from the system clock plus a per-process counter.
/// Purely local: no file, environment or network access.
fn seed() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x2545_f491_4f6c_dd1d);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x100_0000_01b3);
    let mixed = now.rotate_left(17) ^ n ^ 0x9e37_79b9_7f4a_7c15;
    if mixed == 0 {
        0xdead_beef_cafe_f00d
    } else {
        mixed
    }
}

/// A pseudo-random colour, different on every call.
pub fn random_color() -> Color {
    let mut state = seed();
    let v = splitmix64(&mut state);
    Color::new(
        (v & 0xff) as u8,
        ((v >> 8) & 0xff) as u8,
        ((v >> 16) & 0xff) as u8,
    )
}

// ------------------------------------------------------------------ output ---

/// Linear blend: `t = 0` gives `a`, `t = 1` gives `b`.
pub fn mix(a: Color, b: Color, t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t).round() as u8;
    Color::new(lerp(a.r, b.r), lerp(a.g, b.g), lerp(a.b, b.b))
}

fn fg(c: Color) -> String {
    format!("\x1b[38;2;{};{};{}m", c.r, c.g, c.b)
}

fn bg(c: Color) -> String {
    format!("\x1b[48;2;{};{};{}m", c.r, c.g, c.b)
}

/// A solid square drawn with ANSI background colour (falls back to nothing when
/// colour is disabled by the caller).
pub fn swatch(c: Color) -> Vec<String> {
    let bg = bg(c);
    let bar = " ".repeat(SWATCH_WIDTH);
    (0..SWATCH_HEIGHT)
        .map(|_| format!("  {bg}{bar}{RESET}"))
        .collect()
}

/// Shade (towards black) then tint (towards white) ramp.
pub fn ramp(c: Color) -> String {
    let black = Color::new(0, 0, 0);
    let white = Color::new(255, 255, 255);
    let mut s = String::from("  ");
    for i in 0..=4 {
        s.push_str(&fg(mix(black, c, i as f64 / 4.0)));
        s.push_str("██");
    }
    for i in 1..=5 {
        s.push_str(&fg(mix(c, white, i as f64 / 5.0)));
        s.push_str("██");
    }
    s.push_str(RESET);
    s
}

fn paint(c: Color, text: &str, colorize: bool) -> String {
    if colorize {
        format!("{}{}{}", fg(c), text, RESET)
    } else {
        text.to_string()
    }
}

fn info_lines(c: Color, colorize: bool) -> Vec<String> {
    vec![
        format!("  HEX  {}", paint(c, &c.to_hex(), colorize)),
        format!("  RGB  {}", paint(c, &c.to_rgb_string(), colorize)),
        format!("  HSL  {}", paint(c, &c.to_hsl_string(), colorize)),
    ]
}

fn json(c: Color) -> String {
    let hsl = c.to_hsl();
    format!(
        "{{\"hex\":\"{}\",\"rgb\":[{},{},{}],\"hsl\":{{\"h\":{:.2},\"s\":{:.2},\"l\":{:.2}}}}}",
        c.to_hex(),
        c.r,
        c.g,
        c.b,
        hsl.h,
        hsl.s * 100.0,
        hsl.l * 100.0
    )
}

fn color_enabled() -> bool {
    if env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if let Some(term) = env::var_os("TERM") {
        if term.to_string_lossy().trim().is_empty() || term == "dumb" {
            return false;
        }
    }
    std::io::stdout().is_terminal()
}

fn help() -> String {
    format!(
        "rengi {VERSION} — HEX/RGB/HSL colour converter with a terminal preview\n\
\n\
USAGE:\n\
    rengi <COLOUR> [OPTIONS]\n\
    rengi --random [OPTIONS]\n\
\n\
COLOUR FORMATS:\n\
    HEX   #cba6f7   cba6f7   #cf6   #cf6f (alpha is ignored)\n\
    RGB   rgb(203,166,247)   rgb(203 166 247)   rgba(203,166,247,0.8)\n\
          rgb(80%, 65%, 97%)\n\
    HSL   hsl(267,84%,81%)   hsl(267deg 84% 81%)   hsla(267,84%,81%,0.8)\n\
    NAME  red, orange, teal, skyblue, ... (common CSS names)\n\
\n\
OPTIONS:\n\
    -r, --random     generate a random colour\n\
        --no-color   disable ANSI colour and the preview square\n\
        --json       print the colour as JSON instead of the pretty report\n\
    -h, --help       show this help\n\
    -V, --version    show version\n\
\n\
EXAMPLES:\n\
    rengi '#cba6f7'\n\
    rengi 'rgb(203,166,247)'\n\
    rengi 'hsl(267,84%,81%)'\n\
    rengi --random\n"
    )
}

fn emit(lines: &[String]) {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    for line in lines {
        let _ = writeln!(lock, "{line}");
    }
    let _ = lock.flush();
}

// -------------------------------------------------------------------- main ---

struct Options {
    random: bool,
    colorize: bool,
    json: bool,
    help: bool,
    version: bool,
    input: Option<String>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        random: false,
        colorize: color_enabled(),
        json: false,
        help: false,
        version: false,
        input: None,
    };

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => opts.help = true,
            "-V" | "--version" => opts.version = true,
            "-r" | "--random" => opts.random = true,
            "--no-color" | "--plain" => opts.colorize = false,
            "--json" => opts.json = true,
            other if other.starts_with("--") => {
                return Err(format!("unknown option \"{other}\" (try --help)"));
            }
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(format!("unknown option \"{other}\" (try --help)"));
            }
            other => {
                if opts.input.is_none() {
                    opts.input = Some(other.to_string());
                } else {
                    return Err(format!(
                        "unexpected extra argument \"{other}\" (quote colour values, e.g. rengi 'rgb(1,2,3)')"
                    ));
                }
            }
        }
    }
    Ok(opts)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    let opts = match parse_args(&args) {
        Ok(o) => o,
        Err(msg) => {
            emit(&[format!("rengi: {msg}")]);
            return ExitCode::from(2);
        }
    };

    if opts.help {
        emit(&[help()]);
        return ExitCode::SUCCESS;
    }
    if opts.version {
        emit(&[format!("rengi {VERSION}")]);
        return ExitCode::SUCCESS;
    }

    let color = if opts.random {
        random_color()
    } else {
        match &opts.input {
            Some(raw) => match parse(raw) {
                Ok(c) => c,
                Err(e) => {
                    emit(&[format!("rengi: {e}"), "try: rengi --help".to_string()]);
                    return ExitCode::from(2);
                }
            },
            None => {
                emit(&[help()]);
                return ExitCode::from(2);
            }
        }
    };

    if opts.json {
        emit(&[json(color)]);
        return ExitCode::SUCCESS;
    }

    let mut lines = info_lines(color, opts.colorize);
    if opts.colorize {
        lines.push(String::new());
        lines.push("  Preview:".to_string());
        lines.extend(swatch(color));
        lines.push(ramp(color));
    }
    if opts.random {
        lines.push(String::new());
        lines.push("  (random colour — run again for another one)".to_string());
    }
    emit(&lines);
    ExitCode::SUCCESS
}

// ------------------------------------------------------------------- tests ---

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn parses_hex_variants() {
        let expected = Color::new(203, 166, 247);
        assert_eq!(parse("#cba6f7").unwrap(), expected);
        assert_eq!(parse("#CBA6F7").unwrap(), expected);
        assert_eq!(parse("cba6f7").unwrap(), expected);
        assert_eq!(parse("  #cba6f7  ").unwrap(), expected);
        assert_eq!(parse("#CF6").unwrap(), Color::new(204, 255, 102));
        assert_eq!(parse("#cf6f").unwrap(), Color::new(204, 255, 102));
        assert_eq!(parse("#cba6f780").unwrap(), expected);
    }

    #[test]
    fn formats_hex_and_rgb() {
        let c = Color::new(203, 166, 247);
        assert_eq!(c.to_hex(), "#cba6f7");
        assert_eq!(c.to_rgb_string(), "rgb(203, 166, 247)");
        assert_eq!(Color::new(0, 0, 0).to_hex(), "#000000");
        assert_eq!(Color::new(255, 255, 255).to_hex(), "#ffffff");
        assert_eq!(Color::new(5, 10, 15).to_hex(), "#050a0f");
    }

    #[test]
    fn parses_rgb_function() {
        let expected = Color::new(203, 166, 247);
        assert_eq!(parse("rgb(203,166,247)").unwrap(), expected);
        assert_eq!(parse("RGB( 203 , 166 , 247 )").unwrap(), expected);
        assert_eq!(parse("rgb(203 166 247)").unwrap(), expected);
        assert_eq!(parse("rgba(203,166,247,0.5)").unwrap(), expected);
        assert_eq!(parse("rgb(203 166 247 / 50%)").unwrap(), expected);
        assert_eq!(parse("rgb(80%, 0%, 0%)").unwrap(), Color::new(204, 0, 0));
    }

    #[test]
    fn parses_hsl_function() {
        assert_eq!(parse("hsl(0,100%,50%)").unwrap(), Color::new(255, 0, 0));
        assert_eq!(parse("hsl(120, 100%, 50%)").unwrap(), Color::new(0, 255, 0));
        assert_eq!(parse("hsl(240deg 100% 50%)").unwrap(), Color::new(0, 0, 255));
        assert_eq!(parse("hsla(0,0%,100%,0.4)").unwrap(), Color::new(255, 255, 255));
        assert_eq!(parse("hsl(0,0%,0%)").unwrap(), Color::new(0, 0, 0));
    }

    #[test]
    fn rejects_empty_comma_components() {
        for bad in [
            "rgb(1,,2,3)",
            "rgb(,1,2,3)",
            "rgb(1,2,3,)",
            "rgb(1, ,2,3)",
            "rgb(1,2,,3)",
            "rgba(1,2,3,)",
            "rgba(1,2,3, ,0.5)",
            "rgb(1,2,3, / 50%)",
            "hsl(0,,100%,50%)",
            "hsl(,0,100%,50%)",
            "hsl(0,100%,50%,)",
            "hsl(0, ,100%,50%)",
            "hsl(0,100%,,50%)",
            "hsla(0,100%,50%,)",
            "hsla(0,100%,50%, ,0.5)",
            "hsl(0,100%,50%, / 50%)",
        ] {
            assert!(parse(bad).is_err(), "expected error for {bad:?}");
        }
    }

    #[test]
    fn valid_components_keep_whitespace_and_ignored_alpha() {
        let violet = Color::new(203, 166, 247);
        let red = Color::new(255, 0, 0);
        for (input, expected) in [
            ("rgb(203,166,247)", violet),
            ("RGB( 203 , 166 , 247 )", violet),
            ("rgb(203 166 247)", violet),
            ("rgba(203,166,247,0.5)", violet),
            ("rgba(203,166,247,0)", violet),
            ("rgb(203 166 247 / 50%)", violet),
            ("rgb(80%, 0%, 0%)", Color::new(204, 0, 0)),
            ("hsl(0,100%,50%)", red),
            ("hsl(0 100% 50%)", red),
            ("hsla(0,100%,50%,0.5)", red),
            ("hsl(0 100% 50% / 50%)", red),
            ("hsl(240deg 100% 50%)", Color::new(0, 0, 255)),
            ("hsla(0,0%,100%,0.4)", Color::new(255, 255, 255)),
        ] {
            assert_eq!(parse(input).unwrap(), expected, "{input}");
        }
    }

    #[test]
    fn parses_named_colors() {
        assert_eq!(parse("red").unwrap(), Color::new(255, 0, 0));
        assert_eq!(parse("  Teal ").unwrap(), Color::new(0, 128, 128));
        assert_eq!(parse("skyblue").unwrap(), Color::new(135, 206, 235));
    }

    #[test]
    fn rgb_to_hsl_matches_reference_values() {
        let hsl = Color::new(203, 166, 247).to_hsl();
        assert!(approx(hsl.h, 267.4074, 0.01), "hue was {}", hsl.h);
        assert!(approx(hsl.s, 0.83505, 1e-4), "sat was {}", hsl.s);
        assert!(approx(hsl.l, 0.80980, 1e-4), "light was {}", hsl.l);

        let white = Color::new(255, 255, 255).to_hsl();
        assert!(approx(white.h, 0.0, 1e-9));
        assert!(approx(white.s, 0.0, 1e-9));
        assert!(approx(white.l, 1.0, 1e-9));

        let gray = Color::new(128, 128, 128).to_hsl();
        assert!(approx(gray.s, 0.0, 1e-9));
        assert!(approx(gray.l, 128.0 / 255.0, 1e-9));

        let red = Color::new(255, 0, 0).to_hsl();
        assert!(approx(red.h, 0.0, 1e-9));
        assert!(approx(red.s, 1.0, 1e-9));
        assert!(approx(red.l, 0.5, 1e-9));
    }

    #[test]
    fn hsl_to_rgb_reference_values() {
        let cases = [
            (Hsl { h: 0.0, s: 1.0, l: 0.5 }, Color::new(255, 0, 0)),
            (Hsl { h: 120.0, s: 1.0, l: 0.5 }, Color::new(0, 255, 0)),
            (Hsl { h: 240.0, s: 1.0, l: 0.5 }, Color::new(0, 0, 255)),
            (Hsl { h: 60.0, s: 1.0, l: 0.5 }, Color::new(255, 255, 0)),
            (Hsl { h: 0.0, s: 0.0, l: 0.0 }, Color::new(0, 0, 0)),
            (Hsl { h: 0.0, s: 0.0, l: 1.0 }, Color::new(255, 255, 255)),
            (Hsl { h: 360.0, s: 1.0, l: 0.5 }, Color::new(255, 0, 0)),
            (Hsl { h: -60.0, s: 1.0, l: 0.5 }, Color::new(255, 0, 255)),
        ];
        for (hsl, expected) in cases {
            assert_eq!(hsl.to_rgb(), expected, "hsl {hsl:?}");
        }
    }

    #[test]
    fn hex_rgb_hsl_round_trip_is_stable() {
        let samples = [
            "#cba6f7", "#1e1e2e", "#f38ba8", "#a6e3a1", "#89b4fa", "#f9e2af", "#000000",
            "#ffffff", "#808080", "#123456",
        ];
        for hex in samples {
            let original = parse(hex).unwrap();
            let via_hsl = original.to_hsl().to_rgb();
            let dr = i16::from(original.r) - i16::from(via_hsl.r);
            let dg = i16::from(original.g) - i16::from(via_hsl.g);
            let db = i16::from(original.b) - i16::from(via_hsl.b);
            assert!(
                dr.abs() <= 1 && dg.abs() <= 1 && db.abs() <= 1,
                "{hex} drifted: {original:?} -> {via_hsl:?}"
            );
            // Hex text round trip must be exact.
            assert_eq!(parse(&original.to_hex()).unwrap(), original);
            // rgb() text round trip must be exact.
            assert_eq!(parse(&original.to_rgb_string()).unwrap(), original);
        }
    }

    #[test]
    fn hsl_string_is_human_readable() {
        assert_eq!(Color::new(203, 166, 247).to_hsl_string(), "hsl(267, 84%, 81%)");
        assert_eq!(Color::new(255, 0, 0).to_hsl_string(), "hsl(0, 100%, 50%)");
        assert_eq!(Color::new(0, 0, 0).to_hsl_string(), "hsl(0, 0%, 0%)");
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "", "   ", "#12", "#12345", "#gggggg", "rgb(1,2)", "rgb(300,0,0)", "rgb(a,b,c)",
            "hsl(0,200%,50%)", "hsl(0,50%)", "notacolour", "#cba6f7x",
        ] {
            assert!(parse(bad).is_err(), "expected error for {bad:?}");
        }
    }

    #[test]
    fn error_message_quotes_the_input() {
        let e = parse("rgb(300,0,0)").unwrap_err();
        let text = e.to_string();
        assert!(text.contains("rgb(300,0,0)"), "{text}");
        assert!(text.contains("invalid colour"), "{text}");
    }

    #[test]
    fn mix_blends_towards_the_target() {
        let black = Color::new(0, 0, 0);
        let white = Color::new(255, 255, 255);
        assert_eq!(mix(black, white, 0.0), black);
        assert_eq!(mix(black, white, 1.0), white);
        assert_eq!(mix(black, white, 0.5), Color::new(128, 128, 128));
        assert_eq!(mix(black, white, 2.0), white); // clamped
        assert_eq!(mix(black, white, -1.0), black); // clamped
    }

    #[test]
    fn random_colors_are_in_range_and_vary() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..64 {
            let c = random_color();
            assert!(c.to_hex().len() == 7);
            assert!(c.to_hex().starts_with('#'));
            seen.insert((c.r, c.g, c.b));
        }
        assert!(seen.len() > 32, "random source looks stuck: {} unique", seen.len());
    }

    #[test]
    fn preview_renders_ansi_and_json_is_wellformed() {
        let c = Color::new(203, 166, 247);
        let lines = swatch(c);
        assert_eq!(lines.len(), SWATCH_HEIGHT);
        assert!(lines[0].contains("\x1b[48;2;203;166;247m"));
        assert!(lines[0].ends_with(RESET));
        assert!(ramp(c).contains("██"));

        let j = json(c);
        assert!(j.starts_with('{') && j.ends_with('}'));
        assert!(j.contains("\"hex\":\"#cba6f7\""));
        assert!(j.contains("\"rgb\":[203,166,247]"));
    }

    #[test]
    fn arg_parsing_handles_flags_and_positionals() {
        let args: Vec<String> = ["--random", "--no-color"].iter().map(|s| s.to_string()).collect();
        let o = parse_args(&args).unwrap();
        assert!(o.random);
        assert!(!o.colorize);
        assert!(o.input.is_none());

        let args: Vec<String> = ["rgb(1,2,3)".to_string()].iter().cloned().collect();
        let o = parse_args(&args).unwrap();
        assert_eq!(o.input.as_deref(), Some("rgb(1,2,3)"));

        let args: Vec<String> = ["--bogus".to_string()].iter().cloned().collect();
        assert!(parse_args(&args).is_err());

        let args: Vec<String> = ["red".to_string(), "blue".to_string()].iter().cloned().collect();
        assert!(parse_args(&args).is_err());
    }
}
