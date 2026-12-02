// NV12 -> RGB with a split. Port of the FRAGMENT shader of Preview.tsx (Virtual-Camera-But-Better), same BT.709 limited
// matrix rows as yuv.ts. `luma`/`chroma` are the first picture (R8 / Rg8), `lumaB`/`chromaB` the second.
// params.x = 1 for two pictures, params.y = the bar's place 0..1, params.z = 1 for a bar that lies across (horizontal).

struct Params {
    split: vec4<f32>,
};

@group(0) @binding(0) var luma: texture_2d<f32>;
@group(0) @binding(1) var chroma: texture_2d<f32>;
@group(0) @binding(2) var lumaB: texture_2d<f32>;
@group(0) @binding(3) var chromaB: texture_2d<f32>;
@group(0) @binding(4) var samp: sampler;
@group(0) @binding(5) var<uniform> params: Params;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VsOut;
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

const ROW0 = vec4<f32>({{ROW0}});
const ROW1 = vec4<f32>({{ROW1}});
const ROW2 = vec4<f32>({{ROW2}});

fn yuv_to_rgb(y: f32, c: vec2<f32>) -> vec3<f32> {
    let v = vec4<f32>(y, c.x, c.y, 1.0);
    return clamp(vec3<f32>(dot(ROW0, v), dot(ROW1, v), dot(ROW2, v)), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let coord = select(in.uv.x, in.uv.y, params.split.z > 0.5);
    let second = params.split.x > 0.5 && coord >= params.split.y;
    var rgb: vec3<f32>;
    if (second) {
        rgb = yuv_to_rgb(textureSampleLevel(lumaB, samp, in.uv, 0.0).r, textureSampleLevel(chromaB, samp, in.uv, 0.0).rg);
    } else {
        rgb = yuv_to_rgb(textureSampleLevel(luma, samp, in.uv, 0.0).r, textureSampleLevel(chroma, samp, in.uv, 0.0).rg);
    }
    return vec4<f32>(rgb, 1.0);
}
