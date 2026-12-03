// Dark, wind-scoured earth and ash. Pure ground material.
// Wind blows along +X of "wind space" (rotated by params.rotation).
// Linear premultiplied RGBA in/out; shading is done on un-premultiplied albedo.

const GROUND_LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);
const GROUND_TAU: f32 = 6.2831853;
const GROUND_ROT = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);

// ---- tuning ----
const GROUND_BUMP: f32 = 1.2;         // relief strength
const GROUND_ASH_MIX: f32 = 0.55;     // max ash opacity
const GROUND_AO: f32 = 0.55;          // contact darkening near weapons
const GROUND_SHADOW: f32 = 0.45;      // cast shadow strength

// Set false if weapons are drawn by another shader and the ground should
// ignore them entirely. This skips all the neighbour taps.
const GROUND_WEAPON_CONTACT: bool = true;
const GROUND_WEAPON_LO: f32 = 0.0035; // luma below LO = weapon, above HI = soil
const GROUND_WEAPON_HI: f32 = 0.0075;

fn ground_hash2(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash(p), hash(p + vec2<f32>(37.17, 91.31)));
}

fn ground_gdot(cell: vec2<f32>, d: vec2<f32>) -> f32 {
    let a = hash(cell) * GROUND_TAU;
    return dot(vec2<f32>(cos(a), sin(a)), d);
}

// Quintic-interpolated gradient noise, ~[0,1]
fn ground_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let n = mix(
        mix(ground_gdot(i, f),
            ground_gdot(i + vec2<f32>(1.0, 0.0), f - vec2<f32>(1.0, 0.0)), u.x),
        mix(ground_gdot(i + vec2<f32>(0.0, 1.0), f - vec2<f32>(0.0, 1.0)),
            ground_gdot(i + vec2<f32>(1.0, 1.0), f - vec2<f32>(1.0, 1.0)), u.x),
        u.y);
    return clamp(0.5 + 0.8 * n, 0.0, 1.0);
}

// fbm with rotated octaves (no axis-aligned artifacts), contrast-boosted
fn ground_fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var q = p;
    var amp = 0.5;
    var sum = 0.0;
    var norm = 0.0;
    for (var i = 0; i < octaves; i++) {
        sum += amp * ground_noise(q);
        norm += amp;
        q = GROUND_ROT * q * 2.03 + vec2<f32>(17.3, 9.1);
        amp *= 0.5;
    }
    return clamp((sum / norm - 0.5) * 1.7 + 0.5, 0.0, 1.0);
}

// Worley: returns (F1, F2)
fn ground_cells(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = fract(p);
    var d1 = 8.0;
    var d2 = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let r = g + ground_hash2(i + g) - f;
            let d = dot(r, r);
            if (d < d1) { d2 = d1; d1 = d; } else if (d < d2) { d2 = d; }
        }
    }
    return sqrt(vec2<f32>(d1, d2));
}

// Scattered pebbles of varying size, smooth hill profile
fn ground_pebbles(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var h = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let id = i + g;
            let r = ground_hash2(id);
            let sz = hash(id + vec2<f32>(5.3, 2.1));
            let rad = (0.10 + 0.34 * sz * sz) * step(0.3, sz);
            let d = length(g + 0.2 + 0.6 * r - f);
            let t = clamp(1.0 - d / max(rad, 0.001), 0.0, 1.0);
            h = max(h, t * t * (3.0 - 2.0 * t) * rad * 2.0);
        }
    }
    return h;
}

// 1.0 where the source is weapon (dark), 0.0 elsewhere. Used only for contact effects.
fn ground_weapon(uv: vec2<f32>) -> f32 {
    let s = sample_source(uv);
    let l = dot(s.rgb, GROUND_LUMA) / max(s.a, 0.001);
    return (1.0 - smoothstep(GROUND_WEAPON_LO, GROUND_WEAPON_HI, l)) * step(0.01, s.a);
}

