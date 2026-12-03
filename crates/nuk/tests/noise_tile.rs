//! The glass noise tile (`ui/glass/noise.png`): a 64 x 64 zero-mean dither tile.
//!
//! Every texel is white or black with alpha |v|, v in [-1, 1], so the layer adds grain but no tint shift
//! (liquid-glass §1.5: the S-D noise was per-pixel white noise and brightened the surface). The tile is made of
//! (+a, -a) pairs, so the signed sum is exactly 0, then shuffled with a fixed seed.
//!
//! Regenerate (same pixels every time): `cargo test -p nuk -- --ignored write_noise_tile`.

use std::io::Cursor;

const SIDE: usize = 64;
const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/glass/noise.png");

/// xorshift64*: small, seeded, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// The signed alphas (positive = white, negative = black) of the whole tile, in texel order.
fn tile() -> Vec<i16> {
    let mut rng = Rng(0x6e75_6b5f_6e6f_6973);
    let mut v: Vec<i16> = Vec::with_capacity(SIDE * SIDE);
    for _ in 0..SIDE * SIDE / 2 {
        // alpha 1..=255: a triangular distribution (sum of two uniforms) keeps most texels weak and a few strong
        let a = (rng.next() % 128 + rng.next() % 128 + 1).min(255) as i16;
        v.push(a);
        v.push(-a);
    }
    for i in (1..v.len()).rev() {
        v.swap(i, (rng.next() % (i as u64 + 1)) as usize);
    }
    v
}

fn pixels(signed: &[i16]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(signed.len() * 4);
    for &s in signed {
        let c = if s > 0 { 255 } else { 0 };
        rgba.extend_from_slice(&[c, c, c, s.unsigned_abs() as u8]);
    }
    rgba
}

fn encode(signed: &[i16]) -> Vec<u8> {
    let rgba = pixels(signed);
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, SIDE as u32, SIDE as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();
    out
}

fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

#[test]
#[ignore = "helper: writes ui/glass/noise.png"]
fn write_noise_tile() {
    std::fs::write(PATH, encode(&tile())).unwrap();
}

/// The committed tile is the generated one, and it is zero-mean.
#[test]
fn noise_tile_is_zero_mean_and_matches_the_generator() {
    let committed = std::fs::read(PATH).expect("ui/glass/noise.png exists (cargo test -p nuk -- --ignored write_noise_tile)");
    let (w, h, px) = decode(&committed);
    assert_eq!((w, h), (SIDE as u32, SIDE as u32));
    // the pixels, not the file bytes: another `png` version may compress differently
    assert!(px == pixels(&tile()), "the committed tile differs from the generator");
    let mut sum = 0i64;
    let mut max = 0u8;
    for t in px.as_chunks::<4>().0 {
        assert!(t[0] == t[1] && t[1] == t[2] && (t[0] == 0 || t[0] == 255), "texels are white or black: {t:?}");
        assert!(t[3] > 0, "no empty texel");
        sum += if t[0] == 255 { i64::from(t[3]) } else { -i64::from(t[3]) };
        max = max.max(t[3]);
    }
    assert_eq!(sum, 0, "the signed alpha sums to zero: no tint shift");
    assert!(max > 128, "the tile has strong texels too");
}
