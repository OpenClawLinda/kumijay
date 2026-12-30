//! The two devices of Kumi's panel (`kumi panel device`): Kumi Panel, whose button opens the panel in a window of its own,
//! and Kumi Panel Strip, one `jweb` box across the face. Both read the page Kumi writes at a fixed path, and both are
//! assembled by the device builder and held to its standard before they're written.
use kumi_daw_ableton::devices::amxd::{decode_amxd, encode_amxd, DeviceType};
use kumi_daw_ableton::devices::face::hidden_by_panels;
use kumi_daw_ableton::devices::patch::check::{check, check_with, HIDDEN_BY_PANEL, PAST_DEVICE_WIDTH};
use kumi_daw_ableton::devices::patch::reference::{atoms, Reference};
use kumi_daw_ableton::devices::patch::standard::{standard, Level};
use kumi_daw_ableton::devices::patch::{NoFiles, Patcher};
use kumi_daw_ableton::panel_device::{self, PanelDevice};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// The page in a producer's Kumi home, as their own Kumi names it for the device, and the address the device opens.
#[cfg(not(windows))]
const PAGE: (&str, &str) = ("/Users/producer/.kumi/panel.html", "file:///Users/producer/.kumi/panel.html");
#[cfg(windows)]
const PAGE: (&str, &str) = (r"C:\Users\producer\.kumi\panel.html", "file:///C:/Users/producer/.kumi/panel.html");

fn page() -> &'static Path {
    Path::new(PAGE.0)
}

/// The patcher of `device` as Live reads it: out of the file Kumi writes, not out of the builder's hands.
fn read(device: PanelDevice, page: &str) -> Value {
    let bytes = device.file(Path::new(page)).unwrap_or_else(|broken| panic!("{device:?}, {page}: {broken:?}"));
    let file = decode_amxd(&bytes).expect("Live reads a device Kumi built");
    assert_eq!(file.kind, DeviceType::AudioEffect, "a face, not a sound: an audio effect goes on the producer's track");
    file.patcher["patcher"].clone()
}

fn boxes(patcher: &Value) -> impl Iterator<Item = &Value> {
    patcher["boxes"].as_array().unwrap().iter().map(|item| &item["box"])
}

fn named<'a>(patcher: &'a Value, id: &str) -> &'a Value {
    boxes(patcher).find(|item| item["id"] == id).unwrap_or_else(|| panic!("no box {id}"))
}

/// The patcher inside the Kumi Panel device's window.
fn window(face: &Value) -> &Value {
    &named(face, "kumi-window")["patcher"]
}

fn cords(patcher: &Value) -> BTreeSet<String> {
    let lines = patcher["lines"].as_array().unwrap().iter().map(|line| &line["patchline"]);
    lines
        .map(|line| {
            let end = |end: &str| format!("{}:{}", line[end][0].as_str().unwrap(), line[end][1]);
            format!("{} > {}", end("source"), end("destination"))
        })
        .collect()
}

/// The boxes no cord enters: what a patcher's messages can start from.
fn starts(patcher: &Value) -> BTreeSet<String> {
    let entered: BTreeSet<String> =
        cords(patcher).iter().map(|cord| cord.split(" > ").nth(1).unwrap().split(':').next().unwrap().to_string()).collect();
    boxes(patcher).map(|item| item["id"].as_str().unwrap().to_string()).filter(|id| !entered.contains(id)).collect()
}

/// Every box a message from `start` can reach.
fn reached(patcher: &Value, start: &str) -> BTreeSet<String> {
    let cords = cords(patcher);
    let mut seen = BTreeSet::new();
    let mut next = vec![start.to_string()];
    while let Some(id) = next.pop() {
        for to in cords.iter().filter_map(|cord| cord.strip_prefix(&format!("{id}:"))) {
            let to = to.split(" > ").nth(1).unwrap().split(':').next().unwrap().to_string();
            if seen.insert(to.clone()) {
                next.push(to);
            }
        }
    }
    seen
}

