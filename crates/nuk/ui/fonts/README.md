# Bundled font: JetBrainsMono Nerd Font

The kit embeds this font and uses it as the main UI font in both built-in themes (`font.family` in
`themes/liquid-dark.json`, `themes/liquid-light.json` and the default literal of `tokens.slint`). `tokens.slint`
imports the three files, so every app that compiles against the kit gets the font with no extra step.

| File | Style | SHA-256 |
|---|---|---|
| `JetBrainsMonoNerdFont-Regular.ttf` | Regular (400) | `1c680e8cde9fcf8b88a5605ce8d1fb94dd3fb15841f7ca7bf4c55664855e5611` |
| `JetBrainsMonoNerdFont-SemiBold.ttf` | SemiBold (600) | `d987f2994fa3000512ea6442e4b3fa8c96e0724262e2c5c9646f1ee02cae675e` |
| `JetBrainsMonoNerdFont-Bold.ttf` | Bold (700) | `e490660ad75e0b152c93b1604c2ea1a4ea675f1b8a3fe0d005b1998568f99f1f` |
| `OFL.txt` | licence text of the font, as shipped in the same archive | `30f0c136e3c88e422d0791acd97238870f9054a9729bc34cf2ff0d4ed8cac4ad` |

- **Source:** the Nerd Fonts release asset `JetBrainsMono.zip`, tag `v3.5.1`
  (<https://github.com/ryanoasis/nerd-fonts/releases/download/v3.5.1/JetBrainsMono.zip>, 133 975 870 bytes,
  SHA-256 `fab782a66f7d3019da64f6572db9fc5d3a4bcb19f9fa13e2d8a62e3693d6396e`, the digest GitHub shows for the asset).
  The files are copied unchanged from the archive (the standard variant, not `NerdFontMono` and not `NerdFontPropo`). The SemiBold
  face was added by the HIG redesign (owner answer Q10): it was downloaded into a new empty folder, the archive's SHA-256 was
  checked against the digest above before anything was read from it (the zip is untrusted data), and only the entry
  `JetBrainsMonoNerdFont-SemiBold.ttf` (2 574 704 bytes) was extracted, by exact name.
- **Family name** (the string to write in `font.family`): `JetBrainsMono Nerd Font`. The name table lists it under name
  ID 16 ("typographic family") together with the short `JetBrainsMono NF`, which is also name ID 1 (the legacy
  family) for Regular and Bold; SemiBold carries its style in the legacy family (`JetBrainsMono NF SemiBold`, name ID 1) and
  the typographic family and style in IDs 16 and 17 (`usWeightClass` 600), so Slint finds all three faces under the one family.
  Weight matching: 400 gets Regular, 600 SemiBold, 700 Bold; 500 (`font.weight-medium`) has no face and gets Regular. Upstream JetBrains Mono version 2.304.
- **Licence:** SIL Open Font License 1.1 (`OFL.txt`; copyright 2020 The JetBrains Mono Project Authors,
  <https://github.com/JetBrains/JetBrainsMono>). The OFL allows bundling and embedding in software, with the licence
  text kept with the font. The font is not sold on its own. It carries no Reserved Font Name.
- **Nerd Fonts glyph sources:** the patched font also holds icon glyphs from the sets below (taken from the Nerd Fonts
  README of the same release). The kit uses none of them; the notice is kept because they are part of the file.

  | Icon set | Upstream | Licence |
  |---|---|---|
  | Codicons | <https://github.com/microsoft/vscode-codicons> | CC BY 4.0 |
  | Devicons | <https://github.com/devicons/devicon> | MIT |
  | extraglyphs | <https://github.com/source-foundry/Hack> | MIT |
  | Font Awesome | <https://github.com/FortAwesome/Font-Awesome> | CC BY 4.0 |
  | Font Awesome Extension | <https://github.com/AndreLZGava/font-awesome-extension> | MIT |
  | Font Logos | <https://github.com/lukas-w/font-logos> | unlicensed |
  | MaterialDesign | <https://github.com/Templarian/MaterialDesign-Font> | Apache 2.0 |
  | Octicons | <https://github.com/primer/octicons> | MIT |
  | Seti and original | <https://github.com/jesseweed/seti-ui> | MIT |
  | Pomicons | <https://github.com/gabrielelana/pomicons> | OFL 1.1 (Reserved Font Name) |
  | Powerline Extra | <https://github.com/ryanoasis/powerline-extra-symbols> | MIT |
  | Powerline Symbols | <https://github.com/powerline/powerline> | MIT |
  | Power Symbols IEC | <https://github.com/jloughry/Unicode> | MIT |
  | Weather Icons | <https://github.com/erikflowers/weather-icons> | OFL 1.1 |

- **Why the standard variant:** the three variants differ in how the Nerd Fonts icon glyphs are sized (`NerdFontMono`
  squeezes each into one cell, `NerdFontPropo` makes them proportional); the kit draws its icons as SVG and uses the
  font for text only, so the choice does not matter here and the plain `NerdFont` files are used. The letters render
  as JetBrains Mono at every size the type scale uses (checked in the gallery pictures); no other variant was needed.
- **Update:** download the new release asset into an empty folder, replace the three files, update the hashes and the
  tag above, and run `cargo test -p nuk` (the test `bundled_font_family_matches_the_font_files` reads the family name
  from the font files).
