# Icon notices

## The kit's own glyphs

The 38 glyphs of version 0.1 (and `reset-alt`, `camera-alt`) are the 16 x 16 stroke paths that Better-Mic,
Better-Cam, esp32-procon-bridge and WE-Grab already draw in their own `Icon.tsx`. They are the owner's work and ship
under the kit's licence, MIT OR Apache-2.0.

## Lucide (ISC)

New icons come from Lucide, redrawn on the same 16 px grid (stroke 1.5, round caps and joins). Each such file keeps
an SPDX comment (`<!-- SPDX-License-Identifier: ISC -->`) next to the `nuk-icon` marker.

The eleven Lucide icons of the HIG redesign (read from the `main` branch of <https://github.com/lucide-icons/lucide> on
2026-12-03, `icons/<name>.svg`; converted from Lucide's 24 x 24 grid and stroke 2 to this 16 x 16 grid and stroke 1.5 by scaling
every coordinate by 2/3, circles and rectangles written as path data, and the dots of `palette` as zero-length round
strokes): `panel-left`, `chevron-right`, `chevrons-up-down`, `circle-check`, `circle-x`, `house`, `settings`,
`palette`, `power`, `arrow-left`, `minus`. The Lucide licence text:

    ISC License

    Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT).
    All other copyright (c) for Lucide are held by Lucide Contributors 2022.

    Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby
    granted, provided that the above copyright notice and this permission notice appear in all copies.

    THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING
    ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL,
    DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
    WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE
    USE OR PERFORMANCE OF THIS SOFTWARE.

## File format

`icons/<name>.svg`: `viewBox="0 0 16 16"`, `fill="none"`, `stroke="#000"`, stroke width 1.5 (2 for `grip` and
`more`), round caps and joins, one `<path>`, and the marker comment `<!--nuk-icon:<name>-->` that test I1 searches
the binary for. The colour is replaced by `Image.colorize` at run time.
