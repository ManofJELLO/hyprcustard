//! The styles' numbers, from `style/spec.toml`, written into the three things
//! that draw the styles: hyprcustard's window, its Quickshell bar and the
//! Custard Qt style. See that file for what each number is.
//!
//! The QML themes carry the numbers in a block between two marker lines,
//! which this rewrites; the Qt style's `qtstyle/spec.h` is written whole.
//! The test fails while any of them differs from what the spec makes, so a
//! style cannot change in one place and not the others. `make style-spec`
//! writes them (`CUSTARD_SPEC_WRITE=1`).
//!
//! It also holds that the bar ships the window's own shape shader.

use std::path::{Path, PathBuf};

/// Who draws the styles.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    App,
    Bar,
    Qt,
}

impl Target {
    fn name(self) -> &'static str {
        match self {
            Target::App => "app",
            Target::Bar => "bar",
            Target::Qt => "qt",
        }
    }
}

const ALL: [Target; 3] = [Target::App, Target::Bar, Target::Qt];

const BEGIN: &str = "// BEGIN style-spec";
const END: &str = "// END style-spec";

/// One number as a target gets it.
#[derive(Debug, PartialEq)]
enum Num {
    Int(i64),
    Real(f64),
    Pair(f64, f64),
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn number(v: &toml::Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

fn num(key: &str, v: &toml::Value) -> Num {
    match v {
        toml::Value::Integer(i) => Num::Int(*i),
        toml::Value::Float(f) => Num::Real(*f),
        toml::Value::Array(a) if a.len() == 2 => Num::Pair(
            number(&a[0]).unwrap_or_else(|| panic!("{key}: a pair holds numbers")),
            number(&a[1]).unwrap_or_else(|| panic!("{key}: a pair holds numbers")),
        ),
        _ => panic!("{key}: a value is a number or a pair [dark, light]"),
    }
}

/// Every number `target` gets, by (group, key): a group's own, overlaid by
/// the table under it named for the target.
fn numbers(spec: &toml::Table, target: Target) -> Vec<(String, String, Num)> {
    let mut out = Vec::new();
    for (group, table) in spec {
        let table = table.as_table().unwrap_or_else(|| panic!("{group} is a table"));
        let mut merged: Vec<(String, &toml::Value)> = Vec::new();
        for (key, v) in table {
            if v.is_table() {
                assert!(ALL.iter().any(|t| t.name() == key), "{group}.{key}: not app, bar or qt");
                continue;
            }
            merged.push((key.clone(), v));
        }
        if let Some(own) = table.get(target.name()).and_then(toml::Value::as_table) {
            for (key, v) in own {
                match merged.iter_mut().find(|(k, _)| k == key) {
                    Some(slot) => slot.1 = v,
                    None => merged.push((key.clone(), v)),
                }
            }
        }
        merged.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, v) in merged {
            out.push((group.clone(), key.clone(), num(&format!("{group}.{key}"), v)));
        }
    }
    out
}

fn camel(parts: &[&str]) -> String {
    let mut out = String::new();
    for (i, word) in parts.iter().flat_map(|p| p.split('_')).enumerate() {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            if i == 0 {
                out.push(first.to_ascii_lowercase());
            } else {
                out.push(first.to_ascii_uppercase());
            }
            out.extend(chars);
        }
    }
    out
}

fn real(f: f64) -> String {
    if f.fract() == 0.0 {
        format!("{f:.1}")
    } else {
        format!("{f}")
    }
}

/// The block for a QML theme, which has a `dark` property of its own.
fn qml_block(spec: &toml::Table, target: Target) -> String {
    let mut out = format!(
        "    {BEGIN}: written from style/spec.toml by `make style-spec`. Do not edit\n    \
         // here: change the spec, which the window, the bar and Qt share.\n"
    );
    for (group, key, n) in numbers(spec, target) {
        let name = camel(&["spec", &group, &key]);
        let line = match n {
            Num::Int(i) => format!("readonly property int {name}: {i}"),
            Num::Real(f) => format!("readonly property real {name}: {}", real(f)),
            Num::Pair(d, l) => {
                format!("readonly property real {name}: dark ? {} : {}", real(d), real(l))
            }
        };
        out.push_str(&format!("    {line}\n"));
    }
    out.push_str(&format!("    {END}\n"));
    out
}

fn qt_header(spec: &toml::Table) -> String {
    let mut out = String::from(
        "// Written from style/spec.toml by `make style-spec`. Do not edit here:\n\
         // change the spec, which hyprcustard's window, its bar and this style share.\n\
         \n\
         #pragma once\n\
         \n\
         #include <QtGlobal>\n\
         \n\
         namespace spec {\n\
         \n\
         // A value on a dark background and on a light one.\n\
         struct Pair {\n    \
         qreal onDark;\n    \
         qreal onLight;\n    \
         constexpr qreal operator()(bool dark) const { return dark ? onDark : onLight; }\n\
         };\n\
         \n",
    );
    for (group, key, n) in numbers(spec, Target::Qt) {
        let name = camel(&[&group, &key]);
        out.push_str(&match n {
            Num::Int(i) => format!("constexpr int {name} = {i};\n"),
            Num::Real(f) => format!("constexpr qreal {name} = {};\n", real(f)),
            Num::Pair(d, l) => format!("constexpr Pair {name}{{{}, {}}};\n", real(d), real(l)),
        });
    }
    out.push_str("\n} // namespace spec\n");
    out
}

