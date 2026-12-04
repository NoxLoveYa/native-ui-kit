# GlassSurface

```slint
import { GlassSurface, GlassScrim, Material, GlassTone, GlassEdges } from "@nuk/glass.slint";
```

The one component that draws liquid glass, and the only kit file that reads `Theme.t.glass.*`. Every glass part of the
kit (buttons, cards, sidebar, toolbar groups, popovers, menus, sheets, toasts) is a `GlassSurface` with fills on top.
App widgets do the same: put content inside a `GlassSurface` and draw only fills (hover, pressed, selection) over it,
never rims, tints, blur or shadows. That keeps a later glass backend a drop-in replacement.

```slint
Rectangle {
    GlassSurface {
        material: Material.regular;
        radius: Theme.t.radius.surface;
    }
    VerticalLayout { padding: Theme.t.space.m; Text { text: "On glass"; color: Theme.t.label-on-glass; } }
}
```

A `GlassSurface` fills its parent; it can also hold the content as `@children`.

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `material` | `Material` | `regular` | `regular`, `thick`, `lite`, `clear`, `solid`, `auto` (`auto` and `clear` draw as `regular` in v0.1). |
| `radius` | length | `radius.surface` | |
| `elevated` | bool | `true` | Drop shadow, outside the box only. |
| `tone` | `GlassTone` | `neutral` | `accent` or `danger`: the fill takes that colour (prominent buttons). |
| `lit` | bool | `true` | Draw the rim, hairline and specular (a button at rest: false). |
| `raised` | bool | `false` | Stronger specular and sheen (segmented thumb, prominent button). |
| `selected` | bool | `false` | The rim takes the accent. |
| `edges` | `GlassEdges` | `all` | `all`, or one edge only: `bottom` (a bar), `trailing` (a sidebar), `leading` (a docked inspector). |

## Levels

| Level | Where | Notes |
|---|---|---|
| `lite` | Sidebar, toolbar groups, buttons, cards, segmented tracks, docked inspector | No in-window blur. |
| `regular` | Popover, menu, select list, toast, reorder ghost | Blur 8; legibility floor applies. |
| `thick` | Sheet, dialog, overlay inspector and sidebar | Blur 12, more opaque; floor applies. |
| `clear` | Over media (reserved) | Floor applies. |
| `solid` | What every level becomes at `glass.quality: off` | Opaque. |

Text on `regular` and `thick` uses `label-on-glass` and `label-secondary-on-glass`; the resolver keeps them at 4.5:1 (see
[`../theming.md`](../theming.md#contrast-floors)).

## Layers (drawing order)

1. Backdrop blur, then the tint or tone fill.
2. Drop shadow, outside the box only.
3. Noise dither (blurred levels).
4. Rim (inner shadow) and sheen gradient; with `edges`, one edge only.
5. Outer hairline, when the level's `rim.outer` has alpha.
6. Specular ring.
7. Content.

## GlassScrim and GlassScrollEdge

`GlassScrim` fills its parent with `glass.scrim` (under dialogs, sheets and overlays). `GlassScrollEdge { active }` is the
scroll-edge band (used through [`ScrollEdge`](scroll.md)).

## Quality

The effective quality is the lowest of the theme's `glass.quality`, the app's ceiling and the system override:
`reduced` removes the blur and raises tints to at least 92 %; `off` draws every level as `solid` with a 1 px rim and no
specular, and turns the window material off.

## Cost

Glass at rest costs nothing per frame: nothing animates. A blurred surface costs GPU time while the content under it
changes. The kit's budget is at most three blurred surfaces on screen; the typical screen measured about 0.3 to 0.4 ms of
extra UI-thread time at the 95th percentile with glass `full` against `off`.

## Tokens

All of `glass.*`: `quality`, `noise`, `rim.*`, `specular.*`, `shadow.*`, `glow.*`, `scrim`, `scroll-edge`, `page`,
`levels.<level>.*`; plus `accent`, `system-red`, `radius.surface`.

## Limits

No refraction lens in v0.1 (`glass.lens.*` is reserved). A `Path` cannot blur in Slint, so glass shapes are rounded
rectangles.
