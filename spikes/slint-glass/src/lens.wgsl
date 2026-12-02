// S-D lens pass (design doc 1.6). Four render pipelines share one bind-group layout:
//   0 binding 0 = a source texture, 1 = sampler, 2 = uniform block (globals + up to 8 lenses)
//   blit    clean -> shown                                  (full screen)
//   blur_h  clean (full res) -> A (hsz res), x blur         (scissored to one lens footprint; instance = lens index)
//   blur_v  A -> B (hsz res), y blur                        (same)
//   lens    B (blurred, hsz res) -> shown                   (one quad per lens: refraction + fringe + tint + rim + specular)
// Requirement 3 lives in this order: the lens pass samples ONLY `B`, the blurred scratch, never `clean`.

struct Lens {
    rect: vec4<f32>,    // x, y, w, h in texture px
    shape: vec4<f32>,   // corner radius, bevel depth, refraction (0..1 of depth), fringe (0..1)
    misc: vec4<f32>,    // blur sigma (full-res px), noise, rim width px, stage (0 final, 2 blur, 3 lens)
    tint: vec4<f32>,    // straight RGBA
    sheen: vec4<f32>,   // sheen, specular intensity (final), angle rad (CSS: 0 up, clockwise), spread rad
    spec2: vec4<f32>,   // specular back, shadow alpha, shadow blur px, 0
    rim_in: vec4<f32>,
    rim_mid: vec4<f32>,
    rim_end: vec4<f32>,
    rim_out: vec4<f32>,
    spec_col: vec4<f32>,
    foot: vec4<f32>,    // footprint x, y, w, h in texture px
};

struct Globals {
    tex: vec4<f32>,     // w, h, 1/w, 1/h of the full-size textures
    info: vec4<u32>,
    lenses: array<Lens, 8>,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> g: Globals;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) idx: u32,
};

@vertex
fn vs_full(@builtin(vertex_index) i: u32, @builtin(instance_index) inst: u32) -> VsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VsOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.idx = inst;
    return o;
}

@vertex
fn vs_quad(@builtin(vertex_index) i: u32, @builtin(instance_index) inst: u32) -> VsOut {
    let corners = array<vec2<f32>, 6>(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0));
    let f = g.lenses[inst].foot;
    let px = f.xy + corners[i] * f.zw;
    var o: VsOut;
    o.pos = vec4<f32>(px.x * g.tex.z * 2.0 - 1.0, 1.0 - px.y * g.tex.w * 2.0, 0.0, 1.0);
    o.idx = inst;
    return o;
}

@fragment
fn fs_blit(in: VsOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(src, samp, in.pos.xy * g.tex.zw, 0.0);
}

// Gaussian along one axis in hsz-resolution texels. `axis` = (1,0) or (0,1) in uv units of the hsz-res target.
fn blur(uv: vec2<f32>, axis: vec2<f32>, sigma_full: f32) -> vec4<f32> {
    let sigma = max(sigma_full * 0.5, 0.0001);
    let radius = i32(min(ceil(3.0 * sigma), 12.0));
    var acc = vec4<f32>(0.0);
    var wsum = 0.0;
    for (var k = -radius; k <= radius; k = k + 1) {
        let w = exp(-0.5 * f32(k * k) / (sigma * sigma));
        acc = acc + w * textureSampleLevel(src, samp, uv + axis * f32(k), 0.0);
        wsum = wsum + w;
    }
    return acc / wsum;
}

@fragment
fn fs_blur_h(in: VsOut) -> @location(0) vec4<f32> {
    let hsz = g.tex.xy * 0.5;
    let uv = in.pos.xy / hsz;
    return blur(uv, vec2<f32>(1.0 / hsz.x, 0.0), g.lenses[in.idx].misc.x);
}

@fragment
fn fs_blur_v(in: VsOut) -> @location(0) vec4<f32> {
    let hsz = g.tex.xy * 0.5;
    let uv = in.pos.xy / hsz;
    return blur(uv, vec2<f32>(0.0, 1.0 / hsz.y), g.lenses[in.idx].misc.x);
}

fn sdf(p: vec2<f32>, c: vec2<f32>, hs: vec2<f32>, r: f32) -> f32 {
    let q = abs(p - c) - (hs - vec2<f32>(r));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn hash(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453);
}

fn wrap_pi(a: f32) -> f32 {
    var x = a;
    let tau = 6.2831853;
    x = x - tau * floor((x + 3.1415926) / tau);
    return x;
}

