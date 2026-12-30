//! The Max for Live devices of Kumi's panel, which show the page `kumi --panel` writes at a fixed path beside its endpoint
//! file. Max can't read JSON and the port and token are new every run, so a device doesn't carry the server's address: it
//! carries the page's own, which never changes, and the page sends the browser on to the server the run that wrote it
//! started.
//!
//! There are two. **Kumi Panel** has a button that opens the panel in a window of its own, which the producer puts beside
//! Live and makes as tall as they like: the way to use Kumi in Live. **Kumi Panel Strip** is one `jweb` box across the
//! device's face, for where a window isn't wanted. Kumi serves one panel at a time, so only one of them can be connected.
//!
//! Both are Max Audio Effects: the panel is a face, not a sound, and an audio effect goes on the track the producer
//! already works on. They're built through the device builder ([`crate::devices`]), so a patcher is laid out by Kumi's own
//! layout and checked against Kumi's standard before it's written: a machine's own Max needn't be learned first, because
//! the objects in them are ones Kumi knows of its own ([`KNOWN`]).
//!
//! What they don't do: read `ui.json` (Max has no JSON), hold a port or token (they'd be this machine's and this run's,
//! not the producer's), or show anything of their own where the page is missing (the embedded browser says so).

use super::devices::amxd::{device_patcher, encode_amxd, DevicePatcherOptions, DeviceType, Line, PatchBox};
use super::devices::patch::check::check_with;
use super::devices::patch::reference::{atoms, Count, Object, Reference};
use super::devices::patch::standard::{standard, Level};
use super::devices::patch::{NoFiles, Patcher};
use super::devices::tool::kind_folder;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use url::Url;

/// The strip's width: the panel is built for a 360-pixel device strip.
pub const STRIP_WIDTH: f64 = 360.0;
/// The strip's height: what Live shows of a device.
pub const STRIP_HEIGHT: f64 = 169.0;
/// The width of the face with the buttons that open the window.
const FACE_WIDTH: f64 = 220.0;
/// Where the window is on the screen when it first opens, and its size: left, top, width, height.
const WINDOW: [i64; 4] = [40, 90, 400, 760];
/// The least the browser is made as it follows the window's size, so no reading of that size can make it vanish.
const LEAST: i64 = 240;

/// A device that shows the panel inside Live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelDevice {
    /// Kumi Panel: a button that opens the panel in a window of its own.
    Window,
    /// Kumi Panel Strip: the panel across the device's face.
    Strip,
}

impl PanelDevice {
    /// Both, the main one first.
    pub const ALL: [PanelDevice; 2] = [PanelDevice::Window, PanelDevice::Strip];

    /// The device's name, in Live's Browser and on its title bar.
    pub fn name(self) -> &'static str {
        match self {
            PanelDevice::Window => "Kumi Panel",
            PanelDevice::Strip => "Kumi Panel Strip",
        }
    }

    /// What the device is, in Live's Info View.
    fn about(self) -> &'static str {
        match self {
            PanelDevice::Window => {
                "Kumi's panel in a window of its own: the chat, each change as an action row with Undo. Open Kumi opens the \
                 window or brings it to the front. The panel loads by itself once Kumi serves it (`kumi --panel`, or /panel in \
                 Kumi): if it ever doesn't, Reload loads it again. Only one panel can be connected at a time."
            }
            PanelDevice::Strip => {
                "Kumi's panel inside Live: the chat, each change as an action row with Undo. The panel loads by \
                 itself once Kumi serves it (`kumi --panel`, or /panel in Kumi); until then it says Waiting for Kumi. Only one \
                 panel can be connected at a time."
            }
        }
    }

    /// The device's patcher, showing `page`. It's checked before it's handed back, the window's patcher with it, so a
    /// device that breaks Kumi's standard is refused with the rules it breaks rather than written out, and so is one
    /// whose page has no address.
    pub fn patcher(self, page: &Path) -> Result<Value, Vec<String>> {
        let address = address(page).map_err(|why| vec![why])?;
        let (width, boxes, lines) = match self {
            PanelDevice::Window => window_device(&address),
            PanelDevice::Strip => strip_device(&address),
        };
        let boxes = boxes.into_iter().map(PatchBox::new).collect();
        held_to_the_standard(device_patcher(
            DeviceType::AudioEffect,
            DevicePatcherOptions { title: self.name().into(), description: self.about().into(), width, boxes, lines },
        ))
    }

    /// The device's file (`.amxd`), as Live reads it, from the page the producer's Kumi will write.
    pub fn file(self, page: &Path) -> Result<Vec<u8>, Vec<String>> {
        Ok(encode_amxd(DeviceType::AudioEffect, &self.patcher(page)?))
    }
}

