# Phase 5 owner checks

Status: December 3, 2026. The scripted proof (`templates\scripts\check-template.ps1`, then `-Gui`) ran quiet and never touched the focus, so everything that needs a real tray menu, a real file dialog, the taskbar, Narrator, a reboot, a scale factor other than 100 % or a remote that does not exist yet is yours. P1 to P8 below, in order. Fill the "Result" column; "Notes" is free text.

Get a sample to look at (about 6 minutes cold for the first build; the sample is its own Cargo workspace, so it can live anywhere):

```text
cd <repo>
cargo generate --path templates\app --name my-app --destination <workspace> --define kit_source=path --define kit_path=<repo> --define display_name="My App" --define app_id=dev.example.my-app --define dialogs=true --define publisher="Me"
cd <workspace>\my-app
cargo run --release
```

(`dialogs=true` only for P8.) The proof's samples are in `<repo>\target\template-check\` (`tpl-full`, `tpl-minimal`, `tpl-rf`, `tpl-git`); `target\template-check\bin\tpl-full.exe` and `tpl-rf.exe` are release builds you can double-click (no test hooks in them). Pictures of what the scripted run saw are in `docs\design\phase-5-shots\` (git-ignored).

Do these when you are at the machine. P1, P3 and P7 move the focus on purpose.

| # | Check | How | Pass when | Result (pass / fail / skipped) | Notes |
|---|---|---|---|---|---|
| P1 | The tray by hand | Run `tpl-full.exe` (or your `my-app`). Left-click the tray icon. Right-click it. In Settings switch "Close button hides the window to the tray" on, close the window with the X, left-click the icon; switch it off and close again. Choose Quit in the menu. | Left click shows the window. The menu has exactly Show, Settings, Quit. Settings opens the Settings page. With the switch on the X hides the window and the icon stays; with it off the X ends the app and the icon goes. Quit removes the icon at once (no ghost icon). | | |
| P2 | Narrator and Tab order | Win+Ctrl+Enter starts Narrator. Walk Settings with Tab, then Settings → Edit themes… and walk the editor page. | Every control is read with its label (Theme, Window material, Start with Windows, the buttons). Tab goes top to bottom, one stop per control. In the editor Narrator reads the field names and values. The "Third-party licences…" dialog traps Tab and returns the focus to its button on Close. | | |
| P3 | Look: window, icons, Mica, themes, exe icon | Look at the window, the title bar icon, the taskbar button and the Alt+Tab entry. Switch the wallpaper from a dark to a light picture and click away to see an inactive window. Pick "My App Dark" and "My App Light" in Settings. In Explorer look at the exe's icon, then Properties → Details. | The title bar, taskbar and Alt+Tab show the app icon (not a generic one: this checks `AppWindow.icon` as winit uses it). The Mica backdrop follows the wallpaper; inactive looks calmer, not broken. Both brand themes read well (accent on buttons, switches and focus rings). Explorer shows the exe icon; the Details tab has the product name and file description you generated, the publisher as Company, the version as file and product version, and the copyright line. The picture `docs\design\phase-5-shots\icon-tpl-full.png` is what the script extracted from the exe. | | |
| P4 | Scaling | Set the display scale to 125 % and to 150 % (Settings → System → Display). Start the app at each. Drag the window to its narrowest (480 px) on Settings, then open the theme editor page. | Settings at 480 px: no clipped text or controls, the cards stack, Tab still reaches everything. The editor page switches to its narrow layout below 760 px and stays usable. No blurry text. | | |
| P5 | The `[patch]` route (needs the remote) | Wait until `https://github.com/NoxLoveYa/native-ui-kit` has the code and the tag `v0.1.0`. Generate in `git` mode: `cargo generate --git https://github.com/NoxLoveYa/native-ui-kit --tag v0.1.0 templates/app --name my-app`. Copy `.cargo\config.toml.example` to `.cargo\config.toml`, set the path of your kit checkout, then `cargo build`. | It resolves and builds against the local kit checkout; without the copied file it builds against the tag. (The proof could not do this: the remote is empty, so `git` mode was only generated and parsed, S12.) | | |
| P6 | Autostart in Task Manager | In your own sample (never in the proof's) switch "Start with Windows" on. Open Task Manager → Startup apps. Reboot. | The app is listed and Enabled. After the reboot it starts hidden in the tray (no window); left click on the icon shows it. Switching the toggle off removes it from the list. | | |
| P7 | A second launch while hidden in the tray | With close-to-tray on, close the window so it hides. Start the exe again (double-click, or `my-app.exe --page settings`). | No second window or second tray icon appears. The first window comes back to the front, on the Settings page when you passed `--page settings`. | | |
| P8 | Import theme file… (generate with `dialogs=true`) | Settings → Import theme file…, choose `gallery\themes-sample\ocean.json`. Then pick a file larger than 256 KiB. | The file dialog is modal to the app window (the window behind cannot be used). The imported theme appears in the Theme picker as "Ocean" (a warning count: the gallery's file has an `app.stripe-a` token this app does not know), a toast says "Imported ocean", and the file is in the theme folder (`%APPDATA%\<app-id>\themes`). The big file is refused with a toast. | | |

Also worth a glance, from the same notes (not numbered): `Ctrl+,` opens Settings from any page; and in the royalty-free sample (`tpl-rf`) the About card shows Slint's own widget on both brand themes (the logo must be visible on the light theme even on a dark system).

Return this file with the Result column filled; a failed row needs one line of what you saw.
