//! The hand check of the tray: `cargo run -p nuk-desktop --example tray`. Start it a second time to see the launch
//! signal. Look at: left and right click, the check mark and the icon colour, the submenu, the notification and a
//! click on it, the icon after a restart of Explorer, and Quit.

use std::cell::Cell;

use nuk_desktop::{
    single_instance::{self, Instance},
    tray::{Entry, IconImage, Tray, TrayEvent, TrayHandle, TrayModel},
};

fn square(red: u8, green: u8, blue: u8) -> IconImage {
    IconImage::Rgba {
        data: [red, green, blue, 255].repeat(32 * 32),
        width: 32,
        height: 32,
    }
}

fn command(id: &str, text: &str) -> Entry {
    Entry::Command {
        id: id.into(),
        text: text.into(),
        enabled: true,
    }
}

fn model(recording: bool, last: &str) -> TrayModel {
    TrayModel {
        tooltip: format!("Example: {last}"),
        menu: vec![
            Entry::Command {
                id: "last".into(),
                text: last.into(),
                enabled: false,
            },
            Entry::Separator,
            Entry::Check {
                id: "record".into(),
                text: "Recording".into(),
                checked: recording,
                enabled: true,
            },
            Entry::Submenu {
                text: "More & more".into(),
                entries: vec![command("notify", "Show a notification")],
            },
            Entry::Separator,
            command("quit", "Quit"),
        ],
    }
}

fn main() -> std::io::Result<()> {
    let handle = TrayHandle::new();
    let launched = handle.clone();
    let Instance::First(_guard) =
        single_instance::acquire_with_signal("nuk-desktop-example", move || {
            launched.notify("launch", "Example", "It was launched again.");
        })?
    else {
        return Ok(());
    };
    handle.set(model(false, "nothing yet"));
    let recording = Cell::new(false);
    let changes = handle.clone();
    let tray = Tray::new(&handle, square(90, 90, 90), move |event| {
        let last = match &event {
            TrayEvent::Click => "left click",
            TrayEvent::NoticeClicked(id) => id,
            TrayEvent::Chosen(id) => id,
            _ => return,
        };
        match &event {
            TrayEvent::Chosen(id) if id == "quit" => changes.quit(),
            TrayEvent::Chosen(id) if id == "notify" => {
                changes.notify("example", "Example", "Click here.");
            }
            TrayEvent::Chosen(id) if id == "record" => {
                recording.set(!recording.get());
                changes.set_icon(if recording.get() {
                    square(200, 40, 40)
                } else {
                    square(90, 90, 90)
                });
            }
            _ => {}
        }
        changes.set(model(recording.get(), last));
    })?;
    tray.run_loop()
}
