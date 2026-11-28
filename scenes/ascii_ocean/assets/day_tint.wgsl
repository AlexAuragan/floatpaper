// Lighting only: retain native object geometry and premultiplied alpha.
// Strength is the minimum nighttime brightness (linear RGB).
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let src=sample_source(uv);
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    let day=smoothstep(-0.12,0.32,sin(a));
    let brightness=mix(clamp(params.strength,0.0,1.0),1.0,day);
    return vec4(src.rgb*brightness,src.a);
}