/// The folder in the producer's User Library Live lists the devices under, as a producer reads it: Kumi's own folder,
/// where Kumi Ears and every device Kumi builds for Live go. Live's Browser names it with the other side's slash.
pub fn library_folder() -> String {
    format!("Kumi/{}", kind_folder(DeviceType::AudioEffect))
}

/// Where in `user_library` (the producer's own, which Live writes its place down for) the devices go.
pub fn in_library(user_library: &Path) -> PathBuf {
    user_library.join("Kumi").join(kind_folder(DeviceType::AudioEffect))
}

/// `page`'s address (`file:///Users/…`), or why it has none. `jweb` takes a bare path for a website: Live 12 looked
/// `/Users/…` up as a server called "users". A file address escapes spaces, quotes and backslashes, so Max reads it as
/// one argument unquoted; the comma, semicolon and dollar it leaves are escaped here, as Max can read them its own way
/// (and always does in a message box: a comma ends a message, a semicolon sends it elsewhere, a dollar is filled in).
fn address(page: &Path) -> Result<String, String> {
    match Url::from_file_path(page) {
        Ok(address) => Ok(address.as_str().replace(',', "%2C").replace(';', "%3B").replace('$', "%24")),
        Err(()) => Err(format!(
            "The panel's page would be at \"{}\", which isn't a full path, so Live couldn't find it. Set KUMI_HOME to a folder's full path, or unset it to use .kumi in your home folder.",
            page.display()
        )),
    }
}

/// `document`, or every rule of Kumi's standard it breaks at Warn or above, in the window's patcher too.
fn held_to_the_standard(document: Value) -> Result<Value, Vec<String>> {
    let report = check_with(&Patcher::read(&document, &NoFiles), standard(), Some(&KNOWN));
    let broken: Vec<String> = report.at_least(Level::Warn).map(ToString::to_string).collect();
    if broken.is_empty() {
        Ok(document)
    } else {
        Err(broken)
    }
}

/// Max's objects the devices use, with the inlets and outlets Max gives them, so the devices are checked the same on a
/// machine whose Max isn't learned (`jweb` every reference knows). Each is as its page says,
/// `docs.cycling74.com/reference/<object>`; where a page doesn't count them (closebang's and thispatcher's inlet, zl.change's
/// two, maximum's second outlet, route's inlet for each argument) it's as Max 6 to 9 save them in patchers.
static KNOWN: LazyLock<Reference> = LazyLock::new(|| {
    let fixed = |count| Count::Fixed { count };
    let each_argument = |plus| Count::Arguments { plus, bare: 2 };
    let objects = [
        ("closebang", fixed(1), fixed(1), vec!["bang"]),
        ("delay", fixed(2), fixed(1), vec!["bang"]),
        ("expr", Count::Variables { bare: 1 }, fixed(1), vec![""]),
        ("maximum", fixed(2), fixed(2), vec!["int", "int"]),
        ("metro", fixed(2), fixed(1), vec!["bang"]),
        ("onebang", fixed(2), fixed(2), vec!["bang", "bang"]),
        ("pack", each_argument(0), fixed(1), vec![""]),
        // A [p] has the inlets and outlets inside it, whatever is said here.
        ("patcher", fixed(0), fixed(0), vec![]),
        ("pcontrol", fixed(1), fixed(1), vec![""]),
        ("route", each_argument(1), each_argument(1), vec![""]),
        ("thispatcher", fixed(1), fixed(2), vec!["", ""]),
        ("trigger", fixed(1), each_argument(0), vec![""]),
        ("zl.change", fixed(2), fixed(2), vec!["", ""]),
    ];
    let known = |inlets, outlets, types: Vec<&str>| Object {
        module: "max".into(),
        inlets,
        outlets,
        outlet_types: types.into_iter().map(String::from).collect(),
        seen: 1,
        held: vec![0, 1, 2],
        ..Object::default()
    };
    Reference {
        objects: objects.into_iter().map(|(class, inlets, outlets, types)| (class.to_string(), known(inlets, outlets, types))).collect(),
        ..Reference::default()
    }
});

