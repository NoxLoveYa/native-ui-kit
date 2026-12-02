# Liquid glass: the default look of native-ui-kit

Status: design, December 2, 2026. Nothing here is built. Spike S-D (section 6) proves it.
Inputs: `<workspace>\native-ui-kit-design\DESIGN.md` (§0, §1a, §2, §3b, §4a–4c, §6), spike S-A (`spikes\slint-preview`, `spikes\README.md`), the Slint 1.19.1 sources in the local Cargo registry, `<workspace>\Better-Mic\src\styles.css` (read only), and the public write-ups listed in "Sources".

## Owner decisions (2026-12-02), override the text below

1. Refraction: hybrid (c) now, lens only over video and kit-owned images. **A Slint fork that brings refraction to all glass is planned for later** (own design doc and spike, after kit v0.1).
2. Legibility: glass stays readable over any backdrop (opaque levels as in section 4.1).
3. **No Neon theme.** The kit ships Liquid Dark (default) and Liquid Light only. Drop `neon.json`, section 3.4, G6, the Neon columns and the Neon control in G1. G1 uses a solid 1 px test border drawn by the spike as its control instead.
4. Window material: Mica for the Liquid themes.
5. Low-end GPU: tested at the end of the project. Until then, WARP is the only proxy.
6. Shape: 14 px corners, capsule buttons.

## Recommendation

**Use the hybrid (c).** Every glass surface in the kit is drawn with pure Slint primitives (a): `backdrop-blur` first, then a tint, a gradient rim, a specular rim highlight, a faint sheen and noise. This works today on both renderers, needs no new dependency and runs where wgpu does not. Real lensing (SDF refraction, chromatic fringe) is added only where the kit owns the pixels underneath: the video preview of `nuk-video`, and any texture an app hands to the kit. A small opt-in crate, `nuk-glass`, does that in one wgpu pass. Apps without it get the (a) look on the same elements. A general wgpu glass pass over arbitrary Slint content (b) is **not possible** with Slint 1.19.1's public API. Slint has no custom-shader element, and the rendering notifier gives no access to the frame. So refraction over ordinary UI waits for upstream custom shaders (slint#10887) or a Slint patch. That is open question 1. All three of the owner's requirements hold on every glass element under (a), and the lens pass meets them again. The current neon look ships as the "Neon" theme. The only gap is Better-Mic's `saturate(1.35)`, which Slint cannot reproduce.

Claim marks, as in DESIGN.md:

