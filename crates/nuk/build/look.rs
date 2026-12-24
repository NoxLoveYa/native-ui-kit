//! Writes the constants of `nuk::look` from `ui/tokens.slint` and `ui/parts/icon.slint`. A line it cannot read is an
//! error, never skipped.

use std::fmt::Write;

/// Properties of `Tokens` that are no constants: what the window or the app sets, and what depends on the window size.
/// Left out of `nuk::look` on purpose.
const LEFT_OUT: &[&str] = &[
    "dark",
    "reduced-motion",
    "window-width",
    "window-height",
    "notices-height",
    "maximised",
    "narrow",
    "low",
    "small",
    "text-h1",
    "track-h1",
    "gutter",
    "head",
    "head-page",
    "dock",
    "dock-pad",
    "side",
    "side-gap",
    "card-width",
    "card-height",
    "large-height",
];

/// The Rust source of the constants, or what could not be read and where.
pub fn generate(tokens: &str, icons: &str) -> Result<String, String> {
    let mut out = Out::default();
    read_tokens(tokens, &mut out).map_err(|error| format!("tokens.slint, {error}"))?;
    let icons = read_icons(icons).map_err(|error| format!("icon.slint, {error}"))?;
    let Out {
        fields,
        dark,
        light,
        constants,
        ..
    } = out;
    Ok(format!(
        "/// The colours of one theme, one field for each colour token.\n\
         #[derive(Debug, Clone, Copy, PartialEq, Eq)]\n\
         #[non_exhaustive]\n\
         pub struct Colours {{\n{fields}}}\n\n\
         /// The dark theme.\n\
         pub const DARK: Colours = Colours {{\n{dark}}};\n\n\
         /// The light theme.\n\
         pub const LIGHT: Colours = Colours {{\n{light}}};\n\n\
         {constants}{icons}"
    ))
}

#[derive(Default)]
struct Out {
    fields: String,
    dark: String,
    light: String,
    constants: String,
    /// The lengths so far, for those that are a multiple of another one.
    lengths: Vec<(String, f32)>,
}

fn read_tokens(source: &str, out: &mut Out) -> Result<(), String> {
    let mut global = None;
    for (number, line) in code_lines(source) {
        let fail = |what: &str| format!("line {number}: {what}: {line}");
        let Some(name) = global else {
            match line {
                "export global Tokens {" => global = Some("Tokens"),
                "export global Curve {" => global = Some("Curve"),
                _ if line.starts_with("import ") => {}
                _ => return Err(fail("unknown outside `Tokens` and `Curve`")),
            }
            continue;
        };
        if line == "}" {
            global = None;
            continue;
        }
        let property = property(line).ok_or_else(|| fail("not a property"))?;
        if name == "Tokens" && LEFT_OUT.contains(&property.name) {
            continue;
        }
        constant(name, &property, out).ok_or_else(|| {
            fail("cannot read this value (does it depend on the window size? then add it to LEFT_OUT in build/look.rs)")
        })?;
    }
    Ok(())
}

struct Property<'a> {
    out: bool,
    kind: &'a str,
    name: &'a str,
    value: Option<&'a str>,
}

/// `out property <kind> name: value;`, with nothing but a comment after it.
fn property(line: &str) -> Option<Property<'_>> {
    let (out, rest) = match line.strip_prefix("out property <") {
        Some(rest) => (true, rest),
        None => (false, line.strip_prefix("in-out property <")?),
    };
    let (kind, rest) = rest.split_once("> ")?;
    let (declaration, after) = rest.split_once(';')?;
    let after = after.trim_start();
    if !after.is_empty() && !after.starts_with("//") {
        return None;
    }
    let (name, value) = match declaration.split_once(": ") {
        Some((name, value)) => (name, Some(value.trim())),
        None => (declaration, None),
    };
    Some(Property {
        out,
        kind,
        name,
        value,
    })
}

