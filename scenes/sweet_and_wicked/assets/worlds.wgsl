// Two textile territories and a slow magical boundary. Linear opaque output.
fn sweet_color(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3(2.2));
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let aspect = params.resolution.x / params.resolution.y;
    let p = vec2((uv.x-0.5)*aspect,uv.y);
    let t = params.loop_phase*6.283185307;
    let seam = 0.035*sin(p.y*19.0+t*2.0)+0.017*sin(p.y*47.0-t*3.0)+0.018*sin(t);
    let d = p.x-seam;
    let side = smoothstep(-0.006,0.006,d);
    let q = rotate_point(p,0.785398);
    let cell = abs(fract(q*15.0)-vec2(0.5));
    let stitch = 1.0-smoothstep(0.455,0.49,max(cell.x,cell.y));
    let quilt = 1.0-stitch;
    let weave = sin(p.x*930.0)*sin(p.y*930.0)*0.012;
    let rose = sweet_color(mix(vec3(0.80,0.51,0.65),vec3(0.93,0.73,0.80),1.0-uv.y));
    let dark = sweet_color(mix(vec3(0.17,0.12,0.24),vec3(0.38,0.28,0.46),1.0-uv.y));
    let ornament = pow(abs(sin(q.x*47.0)*sin(q.y*47.0)),8.0);
    let left = rose*(1.0-0.10*quilt+weave);
    let right = dark*(1.0+0.22*ornament+weave);
    var rgb = mix(left,right,side);
    let halo = exp(-abs(d)*32.0);
    let line = 1.0-smoothstep(0.0015,0.005,abs(d));
    rgb += sweet_color(vec3(0.90,0.57,0.85))*halo*0.15;
    rgb = mix(rgb,sweet_color(vec3(0.99,0.85,0.95)),line*0.8);
    // Small travelling glints restricted to the collision.
    let k = floor(p.y*22.0);
    let age = fract(params.loop_phase*6.0+hash(vec2(k,19.0)));
    let spark = exp(-abs(d-0.045*sin(age*6.283185307))*190.0)
        *exp(-abs(fract(p.y*22.0)-0.5)*17.0)*sin(age*3.14159265);
    rgb += vec3(0.40,0.24,0.38)*spark;
    return vec4(clamp(rgb,vec3(0.0),vec3(1.0)),1.0);
}
