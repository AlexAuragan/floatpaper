// Flat graphic territories, angular collision and a few solid fragments.
// Output is linear premultiplied RGBA. Colors below are authored in sRGB.
fn wicked_linear(c: vec3<f32>) -> vec3<f32> {
    return select(c / 12.92, pow((c + vec3(0.055)) / 1.055, vec3(2.4)), c > vec3(0.04045));
}
fn wicked_edge(y: f32, t: f32) -> f32 {
    let row = y * 8.0;
    let k = floor(row);
    let f = fract(row);
    let a = (hash(vec2(k, 7.0)) - 0.5) * 0.13 + 0.014*sin(t + k*1.7);
    let b = (hash(vec2(k+1.0, 7.0)) - 0.5) * 0.13 + 0.014*sin(t + (k+1.0)*1.7);
    // Matching angular teeth at the upper and lower ribbon joins.
    let inset = min(y,1.0-y);
    let tooth = 1.0-4.0*abs(fract((inset-0.021)/0.012)-0.5);
    let envelope = 1.0-smoothstep(0.045,0.070,inset);
    return mix(a,b,f) + 0.022*sin(t*2.0) + 0.009*tooth*envelope;
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let aspect = params.resolution.x / params.resolution.y;
    let p = vec2((uv.x-0.5)*aspect,uv.y);
    let t = params.loop_phase*6.283185307;
    let d = p.x-wicked_edge(p.y,t);
    let aa = 1.0/params.resolution.y;
    let rose = wicked_linear(vec3(0.773,0.545,0.647));
    let plum = wicked_linear(vec3(0.196,0.153,0.235));
    let cream = wicked_linear(vec3(0.961,0.851,0.894));
    let lilac = wicked_linear(vec3(0.733,0.639,0.812));
    var rgb = mix(rose,plum,smoothstep(-aa,aa,d));
    // Narrow, flat strips on either side, not a glow.
    let band = 1.0-smoothstep(0.008,0.008+aa,abs(d));
    rgb = mix(rgb,mix(cream,lilac,smoothstep(-aa,aa,d)),band);
    // Alternating angular chips break away from the boundary and shrink.
    for (var i=0; i<12; i=i+1) {
        let k=f32(i);
        let age=fract(params.loop_phase*8.0+hash(vec2(k,23.0)));
        let sign_x=select(-1.0,1.0,i%2==0);
        let y=(k+0.5)/12.0+0.025*(hash(vec2(k,31.0))-0.5);
        let center=vec2(wicked_edge(y,t)+sign_x*(0.015+age*0.09),y+0.018*age);
        let q=rotate_point(p-center,k*0.8+age*1.3);
        let radius=(0.004+0.006*hash(vec2(k,8.0)))*(1.0-age);
        let chip=(1.0-smoothstep(radius,radius+aa,abs(q.x)+abs(q.y)))*smoothstep(0.0,0.12,age);
        rgb=mix(rgb,select(lilac,cream,sign_x>0.0),chip);
    }
    return vec4(rgb,1.0);
}