- **[V]**: checked against the linked source, doc or measurement, as of 2026-12-02. "Local source" means the crate in `%USERPROFILE%\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\`.
- **[V-3p]**: checked against a third-party write-up.
- **[U]**: unverified, an inference or an estimate. S-D or a dev must confirm it.
- **computed**: plain arithmetic from stated inputs. The method is shown.

---

## 1. Rendering approach

### 1.1 What Slint 1.19.1 offers (facts the options depend on)

| # | Fact | Mark |
|---|---|---|
| F1 | `backdrop-blur: <length>` on `Rectangle` is a Gaussian blur whose value is the **standard deviation**. It reads up to 3× that value beyond the edges and follows the border radius. The reference doc says "Currently only supported by the Skia renderer". | [V] local source `i-slint-compiler-1.19.1/builtin_elements.rs:710-761` |
| F2 | FemtoVG-wgpu blurs too: `GLItemRenderer::blur_backdrop` calls femtovg 0.28 `Canvas::blur_path`. That copies the target, blurs along x into a scratch, then blurs along y back onto the target. Above σ = 8 device px it goes through a down/up pyramid. S-A measured a 99.6% variance drop on both renderers. | [V] local source `i-slint-renderer-femtovg-1.19.1/itemrenderer.rs:1368-1383`, `femtovg-0.28.0/src/filters.rs:783-848`; [V] S-A `spikes\README.md` smoke results |
| F3 | Skia blurs through `SaveLayerRec::backdrop(&image_filters::blur(σ))`. The backdrop hook accepts **any** Skia `ImageFilter`, but Slint hard-codes the blur. | [V] local source `i-slint-renderer-skia-1.19.1/itemrenderer.rs:943-968` |
| F4 | The compiler lowers an element with `backdrop-blur` into `BackdropBlur`, `BoxShadow`, `Rectangle`, in that order. The blur draws **before** the shadow and the fill, and the element's children draw after them. | [V] local source `i-slint-compiler-1.19.1/tests/lower_backdrop_blur.rs:38-55` |
| F5 | In partial rendering, any change under a blurred area re-dirties the whole area the blur reads. Animated content under glass re-blurs every frame. | [V] local source `i-slint-core-1.19.1/partial_renderer.rs:719-728` |
| F6 | `border-color` is a `brush`. Linear, radial and **conic** gradients exist, and FemtoVG maps linear and conic gradients to paints. A conic gradient's `from` angle is an expression, so it can be bound to a token. | [V] local source `builtin_elements.rs:567`, `parser/expressions.rs:264-301`, `passes/resolving.rs:1169-1215`, `i-slint-renderer-femtovg-1.19.1/itemrenderer.rs:1725-1741` |
| F7 | `drop-shadow-*` (with spread) works on Skia, FemtoVG, Vello and software. A transparent rectangle with an opaque border casts a **border-shaped** shadow. `inner-shadow-*` is Skia only. | [V] local source `builtin_elements.rs:644-708` |
| F8 | `Image` has `horizontal-tiling` / `vertical-tiling: repeat`, which can tile a noise texture. | [V] local source `builtin_elements.rs:908-954` |
| F9 | **No custom-shader element or brush exists in 1.19.1.** Upstream issue slint#10887 "Custom Shader support" is open, with a draft FemtoVG-only PR #10874. A generic backdrop-filter request (#13502) was closed as a duplicate of #612 "Compositing / effects", which is open. | [V] grep of `builtin_elements.rs` finds no shader; [V] https://github.com/slint-ui/slint/issues/10887, https://github.com/slint-ui/slint/issues/13502 |
| F10 | The rendering notifier passes `RenderingSetup / BeforeRendering / AfterRendering / RenderingTeardown` with `GraphicsAPI::WGPU30 { instance, device, queue }`, and nothing else: **no surface texture, no view, no render target**. | [V] local source `i-slint-core-1.19.1/api.rs:266-352` |
| F11 | Rendering a Slint scene into a wgpu texture exists (`FemtoVGWGPURenderer::render_to_texture`, `SkiaWGPU30Renderer`), but only through `slint::platform`, that is, for a **custom platform** that replaces the winit backend. | [V] local source `slint-1.19.1/lib.rs:457-489`, `i-slint-renderer-femtovg-1.19.1/wgpu.rs:582-665` |
| F12 | `slint::Image::try_from(wgpu::Texture)` works on both renderers (Rgba8Unorm, `TEXTURE_BINDING`), and the notifier's device and queue drive the pass. | [V] S-A measured |
| F13 | The Skia build needs the feature-shim line `wgpu = { version = "30", default-features = false, features = ["wgsl"] }` for WGSL shaders. | [V] S-A `spikes\README.md` |

### 1.2 Options compared

| Option | How it gets the backdrop | Owner req. 1–3 | Refraction / fringe | Cost and risk | What it rules out |
|---|---|---|---|---|---|
| **(a) Pure Slint primitives** | Slint's own `BackdropBlur` (F1–F4) | All three (table 1.4) | **None.** A faint 1 px coloured "fringe" ring can fake it, and is off by default. | No new dependency; both renderers [V]; stable language features only. Blur cost scales with area (F5). Rim and specular need 3–5 extra primitives per surface. | True lensing. Optical displacement of content under menus and dialogs. |
| **(b) wgpu pass over arbitrary UI** | **b1** render the content under the glass to a texture: only via a custom platform (F11). That means replacing the winit backend and losing its window, IME and AccessKit plumbing [U extent], and rendering the scene twice. **b2** copy the surface after Slint renders: the notifier exposes no surface (F10), and a pass drawn afterwards would cover the glass's own text and icons. **b3** underlay or overlay through the notifier: on wgpu there is no render target to draw into (F10). On OpenGL renderers, underlays and overlays sit below or above the **whole** scene ([V] [opengl_underlay example](https://github.com/slint-ui/slint/tree/master/examples/opengl_underlay)), never between the backdrop and the glass. FemtoVG-GL is also ruled out on NVIDIA (DESIGN §2). **b4** `Window::take_snapshot()` when a popover opens: a CPU read-back, stale over live content (meters, video), and a stall on open [U cost]. | – | Full | **Not implementable with the 1.19.1 public API.** | – |
| **(c) Hybrid: (a) everywhere, plus a wgpu lens pass where the kit owns the pixels** | For lenses: the kit's own RGBA texture (the `nuk-video` output, or an app texture given to `nuk-glass`). Elsewhere: (a). | All three on every surface. The lens pass meets them again with real refraction. | Over video and kit-owned images | (a)'s cost, plus about 0.05 ms GPU per lens [U] and one extra RGBA texture (8.3 MB at 1080p). Uses `unstable-wgpu-30` (DESIGN R1), which only `nuk-video` and `nuk-glass` touch. | Refraction over plain UI, until (d). |
| (d) Patch Slint: a backdrop-shader property | Skia: pass a runtime-shader `ImageFilter` instead of the blur (F3), [U] skia-safe API. FemtoVG: needs #10874-style custom shaders. | All | Everywhere | A fork of the compiler and both renderers, re-merged at every Slint bump. Against DESIGN's stability rule (R1, R5). | Clean upgrades; pinning `~1.19` stays possible only with a fork. |

**Choice: (c).** Option (b) is impossible today, and (d) is a fork. Option (a) alone already meets the three stated requirements. Lensing matters most where the backdrop is sharp, detailed media, which is exactly what the kit owns. Over the apps' own UI, the backdrop is already blurred, so edge refraction of a few pixels is barely visible. Apple's guidance seems to point the same way: Apple ships a "regular" and a "clear" variant [V-3p] [Cusick on the variants](https://joshcusick.substack.com/p/apples-liquid-glass-seemed-like-a-disaster-until-i-looked-closer). That the clear, strongly lensing variant is meant for media-rich backdrops is **[U]**. When Slint ships custom shaders (#10887), `GlassSurface` switches backend behind the same tokens, and themes do not change.

### 1.3 Reference pipeline (what "liquid glass" means here)

Public recreations agree on the order. Crop or capture the backdrop, blur it (optional, light), then a fragment shader does refraction from a lens profile, chromatic aberration, Fresnel or rim light, specular and tint. [V-3p] [ybouane/liquidglass "How it works"](https://github.com/ybouane/liquidglass), [kube.io: refraction + specular rim](https://kube.io/blog/liquid-glass-css-svg/), [html-in-canvas.dev: blur, refraction, chromatic aberration, specular](https://html-in-canvas.dev/liquid-glass-effect/), [jeantimex/glass-effect-webgpu (WGSL)](https://github.com/jeantimex/glass-effect-webgpu). The reference video "WebGPU :: Re-Creating Apple's Liquid Glass" (arya 3d, Nov 19, 2026) has a chapter "Refraction: bending the page" at 5:31 [V-3p] (YouTube page via search). The page gave no description, repo or shader code, so its other steps are **[U]**. This design follows the consensus pipeline above.

### 1.4 The owner's three requirements

| Requirement | (a) every glass surface | (c) lens pass over kit pixels | Proof in S-D |
|---|---|---|---|
| 1. The outline is a **small gradient**, not a solid line | Rim = a 1.5–2 px band whose brightness falls from the edge inwards: `rim.inner` → `rim.mid` → `rim.end`, plus a dark `rim.outer` hairline outside. Three candidate builds, S-D picks one per renderer: **R1** three nested border rings (stepped), **R2** a border-only rectangle with a blurred border-shaped shadow, clipped to the shape (smooth, both renderers, F7) [U whether `clip` follows the radius exactly], **R3** `inner-shadow` (smooth, Skia only, F7). | `rim(t) = gradient(stops, t)` with `t = -sdf / rim.width`. The band is smooth by construction. | Rim-profile row: a luminance profile across the edge at 4 points |
| 2. **Subtle specular** on the edges | A ring at the rim whose `border-color` is a conic gradient (F6) with a peak at `specular.angle`, a back lobe at angle + 180° scaled by `specular.back`, and transparent elsewhere. | `spec = intensity · pow(max(dot(n, L), 0), k)` on the rim band, with `n` the SDF gradient, `L` from `specular.angle` and `k` from `specular.spread`; plus the back lobe. | Specular row: a peak at the token angle, gone at intensity 0 |
| 3. **Slight Gaussian blur first**, then the lens effects | `BackdropBlur` is the first thing drawn for the element (F4). Tint, rim and specular draw after it, so they stay sharp. Default σ is 8 px for regular glass ("slight"), 12 px for thick. | Explicit pass order: (1) blur the region under the lens from the clean video into a scratch texture; (2) the lens pass samples **only** that scratch for refraction and fringe, then adds rim, specular, tint and noise. | Order row: the rim stays sharp with blur on, and stripe edge widths compress inside the refraction zone (a blur-then-displace signature) |

### 1.5 Design of (a): the `GlassSurface` component

New kit file `crates/nuk/ui/glass.slint`, imported by every widget that floats or shows a surface.

```slint
export enum Material { regular, thick, lite, clear, solid, auto }
export component GlassSurface {   // interface sketch
    in property <Material> material: Material.regular;
    in property <length> radius: Theme.t.radius.surface;
    in property <bool> elevated: true;      // shadow on/off
    @children
}
```

Layers, bottom to top. Each is one Slint element.

1. **Base**: `backdrop-blur: level.blur` (0 means no `BackdropBlur` work at all [U whether 0 still adds the item, per F1 "zero disables"]), `background: @linear-gradient(180deg, tint + sheen, tint)`, `border-radius`, and `drop-shadow-*` from `shadow` when `elevated`.
2. **Noise**: a tiled 64×64 noise PNG (about 4 KB, `@image-url`, F8) at `opacity: noise`, clipped to the shape. It removes 8-bit banding in the tint and sheen gradients. It is skipped when `noise == 0`.
3. **Rim**: R1, R2 or R3 (1.4). S-D picks the build per renderer, and the kit ships one.
4. **Outer hairline**: a 1 px border of `rim.outer` on an outset rectangle. It separates light glass from light backdrops.
5. **Specular**: a ring of `rim.width`, `border-color: @conic-gradient(from angle, …)` (F6).
6. **Content**: `@children`.

The `solid` material draws only layers 1 (with no blur), 4 and 6. The `lite` material skips the blur (its backdrop is the static page or the window's own DWM backdrop) and keeps the rim and specular.

### 1.6 Design of the lens pass (`nuk-glass`, opt-in)

```rust
// crates/nuk-glass (depends only on slint with unstable-wgpu-30, plus the wgsl feature shim)
pub struct LensCompositor { /* pipelines, scratch atlas, uniform buffer */ }
pub struct Lens { pub rect_px: [f32; 4], pub radius_px: f32, pub params: LensParams }  // texture pixels
impl LensCompositor {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self;
    /// clean → shown: copy, blur each lens footprint into the scratch, draw the lenses onto `shown`.
    pub fn encode(&mut self, enc: &mut wgpu::CommandEncoder, queue: &wgpu::Queue,
                  clean: &wgpu::Texture, shown: &wgpu::Texture, lenses: &[Lens]);
}
```

- **Textures.** `nuk-video` renders NV12 → RGBA into `clean` (as S-A does now), and Slint shows `shown`. When glass is off, `shown` is `clean` and nothing changes. The lens pass reruns when a frame arrives **or** a lens moves, so moving the compare grip does not need a new video frame.
- **Passes per redraw:**
  1. `copy_texture_to_texture(clean → shown)`.
  2. For each lens, the footprint is the rect plus `lens.depth` plus 3σ. It is downsampled 2× and blurred (separable Gaussian, x then y) into a scratch atlas. With σ = 0, it is only copied.
  3. Lens pass on `shown` (`LoadOp::Load`): one instanced quad per lens. The fragment shader:
     - SDF of the rounded rect, `d < 0` inside.
     - `t = clamp(-d / depth, 0, 1)`; bevel height `h(t)` (a rounded convex bezel profile [V-3p] kube.io; the exact curve, e.g. a squircle, is tuned in S-D [U]); normal from `∇d` and `h'(t)`.
     - Displacement = `n.xy · refraction · depth`. It samples the **blurred scratch only** (requirement 3).
     - Fringe: R, G and B sampled at displacement × (1 + f, 1, 1 − f), with f fading to 0 by `t = 1`.
     - Tint mix, sheen, rim gradient (requirement 1), specular lobes (requirement 2), noise dither, and a soft shadow outside `d > 0` inside the footprint.