@fragment
fn fs_lens(in: VsOut) -> @location(0) vec4<f32> {
    let L = g.lenses[in.idx];
    let p = in.pos.xy;
    let c = L.rect.xy + L.rect.zw * 0.5;
    let hs = L.rect.zw * 0.5;
    let r = L.shape.x;
    let depth = max(L.shape.y, 1.0);
    let refr = L.shape.z;
    let fringe = L.shape.w;
    let stage = i32(L.misc.w);

    let d = sdf(p, c, hs, r);
    let aa = clamp(0.5 - d, 0.0, 1.0);

    // outward normal of the SDF (finite difference; zero at the exact centre of a symmetric shape)
    let e = 0.5;
    var n = vec2<f32>(sdf(p + vec2<f32>(e, 0.0), c, hs, r) - sdf(p - vec2<f32>(e, 0.0), c, hs, r),
                      sdf(p + vec2<f32>(0.0, e), c, hs, r) - sdf(p - vec2<f32>(0.0, e), c, hs, r));
    let nl = length(n);
    if (nl > 1e-5) { n = n / nl; } else { n = vec2<f32>(0.0); }

    // bevel: t = 0 at the rim, 1 at `depth` px inside; displacement grows toward the rim (a convex bezel)
    let t = clamp(-d / depth, 0.0, 1.0);
    let s = 1.0 - t;
    let disp = refr * depth * s * s;
    let f = fringe * s;

    var col: vec3<f32>;
    if (stage == 2) {
        // debug stage "blur": the scratch, not displaced
        col = textureSampleLevel(src, samp, p * g.tex.zw, 0.0).rgb;
    } else {
        let sc = n * disp;
        let pr = p + sc * (1.0 + f);
        let pg = p + sc;
        let pb = p + sc * (1.0 - f);
        col = vec3<f32>(
            textureSampleLevel(src, samp, pr * g.tex.zw, 0.0).r,
            textureSampleLevel(src, samp, pg * g.tex.zw, 0.0).g,
            textureSampleLevel(src, samp, pb * g.tex.zw, 0.0).b);
    }

    var out_rgb = vec3<f32>(0.0);
    var out_a = 0.0;
    if (stage == 0) {
        // tint, sheen (top 45%)
        col = mix(col, L.tint.rgb, L.tint.a);
        let sh = L.sheen.x * clamp(1.0 - (p.y - L.rect.y) / (0.45 * L.rect.w), 0.0, 1.0);
        col = mix(col, vec3<f32>(1.0), sh);
        // rim: a band whose brightness falls from the edge inwards (inner -> mid -> end)
        let u = clamp(-d / max(L.misc.z, 0.5), 0.0, 1.0);
        var rimc = mix(L.rim_in, L.rim_mid, clamp(u * 2.0, 0.0, 1.0));
        rimc = mix(rimc, L.rim_end, clamp(u * 2.0 - 1.0, 0.0, 1.0));
        let inband = select(0.0, 1.0, d < 0.0 && -d < L.misc.z);
        col = mix(col, rimc.rgb, rimc.a * inband);
        // specular: a lobe at the angle, a weaker lobe opposite, on the rim band
        let a = atan2(p.x - c.x, -(p.y - c.y));
        let sg = max(L.sheen.w * 0.5, 0.01);
        let d1 = wrap_pi(a - L.sheen.z);
        let d2 = wrap_pi(a - L.sheen.z - 3.1415926);
        let lobe = exp(-0.5 * d1 * d1 / (sg * sg)) + L.spec2.x * exp(-0.5 * d2 * d2 / (sg * sg));
        let bp = pow(clamp(1.0 - u, 0.0, 1.0), 1.5) * inband;
        col = mix(col, L.spec_col.rgb, clamp(L.sheen.y * lobe * bp, 0.0, 1.0));
        // dither
        col = mix(col, vec3<f32>(hash(p)), L.misc.y);

        // shadow below the lens and a hairline just outside
        let ds = sdf(p - vec2<f32>(0.0, 6.0), c, hs, r);
        let sa = L.spec2.y * (1.0 - smoothstep(0.0, max(L.spec2.z, 1.0), max(ds, 0.0)));
        out_a = sa;
        let ha = L.rim_out.a * clamp(1.0 - abs(d - 0.5), 0.0, 1.0);
        out_rgb = L.rim_out.rgb * ha + out_rgb * (1.0 - ha);
        out_a = ha + out_a * (1.0 - ha);
    }
    out_rgb = col * aa + out_rgb * (1.0 - aa);
    out_a = aa + out_a * (1.0 - aa);
    return vec4<f32>(out_rgb, out_a);
}