// Micro-relief in pixel units. Feature amplitude scales with feature size,
// so slopes stay comparable across scales.
fn ground_height(pw: vec2<f32>, warp: f32, ripple_w: f32) -> f32 {
    let s = max(params.spacing, 4.0);

    // wind ripples: crests run along the wind, asymmetric profile
    let rl = s * 0.45;
    let ph = pw.y / rl * GROUND_TAU + warp * 9.0;
    let rip = (sin(ph) + 0.28 * sin(2.0 * ph + 1.3)) * 0.07 * rl * ripple_w;

    // scour streaks stretched along the wind
    let sl = s * 0.5;
    let streak = (ground_fbm(vec2<f32>(pw.x / (sl * 6.0), pw.y / sl) + vec2<f32>(3.7, 1.9), 2) - 0.5)
        * 0.5 * sl;

    // pebbles + grain (pixel-floored so they never alias)
    let pc = max(s * 0.22, 5.0);
    let peb = ground_pebbles(pw / pc) * 0.45 * pc;
    let gc = max(s * 0.07, 2.2);
    let grain = (ground_noise(pw / gc) - 0.5) * 0.4 * gc;

    return rip + streak + peb + grain;
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_source(uv);
    let albedo = c.rgb / max(c.a, 0.001);
    let k = clamp(params.strength, 0.0, 1.0);
    let s = max(params.spacing, 4.0);

    let ang = -radians(params.rotation);
    let pw = rotate_point(uv * params.resolution, ang);   // wind space, in pixels
    let px = 1.0 / params.resolution;

    // ---- directions ----
    let light_s = normalize(vec2<f32>(-0.62, -0.78));          // toward the light (screen)
    let wind_s = rotate_point(vec2<f32>(1.0, 0.0), -ang);      // downwind (screen)

    // ---- weapon contact: AO, cast shadow, ash lee (compile-time optional) ----
    var occ = 0.0;
    var shadow = 0.0;
    var lee = 0.0;
    if (GROUND_WEAPON_CONTACT) {
        let ao_r = clamp(s * 0.25, 3.0, 16.0);
        for (var i = 0; i < 8; i++) {
            let a = f32(i) * 0.7853982;
            occ += ground_weapon(uv + vec2<f32>(cos(a), sin(a)) * ao_r * px);
        }
        occ = occ / 8.0;

        let sh_len = clamp(s * 0.3, 3.0, 18.0);
        for (var i = 1; i <= 3; i++) {
            let t = f32(i) / 3.0;
            shadow = max(shadow, ground_weapon(uv + light_s * sh_len * t * px) * (1.0 - 0.6 * t));
            lee = max(lee, ground_weapon(uv - wind_s * sh_len * 2.0 * t * px) * (1.0 - 0.5 * t));
        }
    }

    // ---- large-scale fields ----
    let patch_uv = vec2<f32>(pw.x / (s * 6.0), pw.y / (s * 2.5));
    let warp = ground_fbm(patch_uv * 1.3 + vec2<f32>(11.3, 4.1), 3);
    let tone = ground_fbm(patch_uv + warp * 0.8, 4);
    let burn = smoothstep(0.55, 0.80, ground_fbm(patch_uv * 1.7 + vec2<f32>(52.0, 8.0), 3));
    let dry = smoothstep(0.45, 0.70, ground_fbm(patch_uv * 0.9 + vec2<f32>(91.0, 17.0), 2));
    let ripple_w = smoothstep(0.35, 0.70, ground_fbm(patch_uv * 0.8 + vec2<f32>(7.0, 29.0), 2));
    let drift = ground_fbm(vec2<f32>(pw.x / (s * 5.0), pw.y / (s * 0.55)) + warp * 1.2
        + vec2<f32>(23.0, 3.0), 3);

    // ---- relief + lighting ----
    let h0 = ground_height(pw, warp, ripple_w);
    let hx = ground_height(pw + vec2<f32>(1.0, 0.0), warp, ripple_w);
    let hy = ground_height(pw + vec2<f32>(0.0, 1.0), warp, ripple_w);
    let nrm = normalize(vec3<f32>(-vec2<f32>(hx - h0, hy - h0) * GROUND_BUMP, 1.0));
    let ldir = normalize(vec3<f32>(rotate_point(light_s, ang) * 0.75, 0.62));
    let lit = clamp(dot(nrm, ldir) / ldir.z, 0.35, 1.8);       // 1.0 on flat ground
    let hv = normalize(ldir + vec3<f32>(0.0, 0.0, 1.0));

    // ---- ash: drifts, ripple troughs, lee of weapons, AO corners ----
    let trough = 0.5 - 0.5 * sin(pw.y / (s * 0.45) * GROUND_TAU + warp * 9.0);
    let speck = ground_noise(pw / max(s * 0.05, 1.8));
    let ash = smoothstep(0.56, 0.80,
        drift + 0.10 * trough * ripple_w + 0.45 * lee + 0.30 * occ + (speck - 0.5) * 0.22);
    let ash_col = params.color.rgb * (0.8 + 0.4 * speck);

    // ---- cracked dry earth ----
    let wq = pw / (s * 0.8);
    let cw = pw + (vec2<f32>(ground_noise(wq), ground_noise(wq + 9.0)) - 0.5) * s * 0.5;
    let cc = ground_cells(cw / (s * 1.3));
    let crack = (1.0 - smoothstep(0.0, 0.09, cc.y - cc.x)) * dry * (1.0 - ash * 0.85);

    // ---- soil albedo ----
    var g = albedo * mix(0.62, 1.28, tone);
    g *= mix(1.0, 0.52, burn);
    g = mix(g, vec3<f32>(dot(g, GROUND_LUMA)) * 0.85, burn * 0.5);
    g *= 0.90 + 0.20 * ground_noise(pw / max(s * 0.035, 1.5) + vec2<f32>(5.0, 44.0));
    g *= 1.0 - 0.70 * crack;
    g = mix(g, ash_col, ash * GROUND_ASH_MIX);

    let shade = mix(lit, 1.0 + (lit - 1.0) * 0.45, ash);       // ash is softer, less bumpy
    let spec = pow(max(dot(nrm, hv), 0.0), 40.0) * 0.02 * (1.0 - ash);
    let occl = (1.0 - GROUND_AO * occ) * (1.0 - GROUND_SHADOW * shadow);
    let ground = g * shade * occl + vec3<f32>(spec);

    let out_rgb = mix(albedo, ground, k);
    return vec4<f32>(max(out_rgb, vec3<f32>(0.0)) * c.a, c.a);
}