- **Geometry.** Glass elements inside `VideoView` with `material: clear` publish their rect, radius and level through a `[LensRect]` model. `VideoView` maps logical to texture pixels using the image fit, which is what S-A does for its popover. The Slint side of a lens draws no tint or rim, only its children.
- **Fallback.** Without the `nuk-video/glass` feature, or when quality is not `full`, the `clear` material resolves to `regular` and (a) draws it, using `backdrop-blur` over the video image.
- **Resolution.** Rim and specular are computed in texture pixels. When the preview texture is smaller than the area it is shown in, they look soft. With glass on, `nuk-video` sizes `shown` to the image's physical size [U cost, measured in S-D].

### 1.7 What this design rules out

- Refraction over menus, dialogs, title bar or cards, until slint#10887 or (d).
- "Glass on glass": a glass surface over another glass surface's content area, except a list opened from a control inside a dialog (it must float over both).
- Animated or pointer-following specular and elastic "liquid" deformation in v1. They would make an idle screen redraw, which breaks the S-B idle CPU row.

---

## 2. Where glass is used

Materials: **regular** (floating, blurred), **thick** (modal, blurred), **lite** (no in-window blur: tint, rim and specular only), **clear** (lens over kit pixels, needs `nuk-glass`), **solid** (opaque fallback).

| Element | Material | Blur σ dark / light | Rim | Specular | Lens | Notes |
|---|---|---|---|---|---|---|
| Popover | regular | 8 / 8 px | yes | 0.35 | no | radius `surface` (14) |
| Menu | regular | 8 / 8 | yes | 0.35 | no | Rows are **fills** (hover = white 6%), never glass |
| Select list | regular | 8 / 8 | yes | 0.35 | no | as Menu; the trigger is a field, see "stays opaque" |
| Dialog | thick | 12 / 12 | yes | 0.25 | no | Over a non-blurred `scrim` |
| Toast | regular | 8 / 8 | yes | 0.35 | no | Neon keeps its 2 px accent left edge (`toast-accent-edge`) |
| Title bar | lite | 0 | bottom edge only | 0.15 | no | Sits on the window's DWM backdrop; content never scrolls under it in these apps (`styles.css` toolbar sits above the scroll area) |
| Cards (collapsible) | lite | 0 | yes | 0.15 | no | The active card gets an accent-tinted rim |
| Drawer | thick when overlaying (narrow window), lite when docked | 12 / 0 | yes | 0.25 | no | |
| Segmented | track lite, thumb lite with specular 0.5 and sheen | 0 | yes | 0.5 on thumb | over video: clear | |
| Buttons | default: lite capsule (rim and specular appear on hover); primary: accent tint (α 0.9) + rim + specular 0.3; ghost: no surface until hover | 0 | yes | 0.2–0.3 | no | Text on primary stays `#041311` |
| Compare grip, overlay chips over the preview | clear | 1 | yes | 0.5 | **yes** (refraction 0.55, fringe 0.3) | Icon-only content, or a dim pill behind labels (the clear variant needs a dimming layer for text [U]) |

**Stays opaque or flat for legibility:** text-field and number-field interiors (a solid field fill, with the caret and selection on solid), tooltips, banners (semantic colour must read), meters, plots, the log list and the video itself (the content layer), switch and slider tracks (fills), list and menu rows, tags and badges, and focus rings (solid 2 px accent outside the shape). Glass never sits behind body text longer than one line, except in dialogs and toasts on the `thick` or `regular` levels, which meet the floor in 4.1.

Rule from Apple's guidance [V] [WWDC25 "Meet Liquid Glass" transcript](https://developer.apple.com/videos/play/wwdc2025/219/?time=804): avoid glass on glass, and use fills for elements on top of glass. At most 3 blurred surfaces are visible at once: a popover or menu, a toast, a dialog.

---

## 3. Tokens

### 3.1 Shape in the theme file

The tokens live in a new `kit.glass` object, plus `kit.radius`, `kit.window-backdrop`, `kit.text-on-glass` and `kit.dim-on-glass`. The flat `pop` and `blur` keys in DESIGN §4c's example are **replaced** by `glass.levels.regular.tint/blur`. Nothing has shipped yet, so the rename is free. Units: lengths are in logical px, angles in degrees using the CSS conic convention (0 = top, clockwise; 315 = top-left), intensities run 0–1, and colours are `#rrggbbaa`.

| Key | Range | Meaning |
|---|---|---|
| `glass.quality` | `full` \| `reduced` \| `off` | Theme ceiling. The app, the user and the system can lower it, never raise it (4.3). |
| `glass.legibility.backdrop` | colour | The worst-case backdrop that text-over-glass must survive |
| `glass.legibility.mode` | `enforce` \| `warn` | `enforce` clamps each blurred level's tint alpha up to the floor (4.1). `warn` only reports in the editor. |
| `glass.noise` | 0–0.08 | Dither amplitude |
| `glass.rim.width` | 1–4 | Rim band width |
| `glass.rim.inner / mid / end` | colour | Gradient stops at the edge, at the middle, and at the inner end of the band |
| `glass.rim.outer` | colour | Outer hairline |
| `glass.specular.intensity` | 0–1 | Peak strength (white α at the peak = intensity × `color.a`) |
| `glass.specular.angle` | 0–359 | Where the main highlight sits on the rim |
| `glass.specular.spread` | 10–120 | Lobe width in degrees |
| `glass.specular.back` | 0–1 | Opposite lobe as a fraction of the main one |
| `glass.specular.color` | colour | |
| `glass.lens.refraction` | 0–1 | Displacement = refraction × depth at the rim (only with `nuk-glass`) |
| `glass.lens.depth` | 4–32 | Bevel width in px |
| `glass.lens.fringe` | 0–1 | Chromatic fringe (only with `nuk-glass`) |
| `glass.shadow.{color, blur, offset-y}` | | Elevation shadow |
| `glass.glow.{color, blur, spread}` | | Optional second shadow; used by Neon only |
| `glass.scrim` | colour | Dim layer behind dialogs |
| `glass.levels.<regular\|thick\|lite\|clear\|solid>.{blur, tint, sheen}` | blur 0–24, sheen 0–0.2 | Per material. A level may also override `rim`, `specular`, `shadow` and `glow`. |
| `radius.{control, surface}`, `radius.pill` | px, bool | `pill: true` makes buttons and segments capsules |
| `window-backdrop` | `mica` \| `mica-alt` \| `acrylic` \| `none` | DWM backdrop through `nuk-shell` `window-effects` |