/// One of Max's objects by its text, with the ports [`KNOWN`] gives it. One it doesn't know gets none, and the check
/// then refuses the device.
fn object(id: &str, text: &str) -> Value {
    let mut item = json!({ "id": id, "maxclass": "newobj", "text": text, "patching_rect": [40.0, 40.0, wide(text), 22.0] });
    if let Some(mut ports) = KNOWN.ports(text) {
        // What each of a trigger's outlets sends is its argument's to say.
        if let [class, arguments @ ..] = atoms(text).as_slice() {
            if class == "t" {
                ports.outlet_types = arguments
                    .iter()
                    .map(|sends| {
                        match sends.as_str() {
                            "b" => "bang",
                            "l" => "",
                            _ => "int",
                        }
                        .into()
                    })
                    .collect();
            }
        }
        item["numinlets"] = json!(ports.inlets);
        item["numoutlets"] = json!(ports.outlets);
        item["outlettype"] = json!(ports.outlet_types);
    }
    item
}

fn message(id: &str, text: &str) -> Value {
    json!({ "id": id, "maxclass": "message", "text": text, "numinlets": 2, "numoutlets": 1, "outlettype": [""], "patching_rect": [40.0, 40.0, wide(text), 22.0] })
}

/// About how wide a box with this text is in the patcher.
fn wide(text: &str) -> f64 {
    20.0 + text.len() as f64 * 6.0
}

/// The browser, across a face `width` by `height`.
fn browser(id: &str, varname: &str, text: String, width: f64, height: f64) -> Value {
    let mut item = object(id, &text);
    item["varname"] = json!(varname);
    item["presentation"] = json!(1);
    item["presentation_rect"] = json!([0.0, 0.0, width, height]);
    item["patching_rect"] = json!([20.0, 20.0, width, height]);
    item
}

type Made = (f64, Vec<Value>, Vec<Line>);

/// The strip: the browser box across the face.
fn strip_device(address: &str) -> Made {
    (STRIP_WIDTH, vec![browser("obj-panel", "kumi-panel", format!("jweb @url {address}"), STRIP_WIDTH, STRIP_HEIGHT)], vec![])
}

/// The device whose window is the panel: its face is a button that opens the window and one that loads the page again.
fn window_device(address: &str) -> Made {
    let button = |id: &str, text: &str, y: f64, height: f64| {
        // Not a Live parameter: nothing to automate, and nothing Live restores when a Set opens, which could press it.
        json!({ "id": id, "varname": id, "maxclass": "live.text", "parameter_enable": 0, "mode": 0, "text": text, "texton": text,
            "numinlets": 1, "numoutlets": 2, "outlettype": ["", ""], "presentation": 1, "presentation_rect": [10.0, y, FACE_WIDTH - 20.0, height],
            "patching_rect": [40.0, 40.0, 80.0, 20.0] })
    };
    let boxes = vec![
        json!({ "id": "about", "varname": "about", "maxclass": "live.comment", "text": "Kumi's panel, in a window of its own", "numinlets": 1, "numoutlets": 0,
            "presentation": 1, "presentation_rect": [10.0, 14.0, FACE_WIDTH - 20.0, 18.0], "patching_rect": [40.0, 40.0, FACE_WIDTH - 20.0, 18.0] }),
        button("open", "Open Kumi", 44.0, 44.0),
        button("reload", "Reload", 98.0, 24.0),
        object("order", "t b b b"),
        message("say-open", "open"),
        object("control", "pcontrol"),
        message("read", &format!("read {address}")),
        json!({ "id": "kumi-window", "varname": "kumi-window", "maxclass": "newobj", "text": "p Kumi", "numinlets": 4, "numoutlets": 0,
            "patching_rect": [40.0, 40.0, 160.0, 22.0], "patcher": window(address) }),
    ];
    let lines = vec![
        Line::new("open", 0, "order", 0),
        // Right to left: the window's flags, then it opens, then what needs it open.
        Line::new("order", 2, "kumi-window", 1),
        Line::new("order", 1, "say-open", 0),
        Line::new("say-open", 0, "control", 0),
        Line::new("control", 0, "kumi-window", 0),
        Line::new("order", 0, "kumi-window", 2),
        Line::new("reload", 0, "read", 0),
        Line::new("read", 0, "kumi-window", 3),
    ];
    (FACE_WIDTH, boxes, lines)
}

