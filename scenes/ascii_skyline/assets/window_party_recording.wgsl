// Temporary recording variant: white light turns on at 10 seconds and stays on until loop restart.
// Only recolor the existing premultiplied window and halo masks.
// rotation=1: halo with overlapping, slightly displaced colored pools.
// rotation=0: solid window glyph. offset: shared window center.
// Audio volume is the engine's smoothed playback level.
fn party_color(h: f32) -> vec3<f32> {
    let rgb = clamp(abs(fract(h + vec3(0.0, 0.6666667, 0.3333333)) * 6.0 - 3.0) - 1.0, vec3(0.0), vec3(1.0));
    return mix(vec3(0.045), vec3(1.0), rgb);
}
fn party_hue(t: f32, channel: f32) -> f32 {
    // Deterministic pseudo-random colors, softly crossfaded instead of flashing.
    let slot = floor(t);
    let u = smoothstep(0.15, 0.85, fract(t));
    let a = hash(vec2(slot, channel));
    let b = hash(vec2(slot + 1.0, channel));
    let delta = fract(b - a + 0.5) - 0.5;
    return fract(a + delta * u);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let src = sample_source(uv);
    let quiet_lit = step(10.0, params.time);
    let party_mix = smoothstep(0.001, 0.008, params.volume);
    let visibility = max(quiet_lit, party_mix);
    // Four color transitions per second, with different channel offsets.
    let t = params.loop_phase * 960.0;
    let h = party_hue(t, 11.0);
    var tint = party_color(h);
    if (params.rotation > 0.5) {
        let p = (uv - params.offset) * vec2(params.resolution.x / params.resolution.y, 1.0);
        let angle = t * 0.19;
        let shift_a = 0.014 * vec2(cos(angle), sin(angle));
        let shift_b = 0.014 * vec2(cos(angle + 2.094), sin(angle + 2.094));
        let shift_c = 0.014 * vec2(cos(angle + 4.189), sin(angle + 4.189));
        let a = exp(-dot(p-shift_a,p-shift_a) / 0.00065);
        let b = exp(-dot(p-shift_b,p-shift_b) / 0.00065);
        let c = exp(-dot(p-shift_c,p-shift_c) / 0.00065);
        tint = (a * party_color(h) + b * party_color(party_hue(t + 0.37, 29.0)) + c * party_color(party_hue(t + 0.71, 47.0))) / max(a+b+c, 0.00001);
    }
    // Bass accents the colors, not the opacity: no black flashes during playback.
    let energy = 0.82 + 0.18 * clamp(params.bass * 4.0, 0.0, 1.0);
    return vec4(src.rgb * mix(vec3(1.0), tint * energy, party_mix), src.a) * visibility;
}