Rust: `KitTokens { …, glass: GlassTokens, radius: Radius, … }` (serde). Slint: matching nested structs in `tokens.slint`. `nuk::glue!` and the parity test (DESIGN §4c) cover the new structs. The resolver (4.3) turns `quality`, the system flags and the legibility floor into **effective** per-level values. Widgets read only those values, never the raw ones.

### 3.2 Liquid Dark (the kit default)

```json
{
  "name": "Liquid Dark", "mode": "dark",
  "kit": {
    "accent": "#2ee6d6", "text": "#eceff3", "dim": "#8a94a3", "faint": "#636e7e",
    "text-on-glass": "#eef1f5", "dim-on-glass": "#b8c0cc",
    "radius": { "control": 10, "surface": 14, "pill": true },
    "window-backdrop": "mica",
    "glass": {
      "quality": "full",
      "legibility": { "backdrop": "#ffffff", "mode": "enforce" },
      "noise": 0.02,
      "rim": { "width": 1.5, "inner": "#ffffff40", "mid": "#ffffff14", "end": "#ffffff00", "outer": "#00000059" },
      "specular": { "intensity": 0.35, "angle": 315, "spread": 50, "back": 0.4, "color": "#ffffff" },
      "lens": { "refraction": 0.55, "depth": 14, "fringe": 0.3 },
      "shadow": { "color": "#00000073", "blur": 24, "offset-y": 8 },
      "glow": { "color": "#00000000", "blur": 0, "spread": 0 },
      "scrim": "#00000073",
      "levels": {
        "regular": { "blur": 8,  "tint": "#121821c7", "sheen": 0.05 },
        "thick":   { "blur": 12, "tint": "#121821d9", "sheen": 0.04 },
        "lite":    { "blur": 0,  "tint": "#ffffff0a", "sheen": 0.04 },
        "clear":   { "blur": 1,  "tint": "#0a0d121f", "sheen": 0.08 },
        "solid":   { "blur": 0,  "tint": "#161b22ff", "sheen": 0.0 }
      }
    }
  }
}
```

### 3.3 Liquid Light

```json
{
  "name": "Liquid Light", "mode": "light",
  "kit": {
    "accent": "#0fa89b", "text": "#14171c", "dim": "#4a5260", "faint": "#6b7482",
    "text-on-glass": "#14171c", "dim-on-glass": "#4a5260",
    "radius": { "control": 10, "surface": 14, "pill": true },
    "window-backdrop": "mica",
    "glass": {
      "quality": "full",
      "legibility": { "backdrop": "#000000", "mode": "enforce" },
      "noise": 0.015,
      "rim": { "width": 1.5, "inner": "#ffffffcc", "mid": "#ffffff4d", "end": "#ffffff00", "outer": "#0000001f" },
      "specular": { "intensity": 0.5, "angle": 315, "spread": 50, "back": 0.3, "color": "#ffffff" },
      "lens": { "refraction": 0.55, "depth": 14, "fringe": 0.25 },
      "shadow": { "color": "#0000002e", "blur": 24, "offset-y": 8 },
      "glow": { "color": "#00000000", "blur": 0, "spread": 0 },
      "scrim": "#0000003d",
      "levels": {
        "regular": { "blur": 8,  "tint": "#f6f8fbcc", "sheen": 0.06 },
        "thick":   { "blur": 12, "tint": "#f6f8fbe0", "sheen": 0.05 },
        "lite":    { "blur": 0,  "tint": "#ffffff59", "sheen": 0.05 },
        "clear":   { "blur": 1,  "tint": "#ffffff24", "sheen": 0.08 },
        "solid":   { "blur": 0,  "tint": "#f6f8fbff", "sheen": 0.0 }
      }
    }
  }
}
```

The light accent `#0fa89b` is a placeholder darkened for contrast on light surfaces [U]. The owner or the editor picks the final value.

### 3.4 Neon (Better-Mic today, 1:1 target)

Every value comes from `<workspace>\Better-Mic\src\styles.css:1-23, 77-89, 340-348, 363-370` [V].

| styles.css | Neon token |
|---|---|
| `--pop: rgba(16,20,26,0.6)` | `levels.regular.tint` and `levels.thick.tint` = `#10141a99` |
| `--blur: blur(18px) saturate(1.35)` | `levels.regular.blur` = `levels.thick.blur` = 18. **`saturate(1.35)` has no Slint equivalent** (F1: blur only). Recorded as the known gap; S-D measures ΔE. |
| `border: 1px solid var(--line-strong)` = `rgba(255,255,255,0.14)` | `rim.width` 1; `inner = mid = end = #ffffff24` (a solid line, on purpose); `rim.outer` `#00000000` |
| `.card` / `.panel` `border: 1px solid var(--line)` = 0.07 | `levels.lite` overrides `rim` with `#ffffff12` ×3; `levels.lite.tint` `#00000000` |
| `box-shadow: 0 8px 24px rgba(0,0,0,0.45), 0 0 18px -10px rgba(46,230,214,0.3)` | `shadow` `#00000073` / 24 / 8; `glow` `#2ee6d64d` / 18 / spread −10 |
| `.modal` shadow `0 12px 36px rgba(0,0,0,0.55), 0 0 22px -10px rgba(46,230,214,0.35)` | `levels.thick` overrides `shadow` `#0000008c` / 36 / 12 and `glow` `#2ee6d659` / 22 / −10 |
| `.backdrop` `rgba(0,0,0,0.55)` | `scrim` `#0000008c` |
| `--r: 4px` | `radius.control` = `radius.surface` = 4, `pill: false` |
| specular, sheen, noise, lens | all 0 |
| `.toast` `border-left: 2px solid var(--accent)` | `toast-accent-edge: true` (widget flag) |
| window `acrylic` (`tauri.conf.json`, DESIGN §0) | `window-backdrop: "acrylic"` |
| (legibility) | `legibility.mode: "warn"`, so today's α 0.6 is kept, not clamped |

Neon's non-glass tokens (`--glow`, `--glow-soft`, `--accent-soft`, `--danger`, `--warn`, the hover border colour) stay as they are in DESIGN §4c.

---

## 4. Accessibility and fallbacks

### 4.1 Text contrast over glass (WCAG 2.x AA: 4.5:1 body, 3:1 large text and icons)

The kit cannot read the pixels under (a) glass, so it uses the worst case. For each blurred level, the resolver computes the minimum tint alpha such that `text-on-glass` and `dim-on-glass` reach 4.5:1 over `legibility.backdrop`. A blur never makes a backdrop brighter than its brightest pixel. With `mode: enforce` it clamps the alpha up to that minimum; the editor shows the clamp. Composite = `α·tint + (1−α)·backdrop`, per channel in sRGB-encoded space [U: renderers may blend in another space; S-D measures it].

Computed for the defaults (method: WCAG relative luminance of the composite, then `(L1+0.05)/(L2+0.05)`):