#[test]
fn there_are_two_devices_each_with_its_own_name_and_both_pass_kumis_standard() {
    assert_eq!(PanelDevice::ALL.map(PanelDevice::name), ["Kumi Panel", "Kumi Panel Strip"], "the window is the main one");
    for device in PanelDevice::ALL {
        let patcher = read(device, PAGE.0);
        assert_eq!(patcher["title"], device.name());
        let about = patcher["description"].as_str().unwrap();
        assert!(about.contains("Kumi's panel") && about.contains("Only one panel can be connected at a time"), "{device:?}: {about}");
        // The page finds Kumi by itself (kumi's serve/ui/waiting.html): Reload is for when it can't.
        assert!(!about.contains("press it if Kumi started") && !about.contains("the browser says so"), "{device:?}: {about}");
        // Kumi Panel Strip has no words of its own beside the page, so it says what the page shows meanwhile.
        assert!(device == PanelDevice::Window || about.contains("Waiting for Kumi"), "{device:?}: {about}");
        // patcher() refuses a device that breaks the standard with what it knows of the objects; these need no object known.
        let document = device.patcher(page()).expect("the device passes Kumi's own checks");
        let report = check(&Patcher::read(&document, &NoFiles));
        assert!(report.findings.is_empty(), "{device:?}: {:?}", report.findings);
        assert!(hidden_by_panels(&document).is_empty());
        // The patcher Max would save is the patcher Kumi assembled: read and written back, nothing moves.
        let bytes = device.file(page()).unwrap();
        let file = decode_amxd(&bytes).unwrap();
        assert_eq!(Patcher::read(&file.patcher, &NoFiles).to_document(), file.patcher, "{device:?} round-trips unaltered");
        assert_eq!(bytes, encode_amxd(DeviceType::AudioEffect, &document), "the file is Live's container around that patcher");
    }
}

