//! The third-party notices every app built on the kit must ship with its binary: [`THIRD_PARTY`].
//!
//! The kit embeds the JetBrainsMono Nerd Font (SIL OFL 1.1: the licence text must go with every copy that embeds the
//! font) and draws its icons from its own paths and from Lucide (ISC). An app shows the text in an About or licences
//! dialog (the app template's Settings page does). The sources of the text are `NOTICE.md`,
//! `ui/fonts/{README.md,OFL.txt}` and `ui/icons/NOTICE.md`; tests keep them in step.
//!
//! The notices of the app's own dependencies (Slint under its licence, for example) are the app's to add.

/// The notices, as plain text for a monospace view (lines of at most 120 characters, no markup): the kit's licence,
/// the bundled font with its OFL 1.1 text, the icon sets of the patched font, and Lucide.
pub const THIRD_PARTY: &str = concat!(
    "Third-party notices\n",
    "===================\n",
    "\n",
    "native-ui-kit\n",
    "-------------\n",
    "\n",
    "The user interface of this program is built with native-ui-kit.\n",
    "Copyright (c) 2026 native-ui-kit contributors. Licensed under MIT OR Apache-2.0; you may use it under either licence.\n",
    "\n",
    "MIT License\n",
    "\n",
    "Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated\n",
    "documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the\n",
    "rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to\n",
    "permit persons to whom the Software is furnished to do so, subject to the following conditions:\n",
    "\n",
    "The above copyright notice and this permission notice shall be included in all copies or substantial portions of the\n",
    "Software.\n",
    "\n",
    "THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE\n",
    "WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR\n",
    "COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR\n",
    "OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.\n",
    "\n",
    "\n",
    "JetBrainsMono Nerd Font (SIL Open Font License 1.1)\n",
    "---------------------------------------------------\n",
    "\n",
    "This program embeds the fonts JetBrainsMonoNerdFont-Regular.ttf, JetBrainsMonoNerdFont-SemiBold.ttf and\n",
    "JetBrainsMonoNerdFont-Bold.ttf: JetBrains Mono\n",
    "2.304, https://github.com/JetBrains/JetBrainsMono, patched by the Nerd Fonts project (release v3.5.1),\n",
    "https://github.com/ryanoasis/nerd-fonts. The licence text follows.\n",
    "\n",
    include_str!("../ui/fonts/OFL.txt"),
    "\n",
    "\n",
    "Icon sets of the patched font (Nerd Fonts v3.5.1)\n",
    "-------------------------------------------------\n",
    "\n",
    "The patched font also holds glyphs from the icon sets below, under their own licences. This program uses none of\n",
    "them; the notice is here because they are part of the font file.\n",
    "\n",
    "  Icon set                 Upstream                                                 Licence\n",
    "  Codicons                 https://github.com/microsoft/vscode-codicons             CC BY 4.0\n",
    "  Devicons                 https://github.com/devicons/devicon                      MIT\n",
    "  extraglyphs              https://github.com/source-foundry/Hack                   MIT\n",
    "  Font Awesome             https://github.com/FortAwesome/Font-Awesome              CC BY 4.0\n",
    "  Font Awesome Extension   https://github.com/AndreLZGava/font-awesome-extension    MIT\n",
    "  Font Logos               https://github.com/lukas-w/font-logos                    unlicensed\n",
    "  MaterialDesign           https://github.com/Templarian/MaterialDesign-Font        Apache 2.0\n",
    "  Octicons                 https://github.com/primer/octicons                       MIT\n",
    "  Seti and original        https://github.com/jesseweed/seti-ui                     MIT\n",
    "  Pomicons                 https://github.com/gabrielelana/pomicons                 OFL 1.1 (Reserved Font Name)\n",
    "  Powerline Extra          https://github.com/ryanoasis/powerline-extra-symbols     MIT\n",
    "  Powerline Symbols        https://github.com/powerline/powerline                   MIT\n",
    "  Power Symbols IEC        https://github.com/jloughry/Unicode                      MIT\n",
    "  Weather Icons            https://github.com/erikflowers/weather-icons             OFL 1.1\n",
    "\n",
    "\n",
    "Lucide (ISC License)\n",
    "--------------------\n",
    "\n",
    "Icons of the kit that are redrawn from Lucide, https://lucide.dev, carry this notice. The kit's other icons are its\n",
    "own work, under the kit's licence above.\n",
    "\n",
    "ISC License\n",
    "\n",
    "Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT).\n",
    "All other copyright (c) for Lucide are held by Lucide Contributors 2022.\n",
    "\n",
    "Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby\n",
    "granted, provided that the above copyright notice and this permission notice appear in all copies.\n",
    "\n",
    "THE SOFTWARE IS PROVIDED \"AS IS\" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL\n",
    "IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,\n",
    "INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN\n",
    "AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR\n",
    "PERFORMANCE OF THIS SOFTWARE.\n",
);