| Theme | Level tint | Worst backdrop | `text-on-glass` | `dim-on-glass` | Minimum α found | Default α |
|---|---|---|---|---|---|---|
| Liquid Dark | `#121821` | white | `#eef1f5` ≈ 7.7:1 at α 0.78 | `#b8c0cc` 4.8:1 at α 0.78; 4.47:1 at α 0.76 | ≈ 0.765 | 0.78 (`c7`) |
| Liquid Light | `#f6f8fb` | black | `#14171c` passes from α ≈ 0.51 | `#4a5260` 4.6:1 at α 0.80 | ≈ 0.79 | 0.80 (`cc`) |
| Neon | `#10141a` | (warn only) | `#eceff3` 4.3:1 at α 0.6 over white (fails) | `#8a94a3` 2.1:1 over the accent `#2ee6d6` (fails) | – | 0.60, as today |

So Neon keeps today's contrast, which fails on bright backdrops. The editor flags this, and the theme still loads 1:1. A theme can relax the floor by naming a darker `legibility.backdrop` when the app guarantees its palette. Over the `clear` material (lenses), text needs a dim pill (`levels.solid` at α ≥ the regular floor) or icons at 3:1. The lens shader can also measure the blurred backdrop's luminance and raise its tint locally [U, a stretch goal in S-D].

### 4.2 Windows settings

| Setting | How the kit reads it | Effect |
|---|---|---|
| **Transparency effects off** | `Windows.UI.ViewManagement.UISettings.AdvancedEffectsEnabled` ("whether the system Transparency effects setting is enabled") [V] [MS Learn](https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings.advancedeffectsenabled), plus its `AdvancedEffectsEnabledChanged` event [U name]. `windows` 0.62 features `UI_ViewManagement`, `Foundation`. The event arrives on a background thread → `slint::invoke_from_event_loop`. | Effective quality `off`: every material resolves to `solid`; rim is a 1 px gradient, specular 0, no blur, no lens; `window-backdrop: none`. Mirrors Apple's Reduce Transparency, which makes glass "frostier", more opaque [V] [WWDC25 219 @18:22](https://developer.apple.com/videos/play/wwdc2025/219/?time=1102). |
| **High contrast** | `SystemParametersInfoW(SPI_GETHIGHCONTRAST)` → `HCF_HIGHCONTRASTON` at start, and again on `WM_SETTINGCHANGE` through the winit message hook [U hook name in winit 0.30], or `AccessibilitySettings.HighContrastChanged` [U] | The kit builds a run-time "High contrast" theme from `GetSysColor` (`COLOR_WINDOW`, `COLOR_WINDOWTEXT`, `COLOR_HIGHLIGHT`, `COLOR_HIGHLIGHTTEXT`, `COLOR_BTNFACE`, `COLOR_GRAYTEXT`, `COLOR_HOTLIGHT`). Glass is off, gradients are off, borders are 2 px solid, focus is 2 px `COLOR_HIGHLIGHT`. It overrides the user theme while active. |
| **Animations off** | `UISettings.AnimationsEnabled` [U] | Glass has no motion by default. Popover open and close fades drop to 0 ms. |

These live in `nuk-shell`, new feature `system-appearance`. It calls `ThemeStore::set_system_overrides { transparency, high_contrast, animations }`, so apps without the feature simply ignore the system settings.

### 4.3 The quality ladder and reduced effects

Effective quality = min(theme `quality`, app setting, user setting, system override, auto-detect).

| Quality | Blur | Tint | Rim / specular | Noise | Lens |
|---|---|---|---|---|---|
| `full` | per level | per level (after the floor) | yes / yes | yes | yes, if `nuk-glass` |
| `reduced` | 0 | α raised to max(level α, 0.92) | yes / yes | no | no (`clear` → `regular` rules) |
| `off` | 0 | `levels.solid.tint` | 1 px / no | no | no |
| high contrast | 0 | system colours | 2 px solid / no | no | no |

Auto-detection lowers to `reduced` when:

- (1) the renderer is the software renderer, which draws `backdrop-blur` rectangles without blur (F1);
- (2) the wgpu adapter is a CPU adapter (WARP) [U how to read the adapter type from the notifier's `device`/`instance`];
- (3) the frame watchdog fires: glass on, at least 60 consecutive redraws with UI-thread p95 > 8 ms or GPU time > 8 ms → step down one rung and log it once. It never steps back up within the session.

The user can force any rung in each app's settings.

---

## 5. Performance budget

Ceilings from DESIGN §6:

- S-A (preview): UI-thread p95 ≤ 3.0 ms, ≤ 0.40 cores, GPU 3D ≤ 10%.
- S-B (Better-Mic screen): idle ≤ 0.002 cores, meters at 30 Hz ≤ 0.04 cores, GPU ≤ 2%, working set ≤ 110 MB.

S-A's baseline with one frosted 320×240 popover over the 1080p60 video: UI p95 1.0 ms on FemtoVG and 2.71 ms on Skia, GPU 3D 1.4–1.7% for the whole app [V] S-A. The popover's own share was not isolated.

**Cost model [U, S-D fits it].** A blurred surface costs about its footprint `(w + 6σ) × (h + 6σ)` in physical px, times about 4 passes (copy, blur x, blur y, composite; F2). Above σ = 8 device px, FemtoVG switches to a pyramid, which caps the tap count. A lite surface costs 4–6 primitives and no read-back. A lens costs its footprint: a 2× downsample, 2 blur passes and 1 shading pass.

Footprints (computed; regular σ 8, thick σ 12, logical sizes from the current CSS):

| Element (logical size) | 1920×1080 @ 100% | 2560×1440 @ 150% |
|---|---|---|
| Menu 300×360, regular | 142 k px | 319 k px |
| Select list 280×320, regular | 121 k | 272 k |
| Dialog 460×300, thick | 198 k | 445 k |
| Toast 420×44, regular | 43 k | 97 k |
| Drawer overlay 360×800, thick | 377 k | 848 k |
| Screen | 2.07 M | 3.69 M |

**Budget, which the kit's widgets and S-D must meet:**

| Item | 1080p @ 100% | 1440p @ 150% |
|---|---|---|
| Sum of blurred footprints visible at once | ≤ 0.5 screen (1.04 M px). The worst real case (dialog + select + toast) is 362 k = 17%. | ≤ 0.5 screen (1.84 M). The worst real case (drawer + select + toast) is 1.22 M = 33%. |
| GPU time per regular menu-sized surface, dev machine | ≤ 0.08 ms | ≤ 0.18 ms |
| GPU time per lens (`nuk-glass`) | ≤ 0.05 ms | ≤ 0.10 ms |
| GPU time per lite surface | ≤ 0.01 ms | ≤ 0.02 ms |
| Total glass GPU time per redraw, worst kit screen | ≤ 0.5 ms | ≤ 1.0 ms |
| Added GPU 3D utilisation, continuous redraw (video under glass) | ≤ +2 pp | ≤ +4 pp |
| Added UI-thread p95 (draw calls, lens encode, geometry read) | ≤ 0.3 ms with 3 regular + 20 lite + 4 lenses | same |
| Static screen (nothing animating) | **0** extra CPU and GPU: glass adds no timer or animation | same |
| Memory | (a): ≤ +1 MB; lens: ≤ +12 MB at 1080p (the `shown` texture 8.3 MB + scratch) | lens: ≤ +20 MB |
| Exe size | (a): ≤ +30 KB; `nuk-glass`: ≤ +150 KB [U] | – |

How this keeps DESIGN §6:

- S-B's screen redraws only the meters at 30 Hz, and no glass sits over the meters (the toast floats above the footer, `styles.css:363-364`). So the glass cost there is ≈ 0.
- S-A's Skia margin is only 0.29 ms (2.71 vs 3.0). Glass work is mostly GPU-side, but the 0.3 ms UI allowance could exhaust that margin on Skia. S-D measures it, and the Skia `write_texture` fix from S-A ("staging" upload) is a precondition for Skia + lens.
- Machines weaker than the dev machine are not measured here. The quality watchdog (4.3) is the guard.

---

## 6. Spike S-D: liquid glass in Slint 1.19.1

**Question it settles:** does the (c) design meet the owner's three requirements visibly on both renderers, stay inside the budget in section 5, fall back cleanly, and let Neon match Better-Mic?

**Precondition: start only after the current measurement run on this machine has finished.** S-D runs GPU-heavy workloads.

### 6.1 Layout

```
<repo>\spikes\
├─ slint-glass\                         S-D, own Cargo project, empty [workspace], own target dirs per renderer
│  ├─ Cargo.toml  build.rs
│  ├─ src\main.rs        args, scenes, rendering notifier (pattern of S-A main.rs)
│  ├─ src\theme.rs       serde GlassTokens ↔ Slint structs, resolver (floor, quality), F5 reload of themes\*.json
│  ├─ src\video.rs       copy of S-A gpu.rs (NV12 → RGBA into `clean`)
│  ├─ src\lens.rs        LensCompositor (copy → blur scratch → lens pass), wgpu timestamp queries if available
│  ├─ src\lens.wgsl      blur (separable) + lens shader
│  ├─ src\appearance.rs  UISettings.AdvancedEffectsEnabled (+ event), SPI_GETHIGHCONTRAST, --simulate
│  ├─ src\rec.rs         copy of S-A rec.rs (per-frame CSV)
│  ├─ ui\glass.slint     GlassSurface candidate (materials; rim builds R1/R2/R3)
│  ├─ ui\scenes.slint    panel scene, video scene, backdrops
│  ├─ ui\noise.png       64×64 noise tile
│  └─ themes\liquid-dark.json  liquid-light.json  neon.json   (section 3)
├─ common\measure\glass-check\          capture + metrics + contact sheets (pattern of blur-check)
└─ results\glass\                       CSVs, PNGs, profiles, sheets, summary.md
```

### 6.2 Crates (exact)

```toml
# slint-glass/Cargo.toml
[dependencies]
slint = { version = "=1.19.1", default-features = false, features = ["std", "compat-1-18", "backend-winit", "accessibility", "unstable-wgpu-30", "unstable-winit-030"] }
nv12-source = { path = "../common/nv12-source" }
triple_buffer = "9.0.1"
bytemuck = { version = "1", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
# Feature-unification shim only, as in S-A: never `use wgpu::`; everything goes through slint::wgpu_30::wgpu.
wgpu = { version = "30", default-features = false, features = ["wgsl"] }

[target.'cfg(windows)'.dependencies]
windows = { version = "0.62", features = ["Foundation", "UI_ViewManagement", "Win32_Foundation", "Win32_UI_Accessibility", "Win32_UI_WindowsAndMessaging", "Win32_Graphics_Gdi", "Win32_System_Threading", "Win32_System_ProcessStatus"] }

[build-dependencies]
slint-build = "=1.19.1"

[features]
default = ["lens"]
lens = []                                   # the wgpu lens pass; build without it for the fallback row
skia = ["slint/renderer-skia"]
femtovg-wgpu = ["slint/renderer-femtovg-wgpu"]
software = ["slint/renderer-software"]      # reduced-effects auto-detect row only

[workspace]

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
panic = "unwind"
```

```toml
# common/measure/glass-check/Cargo.toml (same as blur-check)
[dependencies]
png = "0.18"
[target.'cfg(windows)'.dependencies]
windows = { version = "0.62", features = ["Win32_Foundation", "Win32_Graphics_Gdi", "Win32_Storage_Xps", "Win32_UI_WindowsAndMessaging", "Win32_System_Threading"] }
[workspace]
```

Builds (as S-A):

```powershell
cargo build --release --features skia                               --target-dir target/skia
cargo build --release --features femtovg-wgpu                       --target-dir target/femtovg-wgpu
cargo build --release --no-default-features --features femtovg-wgpu --target-dir target/femtovg-nolens
cargo build --release --no-default-features --features software     --target-dir target/software
```

### 6.3 Steps

1. **Scaffold** from S-A: copy `gpu.rs`, `rec.rs`, the notifier skeleton and the `--freeze-after` / `--control-stdin` harness.
2. **Tokens**: `theme.rs` with the section 3 schema; the resolver (legibility floor and quality ladder); F5 reloads the JSON. Log the time from key press to `AfterRendering`.
3. **`GlassSurface` (a)**: the layers from 1.5; materials; rim builds R1/R2/R3 behind `--rim`. The specular conic ring is bound to `specular.angle`.
4. **Panel scene** (`--scene panel`). The backdrop is a test board:
   - left half: a Better-Mic replica (toolbar, a FilterCard, meters animated at 30 Hz);
   - right half: vertical black/white 4 px stripes, a white patch, a black patch, a 50% grey patch, and a line of 13 px text.
   - Glass on top: a menu, an open select list, a toast, a dialog (key `D`), a segmented control, buttons, the title bar and 2 cards.
   - Every surface can be moved over the stripes, the patches or the app replica (`--place stripes|white|black|grey|app`).
5. **Video scene** (`--scene video`): the S-A pipeline at 1080p60 with compare on.
   - Lenses (c): the compare grip (a 44 px circle) and two overlay chips.
   - A regular (a) popover over the video (`B`).
   - `--count N` tiles N regular 320×240 surfaces over the video, for scaling.
6. **Lens pass** (`--lens on|off`), debug stages (`--debug-stage clean|blur|lens|final`), `--refraction/--fringe/--blur` overrides via stdin.
7. **System appearance**: read and subscribe as in 4.2. `--simulate transparency-off|high-contrast` for the scripted runs, plus one manual run with the real Windows toggles.
8. **`glass-check`**:
   - Launch the exe frozen (`--freeze-after 90`) and drive states over stdin. Capture the client area with BitBlt (window topmost). Save the PNGs.
   - Compute the metrics in 6.5. Write `results\glass\*.csv` and `summary.md`.
   - Compose the contact sheets.
   - Read the geometry from the app's `GLASS <name> x y w h r` lines (as S-A's `POPOVER` line).
9. **Runs** (6.4), then fill the results table in `spikes\README.md`.

Estimate: 4–5 developer days [U].

### 6.4 Run modes and measurements

| Run | Variants | Measured |
|---|---|---|
| Look | {skia, femtovg-wgpu} × {liquid-dark, liquid-light, neon} × {R1, R2, R3 (Skia only)}, panel scene, frozen | glass-check metrics (6.5); screenshots |
| Scaling | video scene, `--count 0,1,3,6,12`, `--lens off,on`, at 1920×1080 @ 100% and 2560×1440 @ 150% (`SLINT_SCALE_FACTOR=1.5` [U env name], or Windows scaling 150%), both renderers, 120 s each after 10 s warm-up, 3 runs, keep the median | UI-thread p95 and p99 (`rec.rs` CSV, as in S-A); `run-sampler.ps1` CPU cores, GPU 3D %, private and working set; lens GPU time from timestamp queries when the device has `TIMESTAMP_QUERY` [U whether `WGPUSettings` can request it], else A/B GPU %. Fit cost per surface = slope over N. |
| S-B-like | panel scene, meters at 30 Hz, menu and toast open; 60 s idle (meters stopped), 60 s at 30 Hz | CPU cores, GPU % |
| Theme | F5 cycling liquid-dark → liquid-light → neon; editing a glass token in the JSON | key-to-`AfterRendering` ms |
| Fallbacks | `--simulate transparency-off`, `--simulate high-contrast`, `--glass reduced`, `target\software`, `target\femtovg-nolens`, one manual run with the real Windows toggles | screenshots, metrics |
| Neon parity | `neon.json` menu, select list, dialog, toast vs the running Better-Mic Tauri build (or the S-B baseline copy if built), same window size, same content under the popover | ΔE2000 over the surface region |
| Soak | video scene, 4 lenses + 3 regular, 10 min | memory growth |