#[test]
fn the_strip_is_one_browser_box_across_the_face_opening_the_page_as_a_file_address() {
    let patcher = read(PanelDevice::Strip, PAGE.0);
    // One box on the face, and it is the browser.
    assert_eq!(boxes(&patcher).count(), 1, "the whole face is the panel");
    let browser = boxes(&patcher).next().unwrap();
    assert_eq!(browser["maxclass"], "newobj");
    assert_eq!(browser["presentation"], 1, "it is on the face, not hidden in the patcher");
    // A bare path isn't an address to jweb: it looks "/Users/…" up as a website called "users" (seen in Live 12).
    assert_eq!(browser["text"], format!("jweb @url {}", PAGE.1), "the page's file address, and nothing about this run");
    assert_eq!((browser["numinlets"].clone(), browser["numoutlets"].clone()), (json!(1), json!(1)));
    // A positive rect across the face, inside the width Live shows.
    let rect: Vec<f64> = browser["presentation_rect"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    assert_eq!(rect, [0.0, 0.0, panel_device::STRIP_WIDTH, panel_device::STRIP_HEIGHT]);
    assert_eq!(rect, [0.0, 0.0, 360.0, 169.0], "as it was when it was the only device");
    assert_eq!(patcher["devicewidth"].as_f64().unwrap(), panel_device::STRIP_WIDTH, "the device is as wide as its face's box");
}

#[test]
fn the_strip_passes_the_face_checks_a_producers_own_device_has_to() {
    let patcher = PanelDevice::Strip.patcher(page()).expect("the strip passes Kumi's own checks");
    // Kumi's standard for Max patchers, with what it knows of Max's objects: no rule is broken at all.
    let report = check_with(&Patcher::read(&patcher, &NoFiles), standard(), Some(&Reference::default()));
    let broken: Vec<String> = report.at_least(Level::Warn).map(ToString::to_string).collect();
    assert!(broken.is_empty(), "the strip breaks {} rules:\n{}", broken.len(), broken.join("\n"));
    // The face rules by name: a jweb hides nothing, and the box is not past the device's width.
    assert_eq!(report.looked_at.get(HIDDEN_BY_PANEL).copied(), Some(0), "no panel on the face: {:?}", report.findings);
    assert_eq!(report.looked_at.get(PAST_DEVICE_WIDTH).copied(), Some(1), "the one box on the face is looked at: {:?}", report.findings);
}

#[test]
fn the_window_devices_face_is_two_buttons_and_a_line_saying_what_it_is() {
    let face = read(PanelDevice::Window, PAGE.0);
    let shown: Vec<(&str, &str)> = boxes(&face)
        .filter(|item| item["presentation"] == 1)
        .map(|item| (item["maxclass"].as_str().unwrap(), item["text"].as_str().unwrap()))
        .collect();
    assert_eq!(shown, [("live.comment", "Kumi's panel, in a window of its own"), ("live.text", "Open Kumi"), ("live.text", "Reload")]);
    // What each cord carries, in the order the trigger sends it: right to left.
    let text = |id: &str| named(&face, id)["text"].as_str().unwrap().to_string();
    assert_eq!(text("order"), "t b b b");
    assert_eq!((text("say-open"), text("control")), ("open".into(), "pcontrol".into()));
    assert_eq!(text("read"), format!("read {}", PAGE.1));
    assert_eq!(text("kumi-window"), "p Kumi");
    let expected = [
        "open:0 > order:0",
        "order:2 > kumi-window:1", // first the window's flags,
        "order:1 > say-open:0",    // then it opens,
        "say-open:0 > control:0",
        "control:0 > kumi-window:0",
        "order:0 > kumi-window:2", // then what needs it open.
        "reload:0 > read:0",
        "read:0 > kumi-window:3",
    ];
    assert_eq!(cords(&face), expected.map(String::from).into());
}

#[test]
fn the_window_holds_the_panel_alone_and_the_messages_proved_in_live() {
    let face = read(PanelDevice::Window, PAGE.0);
    let window = window(&face);
    // What the window shows: the browser, all of it, with none of Max's bars.
    let shown: Vec<&Value> = boxes(window).filter(|item| item["presentation"] == 1).collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0]["text"], format!("jweb @url {} @rendermode 0", PAGE.1));
    assert_eq!((&shown[0]["varname"], &shown[0]["presentation_rect"]), (&json!("kumi-web"), &json!([0, 0, 400, 760])));
    assert_eq!((&window["title"], &window["rect"]), (&json!("Kumi"), &json!([40, 90, 400, 760])));
    for (field, value) in [("openinpresentation", 1), ("toolbarvisible", 0), ("enablehscroll", 0), ("enablevscroll", 0)] {
        assert_eq!(window[field], value, "{field}");
    }
    // Every box but the browser, with the ports Max gives it.
    let ports = |item: &Value| (item["numinlets"].as_u64().unwrap(), item["numoutlets"].as_u64().unwrap());
    let texts: BTreeSet<(String, String, (u64, u64))> = boxes(window)
        .filter(|item| item["maxclass"] != "inlet" && item["id"] != "web")
        .map(|item| (item["id"].as_str().unwrap().into(), item["text"].as_str().unwrap().into(), ports(item)))
        .collect();
    let expected = [
        ("setup", "t b b", (1, 2)),
        ("first", "onebang 1", (2, 2)),
        ("size", "window size 40 90 440 850", (2, 1)),
        ("flags", "window flags float, window flags grow, window flags close, window exec", (2, 1)),
        ("shown", "t 1 b b", (1, 3)),
        ("front", "front, title Kumi", (2, 1)),
        ("wait", "delay 500", (2, 1)),
        ("topmost", "topmost 1", (2, 1)),
        ("window", "thispatcher", (1, 2)),
        ("closed", "closebang", (1, 1)),
        ("stop", "0", (2, 1)),
        ("look", "metro 250", (2, 1)),
        ("ask", "window getsize", (2, 1)),
        ("asked", "thispatcher", (1, 2)),
        ("is-window", "route window", (2, 2)),
        ("is-size", "route size", (2, 2)),
        ("rect", "t l l", (1, 2)),
        ("width", "expr $i3 - $i1", (3, 1)),
        ("height", "expr $i4 - $i2", (4, 1)),
        ("least-width", "maximum 240", (2, 2)),
        ("least-height", "maximum 240", (2, 2)),
        ("both", "pack 400 760", (2, 1)),
        ("changed", "zl.change", (2, 2)),
        ("fit", "script sendbox kumi-web presentation_rect 0 0 $1 $2", (2, 1)),
        ("sizer", "thispatcher", (1, 2)),
    ];
    assert_eq!(texts, expected.map(|(id, text, ports)| (id.into(), text.into(), ports)).into());
    let expected = [
        // Before it opens: its place and size the first time alone, then its flags every time.
        "in-setup:0 > setup:0",
        "setup:1 > first:0",
        "first:0 > size:0",
        "size:0 > window:0",
        "setup:0 > flags:0",
        "flags:0 > window:0",
        // Once it's open: to the front with its name, on top once it's drawn, and the browser follows its size.
        "in-shown:0 > shown:0",
        "shown:2 > front:0",
        "front:0 > window:0",
        "shown:1 > wait:0",
        "wait:0 > topmost:0",
        "topmost:0 > window:0",
        "shown:0 > look:0",
        "closed:0 > stop:0",
        "stop:0 > look:0",
        "look:0 > ask:0",
        "ask:0 > asked:0",
        "asked:0 > is-window:0",
        "is-window:0 > is-size:0",
        "is-size:0 > rect:0",
        "rect:1 > height:0",
        "height:0 > least-height:0",
        "least-height:0 > both:1",
        "rect:0 > width:0",
        "width:0 > least-width:0",
        "least-width:0 > both:0",
        "both:0 > changed:0",
        "changed:0 > fit:0",
        "fit:0 > sizer:0",
        // Reload.
        "in-page:0 > web:0",
    ];
    assert_eq!(cords(window), expected.map(String::from).into());
    // The device's four cords into the window meet the inlets meant for them, which Max numbers by their index.
    let inlets: Vec<(u64, &str)> = boxes(window)
        .filter(|item| item["maxclass"] == "inlet")
        .map(|item| (item["index"].as_u64().unwrap(), item["id"].as_str().unwrap()))
        .collect();
    assert_eq!(inlets, [(1, "in-open"), (2, "in-setup"), (3, "in-shown"), (4, "in-page")]);
    let across = |id: &str| named(window, id)["patching_rect"][0].as_f64().unwrap();
    assert!(
        across("in-open") < across("in-setup") && across("in-setup") < across("in-shown") && across("in-shown") < across("in-page"),
        "Max numbers them left to right"
    );
    assert_eq!(ports(named(&face, "kumi-window")), (4, 0));
}

