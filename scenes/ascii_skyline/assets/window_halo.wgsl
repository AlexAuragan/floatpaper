// Shared visibility gate for the protagonist window and its halo.
// Four identical 60-second cycles per 240-second scene loop.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let cycle = fract(params.loop_phase * 4.0);
    let lit = step(0.8, cycle);
    return sample_source(uv) * lit;
}
