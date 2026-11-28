// Preserve the native bird glyphs and alpha, with darker nighttime and saturated daytime tints.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    let day=smoothstep(-0.12,0.32,sin(a));
    let sprite=sample_source(uv);
    return vec4(mix(sprite.rgb*0.18,params.color.rgb*sprite.a,day),sprite.a);
}