#[test]
fn nothing_opens_the_window_but_a_press_of_open_kumi() {
    let face = read(PanelDevice::Window, PAGE.0);
    let window = window(&face);
    // Nothing sends by itself when the Set loads: no object that does, and no parameter for Live to restore.
    for item in boxes(&face).chain(boxes(window)) {
        let class = match item["maxclass"].as_str().unwrap() {
            "newobj" => atoms(item["text"].as_str().unwrap()).remove(0),
            class => class.to_string(),
        };
        let wakes = [
            "loadbang",
            "loadmess",
            "live.thisdevice",
            "active",
            "patcherargs",
            "pattr",
            "autopattr",
            "pattrstorage",
            "receive",
            "r",
            "freebang",
            "savebang",
        ];
        assert!(!wakes.contains(&class.as_str()), "[{class}] sends on its own");
        if class.starts_with("live.") && class != "live.comment" {
            assert_eq!(item["parameter_enable"], 0, "{}: Live restores a parameter's value on load", item["id"]);
            assert_eq!(item["mode"], 0, "{}: a button, which holds nothing to restore", item["id"]);
        }
    }
    assert_eq!(named(window, "look")["text"], "metro 250", "stopped until it's told: no @active");
    // A window saved open comes back open: this one says nothing of the kind.
    assert!(window.get("visible").is_none(), "{:?}", window.get("visible"));
    // So the only starts are the buttons, and Open Kumi is the one that leads to the window's opening.
    assert_eq!(starts(&face), ["about", "open", "reload"].map(String::from).into());
    assert!(reached(&face, "open").contains("control"));
    assert_eq!(reached(&face, "reload"), ["read", "kumi-window"].map(String::from).into());
    // Inside, what Reload and the window's closing reach can't open it, front it or change its flags.
    assert_eq!(starts(window), ["in-open", "in-setup", "in-shown", "in-page", "closed"].map(String::from).into());
    assert_eq!(reached(window, "in-page"), ["web"].map(String::from).into());
    assert_eq!(reached(window, "in-open"), BTreeSet::new());
    assert!(!reached(window, "closed").contains("window"), "{:?}", reached(window, "closed"));
}