fn constant(global: &str, property: &Property, out: &mut Out) -> Option<()> {
    let &Property { kind, name, .. } = property;
    let value = property.value.filter(|_| property.out)?;
    if kind == "color" {
        let (dark, light) = match value.strip_prefix("root.dark ? ") {
            Some(pair) => pair.split_once(" : ")?,
            None => (value, value),
        };
        let field = name.replace('-', "_");
        writeln!(
            out.fields,
            "    /// `{global}.{name}`.\n    pub {field}: Colour,"
        )
        .ok()?;
        writeln!(out.dark, "    {field}: {:?},", colour(dark)?).ok()?;
        writeln!(out.light, "    {field}: {:?},", colour(light)?).ok()?;
        return Some(());
    }
    // The family name: `FONT` is the file.
    let constant = if name == "font" {
        "FONT_FAMILY".to_owned()
    } else {
        constant_name(name)
    };
    let (kind, value, unit) = match kind {
        "length" => {
            let length = length(value, &out.lengths)?;
            out.lengths.push((name.to_owned(), length));
            ("f32", format!("{length:?}"), ", in logical pixels")
        }
        "int" => ("u16", value.parse::<u16>().ok()?.to_string(), ""),
        "string" => {
            let text = string(value)?;
            ("&str", format!("{text:?}"), "")
        }
        "duration" => {
            let millis = value.strip_prefix("root.reduced-motion ? 0ms : ")?;
            let millis: u64 = millis.strip_suffix("ms")?.parse().ok()?;
            (
                "std::time::Duration",
                format!("std::time::Duration::from_millis({millis})"),
                ". Use zero when the system asks for reduced motion",
            )
        }
        "easing" => {
            let points = value.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
            let points: Vec<f32> = points
                .split(',')
                .map(|point| point.trim().parse().ok())
                .collect::<Option<_>>()?;
            let points: [f32; 4] = points.try_into().ok()?;
            (
                "[f32; 4]",
                format!("{points:?}"),
                ": a cubic Bézier as `[x1, y1, x2, y2]`",
            )
        }
        _ => return None,
    };
    writeln!(
        out.constants,
        "/// `{global}.{name}`{unit}.\npub const {constant}: {kind} = {value};\n"
    )
    .ok()
}

/// `#rrggbb` or `#rrggbbaa` as red, green, blue, alpha.
fn colour(value: &str) -> Option<[u8; 4]> {
    let hex = value.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    let alpha = if hex.len() == 8 { byte(6)? } else { 0xff };
    Some([byte(0)?, byte(2)?, byte(4)?, alpha])
}

/// `8px`, or `root.other * factor` of a length above.
fn length(value: &str, lengths: &[(String, f32)]) -> Option<f32> {
    if let Some(pixels) = value.strip_suffix("px") {
        return pixels.parse().ok();
    }
    let (other, factor) = value.strip_prefix("root.")?.split_once(" * ")?;
    let (_, length) = lengths.iter().find(|(name, _)| name == other)?;
    Some(length * factor.parse::<f32>().ok()?)
}

fn read_icons(source: &str) -> Result<String, String> {
    let mut inside = false;
    let mut paths = String::new();
    let (mut size, mut grid, mut weight) = (None, None, None);
    for (number, line) in code_lines(source) {
        let fail = |what: &str| format!("line {number}: {what}: {line}");
        if line == "export global Icons {" {
            inside = true;
        } else if line.starts_with("global ") || line.starts_with("export global ") {
            return Err(fail("a second global, which build/look.rs does not read"));
        } else if !inside {
            // Of the component `Icon`, only how it draws.
            let number_after = |prefix: &str, unit: &str| -> Option<f32> {
                let value = line.strip_prefix(prefix)?.strip_suffix(';')?;
                value.strip_suffix(unit)?.parse().ok()
            };
            size = size.or(number_after("in property <length> size: ", "px"));
            grid = grid.or(number_after("viewbox-width: ", ""));
            weight = weight.or(number_after("in property <float> weight: ", ""));
        } else if line == "}" {
            inside = false;
        } else {
            let icon = property(line).filter(|p| p.out && p.kind == "string");
            let (name, path) = icon
                .and_then(|p| Some((p.name, string(p.value?)?)))
                .ok_or_else(|| fail("not an icon"))?;
            writeln!(
                paths,
                "    /// `Icons.{name}`.\n    pub const {}: &str = {path:?};",
                constant_name(name)
            )
            .map_err(|error| error.to_string())?;
        }
    }
    let missing = |what| format!("`Icon` has no {what} that build/look.rs can read");
    let size = size.ok_or_else(|| missing("size"))?;
    let grid = grid.ok_or_else(|| missing("viewbox-width"))?;
    let weight = weight.ok_or_else(|| missing("weight"))?;
    if paths.is_empty() {
        return Err("no icon in `global Icons`".to_owned());
    }
    Ok(format!(
        "/// SVG path data. Draw on a [`VIEW_BOX`](icons::VIEW_BOX) square as a line, not filled, \
         [`WEIGHT`](icons::WEIGHT) wide on that grid, with round caps and joins.\n\
         pub mod icons {{\n\
         \x20   /// The side of the square the paths are drawn on.\n\
         \x20   pub const VIEW_BOX: f32 = {grid:?};\n\
         \x20   /// The width of the line on that square.\n\
         \x20   pub const WEIGHT: f32 = {weight:?};\n\
         \x20   /// The side of an icon on screen unless said otherwise, in logical pixels.\n\
         \x20   pub const SIZE: f32 = {size:?};\n\
         {paths}}}\n"
    ))
}

/// The lines that say something, trimmed, with their numbers.
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with("//"))
}

/// A plain quoted string: escapes are not read.
fn string(value: &str) -> Option<&str> {
    let text = value.strip_prefix('"')?.strip_suffix('"')?;
    (!text.contains(['"', '\\'])).then_some(text)
}

fn constant_name(name: &str) -> String {
    name.replace('-', "_").to_ascii_uppercase()
}
