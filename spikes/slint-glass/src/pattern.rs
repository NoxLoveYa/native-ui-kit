//! The synthetic `clean` texture of `--scene lens-test` (texture px, 1920x1080 by default). Four regions, all exact so that
//! glass-check can reason about positions:
//!   A  x 0..960,    y 0..360    wide bars, period 96: luma 40 for x%96 < 48, 220 otherwise (edges every 48 px; G3b)
//!   B  x 0..960,    y 360..720  flat grey 128 (rim profile and specular polar bins over a lens; G1c, G2c)
//!   C  x 960..1920, y 0..360    4 px black / white stripes, period 8 (blur visibility)
//!   D  x 960..1920, y 360..720  black with 12 px white stripes, period 48, white where (x-960)%48 < 12 (chromatic fringe; G4)
//!   rest                        flat grey 100

pub fn pixel(x: u32, y: u32) -> [u8; 3] {
    let (a, b) = if x < 960 { (0, 0) } else { (1, 0) };
    let _ = b;
    match (a, y) {
        (0, 0..=359) => {
            let v = if x % 96 < 48 { 40 } else { 220 };
            [v, v, v]
        }
        (0, 360..=719) => [128, 128, 128],
        (1, 0..=359) => {
            let v = if (x - 960) % 8 < 4 { 0 } else { 255 };
            [v, v, v]
        }
        (1, 360..=719) => {
            let v = if (x - 960) % 48 < 12 { 255 } else { 0 };
            [v, v, v]
        }
        _ => [100, 100, 100],
    }
}

pub fn rgba(w: u32, h: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = pixel(x, y);
            v.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_edges_are_every_48_px() {
        assert_eq!(pixel(0, 10)[0], 40);
        assert_eq!(pixel(47, 10)[0], 40);
        assert_eq!(pixel(48, 10)[0], 220);
        assert_eq!(pixel(95, 10)[0], 220);
        assert_eq!(pixel(96, 10)[0], 40);
        assert_eq!(pixel(288, 10)[0], 40); // 288 = 3 * 96, an edge (light to dark)
        assert_eq!(pixel(287, 10)[0], 220);
    }

    #[test]
    fn regions() {
        assert_eq!(pixel(300, 400), [128, 128, 128]);
        assert_eq!(pixel(960, 10)[0], 0);
        assert_eq!(pixel(964, 10)[0], 255);
        assert_eq!(pixel(960, 400)[0], 255);
        assert_eq!(pixel(972, 400)[0], 0);
        assert_eq!(pixel(1248, 400)[0], 255); // 960 + 6 * 48
        assert_eq!(pixel(1247, 400)[0], 0);
        assert_eq!(pixel(10, 900), [100, 100, 100]);
    }

    #[test]
    fn buffer_size() {
        assert_eq!(rgba(64, 64).len(), 64 * 64 * 4);
    }
}