#[test]
fn whatever_is_in_the_pages_path_its_address_is_one_argument_that_leads_back_to_it() {
    #[cfg(not(windows))]
    let cases = [
        ("/Users/a producer/.kumi/panel.html", "file:///Users/a%20producer/.kumi/panel.html"),
        ("/Users/josé/日本/panel.html", "file:///Users/jos%C3%A9/%E6%97%A5%E6%9C%AC/panel.html"),
        ("/Users/a#b?c/panel.html", "file:///Users/a%23b%3Fc/panel.html"),
        // A % that is the folder's own, not the start of an escape.
        ("/Users/100%20/panel.html", "file:///Users/100%2520/panel.html"),
        // What Max gives a meaning of its own: a comma, a semicolon, a dollar, a quote, a backslash.
        ("/Users/a,b;c$1/panel.html", "file:///Users/a%2Cb%3Bc%241/panel.html"),
        ("/Users/a\"b\\c/panel.html", "file:///Users/a%22b%5Cc/panel.html"),
        // All of it at once.
        (
            "/Users/José Álvarez, #1 $2; x/.kumi/panel.html",
            "file:///Users/Jos%C3%A9%20%C3%81lvarez%2C%20%231%20%242%3B%20x/.kumi/panel.html",
        ),
    ];
    #[cfg(windows)]
    let cases = [
        (r"C:\Users\a producer\.kumi\panel.html", "file:///C:/Users/a%20producer/.kumi/panel.html"),
        (r"D:\josé\100%20\a#b,c;d$1\panel.html", "file:///D:/jos%C3%A9/100%2520/a%23b%2Cc%3Bd%241/panel.html"),
        // A home on the network, and one written the long way, which is the same folder.
        (r"\\studio\homes$\a producer\panel.html", "file://studio/homes%24/a%20producer/panel.html"),
        (r"\\?\C:\Users\producer\panel.html", "file:///C:/Users/producer/panel.html"),
    ];
    for (page, address) in cases {
        // Max's own reading of each box's text: the browser, its attributes, and the address as one atom.
        let strip = read(PanelDevice::Strip, page);
        assert_eq!(atoms(boxes(&strip).next().unwrap()["text"].as_str().unwrap()), ["jweb", "@url", address], "{page}");
        let face = read(PanelDevice::Window, page);
        assert_eq!(atoms(named(window(&face), "web")["text"].as_str().unwrap()), ["jweb", "@url", address, "@rendermode", "0"], "{page}");
        // Reload's message sends the same address. A message box ends a message at a comma, sends one elsewhere at a
        // semicolon and fills a dollar in, wherever they stand, so none may be in it.
        let reload = named(&face, "read")["text"].as_str().unwrap();
        assert_eq!(atoms(reload), ["read", address], "{page}");
        assert!(!reload.contains([',', ';', '$', '"', '\\']), "{reload}");
        if !page.starts_with(r"\\?\") {
            assert_eq!(url::Url::parse(address).unwrap().to_file_path().unwrap(), Path::new(page));
        }
    }
}

#[test]
fn a_page_that_is_not_at_a_full_path_is_refused_in_words_that_say_what_to_change() {
    for device in PanelDevice::ALL {
        for page in ["panel.html", "kumi-home/panel.html", ""] {
            let said = device.file(Path::new(page)).map(|made| made.len()).expect_err("no address leads there").join("\n");
            assert!(said.contains("isn't a full path") && said.contains("KUMI_HOME"), "{device:?}, {page:?}: {said}");
        }
    }
}

#[test]
fn the_same_page_makes_the_same_file_and_another_page_another() {
    for device in PanelDevice::ALL {
        let bytes = device.file(page()).expect("the device is made");
        assert_eq!(&bytes[..4], b"ampf", "the four letters Live looks for");
        assert_eq!(&bytes[8..12], b"aaaa", "an audio effect's type code");
        assert_eq!(device.file(page()).unwrap(), bytes);
        // The page's address is the only machine-specific thing in the file.
        let elsewhere = device.file(&page().with_file_name("other.html")).unwrap();
        let text = String::from_utf8_lossy(&bytes[32..]).into_owned();
        assert_eq!(String::from_utf8_lossy(&elsewhere[32..]), text.replace("panel.html", "other.html"), "{device:?}");
    }
}
