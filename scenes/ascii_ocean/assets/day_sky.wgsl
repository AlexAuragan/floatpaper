// Palette values are linear RGB. Day phase comes from the trusted clock.
fn daylight() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return smoothstep(-0.12,0.32,sin(a));
}
fn golden_hour() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return 1.0-smoothstep(0.02,0.34,abs(sin(a)));
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let day=daylight();
    let warm=golden_hour();
    let dusk=step(0.5,fract(params.day_phase-8.0/24.0+0.25));
    let zenith=mix(vec3(0.0003,0.0007,0.0013),vec3(0.16,0.40,0.72),day);
    let horizon=mix(vec3(0.0018,0.0040,0.0075),vec3(0.54,0.76,0.88),day);
    let amber=mix(vec3(0.94,0.49,0.17),vec3(0.86,0.24,0.12),dusk);
    let y=clamp(uv.y/0.43,0.0,1.0);
    let sky=mix(zenith,horizon,y);
    return vec4(mix(sky,amber,warm*pow(y,1.7)*0.82),1.0);
}
