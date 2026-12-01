// Independent, small vertical idle motion, without changing travel speed.
// spacing: integer cycles per 240-second scene loop; rotation: phase in degrees.
// strength: amplitude in thousandths of viewport height.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let angle = params.loop_phase * 6.283185307 * params.spacing + radians(params.rotation);
    let bob = sin(angle) * params.strength * 0.001;
    let p = uv - vec2(0.0, bob);
    let sprite = sample_source(clamp(p, vec2(0.0), vec2(1.0)));
    return sprite * select(0.0, 1.0, p.y >= 0.0 && p.y <= 1.0);
}