#[cfg(test)]
mod tests {
    use super::THIRD_PARTY;
    use std::path::Path;

    fn read(rel: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// Hard-wrapped paragraphs of a licence file as one line each, to compare text and not line breaks.
    fn words(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_notices_hold_the_ofl_text_and_title() {
        assert!(THIRD_PARTY.contains("SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007"));
        assert!(THIRD_PARTY.contains(&read("ui/fonts/OFL.txt")), "the OFL text of the bundled font, whole");
        assert!(THIRD_PARTY.contains("Copyright 2020 The JetBrains Mono Project Authors"));
    }

    #[test]
    fn the_notices_hold_the_icon_sets_of_the_font() {
        // Every row of the table in `ui/fonts/README.md`: the set, its upstream and its licence.
        let readme = read("ui/fonts/README.md");
        let rows: Vec<Vec<&str>> =
            readme.lines().map(str::trim_start).filter(|l| l.starts_with("| ") && l.contains("https://github.com/")).map(|l| l.split('|').map(str::trim).collect()).collect();
        assert_eq!(rows.len(), 14, "the README lists 14 icon sets");
        let notices = words(THIRD_PARTY);
        for r in rows {
            let (set, url, licence) = (r[1], r[2].trim_matches(['<', '>']), r[3]);
            assert!(notices.contains(&format!("{set} {url} {licence}")), "missing: {set} {url} {licence}");
        }
    }

    #[test]
    fn the_notices_hold_the_kit_and_lucide_licences() {
        // The MIT text is the one of the repository's `LICENSE-MIT` (the permission notice, in full).
        let mit = words(&read("../../LICENSE-MIT"));
        let (copyright, permission) = mit.strip_prefix("MIT License ").and_then(|m| m.split_once(" Permission is hereby")).unwrap();
        let permission = format!("Permission is hereby{permission}");
        let notices = words(THIRD_PARTY);
        assert!(copyright.starts_with("Copyright (c)"), "{copyright}");
        assert!(notices.contains(copyright), "the copyright line of LICENSE-MIT changed: update notices.rs");
        assert!(notices.contains(&permission), "the text of LICENSE-MIT changed: update notices.rs");
        assert!(THIRD_PARTY.contains("MIT OR Apache-2.0"));
        // Lucide's ISC text is the one of `ui/icons/NOTICE.md` (indented there by four spaces).
        let icons = read("ui/icons/NOTICE.md");
        let isc: Vec<&str> = icons.lines().filter_map(|l| l.strip_prefix("    ")).collect();
        assert!(isc.len() > 8, "the ISC text in ui/icons/NOTICE.md");
        assert!(notices.contains(&words(&isc.join("\n"))), "the Lucide text of ui/icons/NOTICE.md changed: update notices.rs");
    }

    #[test]
    fn the_lines_are_short_enough_for_a_dialog() {
        for l in THIRD_PARTY.lines() {
            assert!(l.chars().count() <= 120, "{} chars: {l}", l.chars().count());
        }
    }
}
