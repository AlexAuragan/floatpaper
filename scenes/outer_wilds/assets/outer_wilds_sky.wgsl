// Very faint static interstellar dust and mottled nebula.
fn space_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f*f*(vec2(3.0)-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1.0,0.0)),w.x),
               mix(hash(i+vec2(0.0,1.0)),hash(i+vec2(1.0,1.0)),w.x),w.y);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_source(uv);
    let p = uv * vec2(params.resolution.x / params.resolution.y,1.0);
    let q = rotate_point(p,0.48);
    let n = space_noise(q*3.0+vec2(11.0,7.0))*0.62
          + space_noise(q*7.1+vec2(31.0))*0.26
          + space_noise(q*19.3)*0.12;
    let band = exp(-pow(abs(q.y-0.6)*2.6,2.0));
    let haze = smoothstep(0.37,0.82,n)*band*params.strength;
    return vec4(c.rgb+vec3(0.012,0.023,0.043)*haze,c.a);
}
