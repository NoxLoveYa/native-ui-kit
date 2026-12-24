//! Every widget of the kit in every state, and one screen of each kind, in one window.

use slint::{ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer};

slint::include_modules!();
nuk::glue!(MainWindow);

/// Has the Kit do what the samples ask for: their theme and their messages.
pub fn connect(window: &MainWindow, kit: &nuk::Kit) {
    let gallery = window.global::<Gallery>();
    let themed = kit.clone();
    gallery.on_theme_picked(move |theme| {
        themed.set_theme(match theme {
            1 => nuk::Theme::Light,
            2 => nuk::Theme::Dark,
            _ => nuk::Theme::System,
        });
    });
    let kit = kit.clone();
    gallery.on_said(move |what| match what.as_str() {
        "delete" => kit.toast_undo("Deleted Harbour", || {}),
        "done" => kit.toast("Saved"),
        "stop" => kit.toast("Export stopped"),
        "accepted" => kit.toast("Renamed"),
        _ => {}
    });
}

/// Gives the window its pictures.
pub fn dress(window: &MainWindow) {
    let pictures = SKIES.map(landscape);
    window
        .global::<Gallery>()
        .set_pictures(ModelRc::from(pictures));
}

/// The top of the sky, the horizon, and the hills.
type Sky = [[f32; 3]; 3];

const SKIES: [Sky; 4] = [
    [[38., 52., 92.], [240., 154., 112.], [28., 30., 52.]],
    [[96., 158., 190.], [236., 226., 200.], [38., 78., 74.]],
    [[22., 26., 54.], [92., 108., 168.], [12., 16., 34.]],
    [[188., 116., 96.], [250., 214., 160.], [92., 44., 48.]],
];

/// Hills under a sky, so that the kit needs no picture files.
fn landscape([top, low, hills]: Sky) -> Image {
    const SIZE: (u32, u32) = (960, 540);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t);
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(SIZE.0, SIZE.1);
    for (i, pixel) in buffer.make_mut_slice().iter_mut().enumerate() {
        let x = (i as u32 % SIZE.0) as f32 / SIZE.0 as f32;
        let y = (i as u32 / SIZE.0) as f32 / SIZE.1 as f32;
        let mut colour = mix(top, low, (y / 0.7).min(1.0).powf(1.4));
        // Three rows of hills, the nearer the darker.
        for row in 1..=3 {
            let near = row as f32;
            let ridge = 0.44
                + near * 0.13
                + 0.05 * (x * (5.0 + near * 1.7) + near * 2.1).sin()
                + 0.02 * (x * (13.0 + near * 3.0) + near).sin();
            // Over one line of pixels, for a smooth edge.
            let inside = ((y - ridge) * SIZE.1 as f32 + 0.5).clamp(0.0, 1.0);
            colour = mix(colour, mix(low, hills, near / 3.0), inside);
        }
        let [r, g, b] = colour.map(|c| c as u8);
        *pixel = Rgb8Pixel { r, g, b };
    }
    Image::from_rgb8(buffer)
}
