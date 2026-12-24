//! "Lumen", the app of the sample: it runs without a window until `--quit` ends it, and `--icon <file>` draws its icon.
//! With `LUMEN_SAVES=2000` it has 2000 ms of work left when it is told to quit.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{env, error::Error, fs, sync::mpsc, thread, time::Duration};

use nuk_desktop::single_instance::{Instance, acquire_with_signal};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if let [flag, file] = &args[..]
        && flag == "--icon"
    {
        return Ok(fs::write(file, icon()?)?);
    }
    // Every folder it is installed to is an app of its own: the test has one beside that of the sample.
    let exe = env::current_exe()?.to_string_lossy().replace('\\', "/");
    let (tell, told) = mpsc::channel();
    let first = acquire_with_signal(&exe, move || {
        let _ = tell.send(());
    })?;
    if matches!(first, Instance::First(_)) && args.is_empty() {
        told.recv()?;
        let saves = env::var("LUMEN_SAVES").ok().and_then(|ms| ms.parse().ok());
        thread::sleep(Duration::from_millis(saves.unwrap_or(0)));
    }
    Ok(())
}

/// A low sun over water, in the sizes Windows asks for from 100 to 200 %.
fn icon() -> Result<Vec<u8>, png::EncodingError> {
    const SIZES: [u32; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let pictures = SIZES
        .map(picture)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let count = SIZES.len() as u16;
    let mut ico = [0, 1, count].map(u16::to_le_bytes).concat();
    let mut offset = 6 + 16 * u32::from(count);
    for (size, picture) in SIZES.iter().zip(&pictures) {
        let side = *size as u8; // 256 is written as 0.
        ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend((picture.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += picture.len() as u32;
    }
    ico.extend(pictures.concat());
    Ok(ico)
}

fn picture(size: u32) -> Result<Vec<u8>, png::EncodingError> {
    const FINE: u32 = 6;
    let mut pixels = Vec::new();
    for i in 0..size * size {
        let mut sum = [0.0; 4];
        for j in 0..FINE * FINE {
            let at = |pixel, part| (pixel as f32 + (part as f32 + 0.5) / FINE as f32) / size as f32;
            let [r, g, b, a] = colour(at(i % size, j % FINE), at(i / size, j / FINE));
            for (sum, part) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                *sum += part;
            }
        }
        let cover = sum[3].max(1e-6);
        pixels.extend(sum[..3].iter().map(|c| (c / cover) as u8));
        pixels.push((255.0 * sum[3] / (FINE * FINE) as f32) as u8);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&pixels)?;
    Ok(out)
}

/// Red, green, blue to 255 and cover to 1, at a point from 0 to 1.
fn colour(x: f32, y: f32) -> [f32; 4] {
    // How far outside a bar with round ends, or a rounded square, around the middle of the picture.
    let outside = |cy: f32, half_w: f32, half_h: f32, round: f32| {
        let dx = ((x - 0.5).abs() - half_w + round).max(0.0);
        let dy = ((y - cy).abs() - half_h + round).max(0.0);
        dx.hypot(dy) - round
    };
    if outside(0.5, 0.5, 0.5, 0.23) > 0.0 {
        return [0.0; 4];
    }
    let sun = (x - 0.5).hypot(y - 0.55) < 0.27 && y < 0.55;
    let water = [(0.645, 0.27), (0.745, 0.17), (0.845, 0.075)];
    if sun
        || water
            .iter()
            .any(|(cy, w)| outside(*cy, *w, 0.027, 0.027) < 0.0)
    {
        let low = ((y - 0.28) / 0.6).clamp(0.0, 1.0);
        return [255.0, 206.0 - 62.0 * low, 112.0 - 52.0 * low, 1.0];
    }
    [30.0 + 16.0 * y, 42.0 + 14.0 * y, 62.0 + 24.0 * y, 1.0]
}