/// FSC's panel is drawn in Rust: the numbers its window (`app`) has, as
/// constants.
fn fsc_rust(spec: &toml::Table) -> String {
    let mut out = String::from(
        "//! HyprCustard's styles in numbers, written from its style/spec.toml by its\n\
         //! `make style-spec FSC=<this repo>`. Do not edit here. A pair is the value\n\
         //! on a dark background and on a light one.\n\
         \n\
         #![allow(dead_code)]\n\
         \n",
    );
    for (group, key, n) in numbers(spec, Target::App) {
        let name = format!("{group}_{key}").to_uppercase();
        out.push_str(&match n {
            Num::Int(i) => format!("pub const {name}: f64 = {i}.0;\n"),
            Num::Real(f) => format!("pub const {name}: f64 = {};\n", real(f)),
            Num::Pair(d, l) => {
                format!("pub const {name}: (f64, f64) = ({}, {});\n", real(d), real(l))
            }
        });
    }
    out
}

/// The panel's constants as FSC should have them.
pub(crate) fn fsc_panel() -> String {
    let text = std::fs::read_to_string(repo().join("style/spec.toml")).unwrap();
    fsc_rust(&text.parse().expect("style/spec.toml parses"))
}

/// What the spec writes in a checkout of FSC, whose popup is drawn in the
/// same styles: its QML's block, its panel's constants, and the shader. It
/// carries its own copy, so it builds and runs without hyprcustard.
pub(crate) fn fsc_outputs(root: &Path) -> Vec<(PathBuf, String)> {
    let text = std::fs::read_to_string(repo().join("style/spec.toml")).unwrap();
    let spec: toml::Table = text.parse().expect("style/spec.toml parses");
    let look = root.join("crates/fsc-app/qml/Look.qml");
    let have = std::fs::read_to_string(&look).unwrap_or_else(|e| panic!("{look:?}: {e}"));
    let shader = std::fs::read_to_string(repo().join("crates/custard-gui/shaders/neu.frag"));
    vec![
        (look.clone(), splice(&look, &have, &qml_block(&spec, Target::App))),
        (root.join("crates/fsc-app/src/draw/spec.rs"), fsc_rust(&spec)),
        (root.join("crates/fsc-app/shaders/neu.frag"), shader.unwrap()),
    ]
}

/// `text` with its block between the markers replaced by `block`.
fn splice(path: &Path, text: &str, block: &str) -> String {
    let begin = text
        .find(&format!("    {BEGIN}"))
        .unwrap_or_else(|| panic!("{} has no `{BEGIN}` line", path.display()));
    let end_at = text[begin..]
        .find(&format!("    {END}\n"))
        .unwrap_or_else(|| panic!("{} has no `{END}` line", path.display()))
        + begin;
    let end = end_at + format!("    {END}\n").len();
    format!("{}{}{}", &text[..begin], block, &text[end..])
}

/// Every file the spec writes, as it should now read.
fn outputs() -> Vec<(PathBuf, String)> {
    let root = repo();
    let text = std::fs::read_to_string(root.join("style/spec.toml")).unwrap();
    let spec: toml::Table = text.parse().expect("style/spec.toml parses");
    let mut out = Vec::new();
    for (target, rel) in [
        (Target::App, "crates/custard-gui/qml/Theme.qml"),
        (Target::Bar, "crates/custard-core/bar/Theme.qml"),
    ] {
        let path = root.join(rel);
        let have = std::fs::read_to_string(&path).unwrap();
        out.push((path.clone(), splice(&path, &have, &qml_block(&spec, target))));
    }
    out.push((root.join("qtstyle/spec.h"), qt_header(&spec)));
    out
}

#[test]
fn the_style_spec_is_written_out_everywhere() {
    let write = std::env::var_os("CUSTARD_SPEC_WRITE").is_some();
    let mut stale = Vec::new();
    // A checkout of FSC is written only where it is named: someone may be
    // working in it.
    let fsc = std::env::var_os("CUSTARD_SPEC_FSC").filter(|f| write && !f.is_empty());
    let theirs = fsc.map(|f| fsc_outputs(Path::new(&f))).unwrap_or_default();
    for (path, want) in outputs().into_iter().chain(theirs) {
        let have = std::fs::read_to_string(&path).unwrap_or_default();
        if have != want {
            if write {
                std::fs::write(&path, &want).unwrap();
            } else {
                stale.push(path.display().to_string());
            }
        }
    }
    assert!(stale.is_empty(), "not what style/spec.toml makes: {stale:?}; run `make style-spec`");
}

#[test]
fn the_bar_ships_the_windows_own_shape_shader() {
    let root = repo();
    let app = std::fs::read(root.join("crates/custard-gui/shaders/neu.frag.qsb")).unwrap();
    let bar = std::fs::read(root.join("crates/custard-core/bar/neu.frag.qsb")).unwrap();
    assert!(app == bar, "the bar's neu.frag.qsb is not the window's: run `make shaders`");
}

#[test]
fn a_target_table_overrides_only_that_target() {
    let spec: toml::Table =
        "[g]\na = [0.5, 1.0]\nb = 0.9\n[g.qt]\nb = 1.0\nc = 2\n".parse().unwrap();
    let app = numbers(&spec, Target::App);
    let qt = numbers(&spec, Target::Qt);
    assert_eq!(app.iter().find(|n| n.1 == "b").unwrap().2, Num::Real(0.9));
    assert_eq!(qt.iter().find(|n| n.1 == "b").unwrap().2, Num::Real(1.0));
    assert!(qt.iter().any(|n| n.1 == "c") && !app.iter().any(|n| n.1 == "c"));
    assert_eq!(camel(&["spec", "neu", "shadow_dark_shade"]), "specNeuShadowDarkShade");
    assert!(qml_block(&spec, Target::App).contains("specGA: dark ? 0.5 : 1.0"));
    assert!(qt_header(&spec).contains("constexpr Pair gA{0.5, 1.0};"));
}
