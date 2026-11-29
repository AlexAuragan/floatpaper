// Procedural grass on a colored sprite or terrain layer.
// color = source grass fill, strength = contrast; spacing = tuft scale in
// reference-height pixels (1080 reference). For a rotating sprite, offset is
// its normalized screen center, rotation its initial clockwise angle, and
// period its complete revolution. Texture stays fixed in object space.
fn grass_hash(p: vec2<f32>) -> f32 {
    return hash(p + vec2(19.17,43.91));
}
fn grass_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f*f*(vec2(3.0)-2.0*f);
    return mix(mix(grass_hash(i),grass_hash(i+vec2(1.0,0.0)),w.x),
               mix(grass_hash(i+vec2(0.0,1.0)),grass_hash(i+vec2(1.0,1.0)),w.x),w.y);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_source(uv);
    let straight = c.rgb / max(c.a,0.00001);
    let mask = (1.0-smoothstep(0.006,0.025,length(straight-params.color.rgb)))
        * smoothstep(0.5,0.98,c.a);
    if mask < 0.001 { return c; }
    let aspect = params.resolution.x / params.resolution.y;
    let theta = radians(params.rotation)+params.phase*6.283185307;
    let p = rotate_point((uv-params.offset)*vec2(aspect,1.0),-theta)
        *1080.0/max(params.spacing,1.0);
    let broad = grass_noise(p*0.15);
    let grass_patch = grass_noise(p*0.46+vec2(17.0));
    let fine = grass_noise(p*vec2(3.5,1.4)+vec2(7.0,11.0));
    let tuft = smoothstep(0.64,0.92,fine)*smoothstep(0.2,0.75,grass_patch);
    let shadow = smoothstep(0.52,0.88,1.0-fine);
    let shade = clamp(0.92+(broad-0.5)*0.72+(grass_patch-0.5)*0.46
        -shadow*0.16+tuft*0.32,0.48,1.48);
    let k = clamp(params.strength,0.0,1.0)*mask;
    let tint = vec3(0.014,0.022,0.005)*tuft;
    return vec4(c.rgb*mix(1.0,shade,k)+tint*k*c.a,c.a);
}