### 6.5 Pass/fail

| # | Check | Pass |
|---|---|---|
| **G1** | **Rim is a gradient, not a line** (req. 1). Over the grey patch, sample the luminance across the edge on 4 normals (top, right, bottom, left mid-points), from 4 px outside to 8 px inside; physical px; both scales. Save `rim-profile-<variant>.csv` and an SVG plot. | Inside the rim band (`rim.width` ± 1 px): (i) brightness decreases monotonically inwards over ≥ 3 samples at 150% and ≥ 2 at 100%; (ii) no single step carries > 60% of the band's total change; (iii) total change 6–40 LSB (visible but subtle). **Control:** Neon's solid 1 px border must **fail** (ii), which proves the metric tells a line from a gradient. |
| **G2** | **Specular present and subtle** (req. 2). Sample the rim band along the perimeter in 10° bins (polar about the centre). | Peak bin within ±20° of `specular.angle` ≥ baseline + 12 LSB and ≤ baseline + 50 LSB; back lobe within ±20° of angle + 180 is above baseline + 4 and below the peak; bins at angle ± 90° within 3 LSB of baseline. With `specular.intensity = 0` the peak drops to ≤ 2 LSB. Changing `angle` live moves the peak (proves token binding, F6). |
| **G3a** | **Blur before lens effects, (a) path** (req. 3). Stripes under a regular menu: blur on vs tint-only (`blur 0`, S-A method). | Laplacian variance drop ≥ 80% (S-A criterion), **and** the G1 rim profile with blur on equals the one with blur off within ±2 LSB per sample (the rim is drawn after the blur, not blurred with it). |
| **G3b** | **Blur before refraction, (c) path** (req. 3). Stripes under a 240×56 lens, `refraction 0.55`, `blur 3`. Debug stages `blur`, `lens`, `final`. | (i) The `blur` stage shows the scratch blurred and **not displaced**. (ii) With `refraction 0` vs 0.55, stripe positions in the bevel zone shift by ≥ 3 px (refraction is real). (iii) In the zone where the bevel compresses the image by factor k ≥ 1.5, the 10–90% edge width of the stripes is ≤ width_flat / 1.3. Blur-then-displace compresses the blur with the image; displace-then-blur would keep the flat width. (iv) The encoder order in `lens.rs` is copy → blur → lens (code check). |
| G4 | Chromatic fringe (lens) | At `fringe 0.3`, the R and B edge positions of a white stripe differ by ≥ 1 px at the rim and by < 0.5 px at the lens centre; at `fringe 0` both < 0.5 px. |
| G5 | Contrast | Text-core vs surround pixels in screenshots over the white, black and grey patches. Liquid Dark and Light: body text ≥ 4.5:1 and icons ≥ 3:1 on every regular and thick surface. Neon: recorded, warn only. The measured minimum α agrees with 4.1 within ±0.03 (else record the renderer's blend space). |
| G6 | Neon parity | Mean ΔE2000 ≤ 2.0 and p95 ≤ 5.0 over each surface region vs Better-Mic. Record how much of the residual comes from the missing `saturate(1.35)`: rerun Better-Mic with the saturate removed in a scratch copy of the CSS, never the original. |
| G7 | Transparency off / high contrast / reduced / software | Transparency off: no blur (variance equal to solid), tint opaque, within 1 frame of the event (manual run) or at once with `--simulate`. HC: system colours, 2 px borders, FastPass 0 failures. `reduced` and the software build: readable solid surfaces, G5 holds. |
| G8 | Fallback without `nuk-glass` | `target\femtovg-nolens` builds and runs. Lens elements draw as regular (a) glass. No wgpu glass code in the binary (exe size down). |
| G9 | Performance, 1080p @ 100% | Section 5 budget rows: per regular surface ≤ 0.08 ms GPU, per lens ≤ 0.05 ms, UI-thread p95 added ≤ 0.3 ms, GPU 3D added ≤ +2 pp. With `--count 3 --lens on`, every S-A row still passes on at least the renderer S-A picks. |
| G10 | Performance, 1440p @ 150% | Per regular surface ≤ 0.18 ms, per lens ≤ 0.10 ms, GPU added ≤ +4 pp, UI-thread p95 added ≤ 0.3 ms. |
| G11 | Idle and S-B-like | Static: ≤ 0.002 cores (unchanged vs glass off); meters at 30 Hz: ≤ 0.04 cores, GPU ≤ 2%. |
| G12 | Memory and size | Lens: ≤ +12 MB private at 1080p; soak growth ≤ 5 MB. Exe: (a) ≤ +30 KB vs a no-glass build of the panel scene; lens ≤ +150 KB. |
| G13 | Live theming | Any glass token edit or F5 switch applies in ≤ 100 ms without a restart (the S-B row). |

**Verdict:**

- S-D passes if G1–G3 (the owner's requirements) and G5, G7, G8, G9 and G11 pass on at least the renderer S-A picks.
- G6 failing only by the saturate gap is a pass with a recorded deviation, and goes to owner question 3.
- G10 failing alone raises the weak-GPU risk, and the watchdog thresholds get tuned. It does not block.
- The rim build (R1/R2/R3) that wins G1 on each renderer becomes the kit's.

### 6.6 Side-by-side screenshot set

`glass-check --sheet` writes `results\glass\sheet-<element>.png` for menu, select list, dialog, toast, title bar, card, segmented, buttons and the video lens:

- **Columns:** Neon (current frosted look) · Liquid Dark · Liquid Light · Liquid Dark `reduced` · Liquid Dark transparency-off · Better-Mic Tauri reference (menu, select, dialog and toast only).
- **Rows:** backdrop = app replica · stripes · white patch · black patch.
- Each cell is a 1:1 crop with a 24 px margin, labelled with renderer, scale and theme.
- Extra sheets:
  - `sheet-rim.png`: 8× zoom of the top-left corner for R1/R2/R3, with the rim profile plot beside it.
  - `sheet-order.png`: debug stages `clean | blur | lens | final` for G3b.

---

## 7. Changes to the kit phases

The brief refers to "Phase 3 widgets" and "Phase 4 themes and editor". That phase plan is not in either repo; the closest is DESIGN §7's "Kit v0.1". So the changes are listed as deltas to those two phases, and to DESIGN.md.

**Phase 3, widgets:**

- **Added first:** `ui/glass.slint` (`GlassSurface`, `Material`) and `ui/glass/noise.png`. Popover, Menu, Select, Dialog, Toast, Drawer, TitleBar, Card, Segmented and Button are built on it. Each widget contract gains `material: Material` (default `auto` = the table in section 2).
- **Widget rules:** glass-on-glass is forbidden (rows are fills); a focus ring outside the shape; radius from `radius.*`; capsule buttons when `radius.pill`; Toast's accent edge is a theme flag.
- **New crate `nuk-glass`** (opt-in, wgpu through `slint::wgpu_30`, plus the WGSL feature shim): `LensCompositor`. `nuk-video` gets the feature `glass` (the `clean`/`shown` textures and `VideoView.lenses`). It moves to the Better-Cam migration step (DESIGN §7, order 4), together with `nuk-video`.
- **`nuk-shell` feature `system-appearance`**: transparency, high contrast, animations → `ThemeStore` overrides.
- **Gallery:** a glass page with the S-D backdrop board and a material × theme grid. It is used for screenshots and a11y checks.
- **Moves earlier:** the S-D measurement tool (`glass-check`) becomes the kit's visual regression check for glass (rim profile, specular, contrast) in `tests/`.

**Phase 4, themes and editor:**

- **Themes shipped:** `themes/liquid-dark.json` (**kit default**), `themes/liquid-light.json`, `themes/neon.json` (Better-Mic 1:1). High contrast is generated at run time. DESIGN §4a's `dark.json` / `light.json` become these three files.
- **`schema.json`:** the `glass`, `radius`, `window-backdrop`, `text-on-glass` and `dim-on-glass` keys with the ranges in 3.1. `pop` and `blur` are removed (Neon carries their values in `glass.levels`).
- **`ThemeStore`:** the resolver (legibility floor, quality ladder, system overrides, watchdog), and validation errors that point to the JSON path.
- **Theme editor, new "Glass" section:**
  - Per-level blur, tint (colour + α) and sheen.
  - Rim width and the 4 colours; specular intensity, an angle dial, spread and back lobe.
  - Lens refraction, depth and fringe, greyed out with a note when the app has no `nuk-glass`.
  - Noise; quality preview (full / reduced / off / high contrast).
  - A preview backdrop chooser: app, stripes, white, black, and video when present.
  - A live contrast readout per text token with pass/fail, and a "clamped by legibility floor" badge.
  - Every edit applies live (G13).

**DESIGN.md edits for the orchestrator** (not made here; this session may only write in `docs\design\`):

- §2 "Blur / frosted": add F2 (FemtoVG blurs, measured), F9 (no custom shaders, #10887) and F10 (the notifier exposes no frame).
- §3a: add `nuk-glass` to the heavy-dependency crates, and `system-appearance` to the `nuk-shell` features.
- §4a: the tree gains `crates/nuk-glass/`, `ui/glass.slint`, and the three theme files.
- §4c: the theme JSON example uses `glass.levels.regular` instead of `pop` / `blur`.
- §6: add S-D (this section 6). §6.3 S-B loads `themes\neon.json` instead of `dark.json`.
- §7: Kit v0.1 includes `GlassSurface`; Better-Cam's step includes `nuk-glass`.
- Open questions: add section 9 below.

---

## 8. Risks

| # | Risk | Mitigation |
|---|---|---|
| G-R1 | No refraction over ordinary UI while Slint lacks custom shaders (F9). The "liquid" part shows only over video and kit-owned images. | The three stated requirements do not need it. Tokens are backend-neutral. Track #10887 and #612; owner question 1. |
| G-R2 | Renderer differences: R3 is Skia only; blend space and conic-gradient anti-aliasing may differ, so the look differs between Skia and FemtoVG. | S-D picks the rim build per renderer and measures contrast per renderer. The default renderer is still open (S-A run in progress). |
| G-R3 | The legibility floor makes the blurred levels fairly opaque (α 0.78 dark, 0.80 light), which is less "glassy". | Rim, specular and sheen carry the look. A theme may name a darker `legibility.backdrop` when the app controls its palette. Owner question 2. |
| G-R4 | Skia's UI-thread p95 margin in S-A is 0.29 ms. | Glass is GPU-side; the staging-upload fix from S-A comes first; S-D G9 checks it. |
| G-R5 | Weak GPUs and iGPUs are not measured (the dev machine has an RTX 5080). | The quality watchdog and `reduced`. Run S-D once on WARP (`--backend` with a fallback adapter [U]) as a pessimistic proxy. Owner question 5. |
| G-R6 | Neon cannot reproduce `saturate(1.35)`. | G6 quantifies it. Owner question 3. |
| G-R7 | `nuk-glass` depends on `unstable-wgpu-30` (DESIGN R1). | Same containment as `nuk-video`: about 400 lines, one kit tag per Slint bump. |
| G-R8 | Animated content under a blurred surface re-blurs every frame (F5). | Layout rule: no blurred glass over meters or plots (only the toast floats near them, and it does not overlap them). The budget counts footprints. |
| G-R9 | Rim crispness at 100% scale: 1.5 logical px gives only 1–2 physical px of gradient. | G1 accepts ≥ 2 samples at 100%. The editor allows `rim.width` up to 4. |
| G-R10 | The lens geometry is read from Slint in `BeforeRendering` (as S-A's popover). An open or close animation may lag a frame [U]. | Popovers are not lenses. Lenses sit on controls inside the video. |

---

## 9. Open questions for the owner

1. **Refraction scope.** Accept refraction only over video and kit-owned images, with frosted + gradient rim + specular glass everywhere else (recommended)? Or fund a Slint patch, or an upstream contribution to #10887 / #612, to get refraction on menus and dialogs too? A local patch means maintaining a fork.
2. **Legibility policy.** Worst-case floor on any backdrop (α ≈ 0.78 dark / 0.80 light, recommended for a reusable kit)? Or a per-app palette floor (more transparent glass, the app guarantees no bright content under glass)?
3. **Neon parity.** Is the missing `saturate(1.35)` acceptable if G6 shows mean ΔE ≤ 2? Otherwise Neon needs option (d).
4. **Window backdrop.** The Liquid default uses Mica; Better-Mic uses acrylic today. Change Better-Mic's window to Mica under the Liquid theme?
5. **Low-end test machine.** Is there an iGPU or older GPU to run S-D's scaling rows on? Otherwise WARP is the only weak-device proxy.
6. **Shape change.** Liquid uses 14 px surface radii and capsule buttons (today: 4 px). This changes layout slightly, though hit targets stay the same. OK as part of "completely change the look"?

---

## Sources

- Slint 1.19.1 sources (local registry): `i-slint-compiler-1.19.1` (`builtin_elements.rs`, `parser/expressions.rs`, `passes/resolving.rs`, `tests/lower_backdrop_blur.rs`), `i-slint-core-1.19.1` (`api.rs`, `partial_renderer.rs`), `i-slint-renderer-skia-1.19.1` (`itemrenderer.rs`, `wgpu_30_surface.rs`), `i-slint-renderer-femtovg-1.19.1` (`itemrenderer.rs`, `wgpu.rs`), `femtovg-0.28.0/src/filters.rs`, `slint-1.19.1/lib.rs`.
- Slint issues: https://github.com/slint-ui/slint/issues/10887 , https://github.com/slint-ui/slint/issues/13502 , #612.
- S-A: `<repo>\spikes\README.md`, `spikes\slint-preview\`.
- Reference video: "WebGPU :: Re-Creating Apple's Liquid Glass", arya 3d, https://www.youtube.com/watch?v=lq-ikfNVx7g (title via oEmbed; chapter "Refraction: bending the page" at 5:31; no description or repo found).
- Recreations: https://github.com/ybouane/liquidglass , https://kube.io/blog/liquid-glass-css-svg/ , https://html-in-canvas.dev/liquid-glass-effect/ , https://github.com/jeantimex/glass-effect-webgpu , https://github.com/naughtyduk/liquidGL .
- Apple: WWDC25 "Meet Liquid Glass" https://developer.apple.com/videos/play/wwdc2025/219/ (glass on glass @13:24, accessibility @18:22); variants write-up https://joshcusick.substack.com/p/apples-liquid-glass-seemed-like-a-disaster-until-i-looked-closer .
- Windows: `UISettings.AdvancedEffectsEnabled` https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings.advancedeffectsenabled .
- Current look: `<workspace>\Better-Mic\src\styles.css` (read only).