/// The window's patcher: the browser, and what sets the window up. The messages and their order are the ones
/// Live 12 on macOS was tried with (a window that stays in front, follows a resize and reopens where it was, and no key
/// typed in the panel reaching Live), so change them only with another try in Live.
fn window(address: &str) -> Value {
    let [left, top, width, height] = WINDOW;
    let inlet = |id: &str, index: usize, comment: &str| {
        json!({ "id": id, "maxclass": "inlet", "index": index, "comment": comment, "numinlets": 0, "numoutlets": 1, "outlettype": [""],
            "patching_rect": [40.0 + 200.0 * index as f64, 20.0, 30.0, 30.0] })
    };
    let boxes = vec![
        inlet("in-open", 1, "pcontrol: opens this window"),
        inlet("in-setup", 2, "bang before it opens: the window's flags"),
        inlet("in-shown", 3, "bang once it's open: front, title, topmost, follow its size"),
        inlet("in-page", 4, "read <url>: load the page again"),
        // Drawn offscreen (0): drawn onscreen, a browser in Live on macOS passes every key typed in it to Live as well.
        browser("web", "kumi-web", format!("jweb @url {address} @rendermode 0"), width as f64, height as f64),
        // Before it opens: its first place and size once, so it reopens where the producer left it, then its flags. They're
        // sent on a press alone, never on load: setting them opens the window.
        object("setup", "t b b"),
        object("first", "onebang 1"),
        message("size", &format!("window size {left} {top} {} {}", left + width, top + height)),
        message("flags", "window flags float, window flags grow, window flags close, window exec"),
        // Once it's open. topmost works only on a window that has been shown.
        object("shown", "t 1 b b"),
        message("front", "front, title Kumi"),
        object("wait", "delay 500"),
        message("topmost", "topmost 1"),
        object("window", "thispatcher"),
        // While it's open the browser takes the window's size; closing it stops the looking.
        object("closed", "closebang"),
        message("stop", "0"),
        object("look", "metro 250"),
        message("ask", "window getsize"),
        object("asked", "thispatcher"),
        object("is-window", "route window"),
        object("is-size", "route size"),
        object("rect", "t l l"),
        object("width", "expr $i3 - $i1"),
        object("height", "expr $i4 - $i2"),
        object("least-width", &format!("maximum {LEAST}")),
        object("least-height", &format!("maximum {LEAST}")),
        object("both", &format!("pack {width} {height}")),
        object("changed", "zl.change"),
        message("fit", "script sendbox kumi-web presentation_rect 0 0 $1 $2"),
        object("sizer", "thispatcher"),
    ];
    let lines = vec![
        Line::new("in-setup", 0, "setup", 0),
        Line::new("setup", 1, "first", 0),
        Line::new("first", 0, "size", 0),
        Line::new("size", 0, "window", 0),
        Line::new("setup", 0, "flags", 0),
        Line::new("flags", 0, "window", 0),
        Line::new("in-shown", 0, "shown", 0),
        Line::new("shown", 2, "front", 0),
        Line::new("front", 0, "window", 0),
        Line::new("shown", 1, "wait", 0),
        Line::new("wait", 0, "topmost", 0),
        Line::new("topmost", 0, "window", 0),
        Line::new("shown", 0, "look", 0),
        Line::new("closed", 0, "stop", 0),
        Line::new("stop", 0, "look", 0),
        Line::new("look", 0, "ask", 0),
        Line::new("ask", 0, "asked", 0),
        Line::new("asked", 0, "is-window", 0),
        Line::new("is-window", 0, "is-size", 0),
        Line::new("is-size", 0, "rect", 0),
        Line::new("rect", 1, "height", 0),
        Line::new("height", 0, "least-height", 0),
        Line::new("least-height", 0, "both", 1),
        Line::new("rect", 0, "width", 0),
        Line::new("width", 0, "least-width", 0),
        Line::new("least-width", 0, "both", 0),
        Line::new("both", 0, "changed", 0),
        Line::new("changed", 0, "fit", 0),
        Line::new("fit", 0, "sizer", 0),
        Line::new("in-page", 0, "web", 0),
    ];
    json!({
        "fileversion": 1,
        "appversion": { "major": 9, "minor": 1, "revision": 5, "architecture": "x64", "modernui": 1 },
        "classnamespace": "box",
        "rect": [left as f64, top as f64, width as f64, height as f64],
        "title": "Kumi",
        "openinpresentation": 1,
        "toolbarvisible": 0,
        "enablehscroll": 0,
        "enablevscroll": 0,
        "default_fontsize": 10.0,
        "gridsize": [8.0, 8.0],
        "boxes": boxes.into_iter().map(PatchBox::new).collect::<Vec<_>>(),
        "lines": lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Kumi Panel device with `change` made to it, held to the standard: what it's refused for.
    fn refused(change: impl FnOnce(&mut Vec<Value>, &mut Vec<Line>)) -> Vec<String> {
        let (width, mut boxes, mut lines) = window_device("file:///Users/producer/.kumi/panel.html");
        change(&mut boxes, &mut lines);
        let options = DevicePatcherOptions {
            title: "Broken".into(),
            description: String::new(),
            width,
            boxes: boxes.into_iter().map(PatchBox::new).collect(),
            lines,
        };
        held_to_the_standard(device_patcher(DeviceType::AudioEffect, options)).err().unwrap_or_default()
    }

    /// The patcher in the window, of the device's boxes.
    fn inside(boxes: &mut [Value]) -> &mut Value {
        &mut boxes.iter_mut().find(|item| item["id"] == "kumi-window").unwrap()["patcher"]
    }

    #[test]
    fn a_device_that_breaks_the_standard_is_refused_with_the_rule_it_breaks() {
        assert_eq!(refused(|_, _| ()), Vec::<String>::new(), "as it is, it breaks none");
        // A cord to an inlet the window hasn't got.
        let said = refused(|_, lines| lines.push(Line::new("read", 0, "kumi-window", 4)));
        assert!(said.len() == 1 && said[0].starts_with("patch.no-such-port: a cord enters inlet 4 of [p Kumi]"), "{said:?}");
        // And in the window: a cord to an inlet the browser hasn't got, then an object Max hasn't got.
        let said = refused(|boxes, _| inside(boxes)["lines"].as_array_mut().unwrap().push(json!(Line::new("in-page", 0, "web", 1))));
        assert!(said.len() == 1 && said[0].starts_with("patch.no-such-port (in [p Kumi]): a cord enters inlet 1 of [jweb"), "{said:?}");
        let said =
            refused(|boxes, _| inside(boxes)["boxes"].as_array_mut().unwrap().push(json!(PatchBox::new(object("typo", "thispatchr")))));
        assert!(said.len() == 1 && said[0].starts_with("patch.unknown-object (in [p Kumi]): [thispatchr]"), "{said:?}");
        // A button past the width Live shows.
        let said = refused(|boxes, _| {
            boxes.iter_mut().find(|item| item["id"] == "open").unwrap()["presentation_rect"] = json!([200.0, 44.0, 200.0, 44.0])
        });
        assert!(said.len() == 1 && said[0].starts_with("face.past-device-width"), "{said:?}");
    }
}
