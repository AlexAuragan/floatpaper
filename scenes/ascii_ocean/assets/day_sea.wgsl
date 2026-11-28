// Palette values are linear RGB. Day phase comes from the trusted clock.
fn daylight() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return smoothstep(-0.12,0.32,sin(a));
}
fn golden_hour() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return 1.0-smoothstep(0.02,0.34,abs(sin(a)));
}
// Procedural sea only. All scene objects are native TOML shapes.
// The five tiny bitmap glyphs below are the water's character palette.
fn sea_glyph(ch: u32, local: vec2<f32>) -> f32 {
    let x=u32(floor(local.x*6.0));
    let y=u32(floor(local.y*9.0));
    if (x>=5u || y<1u || y>7u) { return 0.0; }
    var lo=0u; var hi=0u;
    switch ch {
        case 1u: { lo=134217728u; hi=4u; } // .
        case 3u: { lo=1015808u; } // -
        case 5u: { lo=444416u; } // ~
        case 7u: { lo=455095872u; } // ≈
        case 8u: { lo=618201522u; hi=13u; } // ≋
        default: {}
    }
    let bit=(y-1u)*5u+x;
    if (bit<30u) { return f32((lo>>bit)&1u); }
    return f32((hi>>(bit-30u))&1u);
}
// Keep identical to buoyancy.wgsl.
fn ocean_swell(x: f32,t: f32) -> f32 {
    return 0.019*sin(x*9.0-t*9.0)+0.009*sin(x*17.0+t*13.0+0.8)+0.004*sin(x*28.0-t*17.0);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let res=params.resolution;
    let aspect=res.x/res.y;
    let pixel=max(1.0,floor(res.y*params.spacing/(1080.0*9.0)));
    let cell_size=vec2(6.0,9.0)*pixel;
    let grid=uv*res/cell_size;
    let cell=floor(grid);
    let local=fract(grid);
    let pos=(cell+vec2(0.5))*cell_size/res;
    let p=vec2((pos.x-0.5)*aspect,pos.y);
    let t=params.loop_phase*6.283185307;
    let horizon=0.43;
    if (uv.y<horizon) { return vec4(0.0); }
    let depth=clamp((p.y-horizon)/(1.0-horizon),0.0,1.0);
    let z=1.0/(0.12+depth);
    let wx=p.x*z;
    let w=sin(wx*7.0+z*5.0-t*11.0)+0.43*sin(wx*12.0-z*3.0+t*7.0);
    let crest=smoothstep(0.35,1.1,w);
    let trough=1.0-smoothstep(-1.2,-0.15,w);
    let n=hash(cell+vec2(51.0,7.0));
    var ch=select(1u,3u,n>0.55);
    if (crest>0.15) { ch=5u; }
    if (crest>0.55) { ch=7u; }
    if (crest>0.87 && depth>0.25) { ch=8u; }
    if (trough>0.55) { ch=select(0u,1u,n>0.55); }
    let intensity=(0.32+0.68*crest)*(0.52+0.48*depth);
    var ink=params.color.rgb*mix(0.18,1.0,crest)*intensity;
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    let sun_x=-0.43*cos(a)*aspect;
    let moon_x=select(-sun_x,sun_x,sin(a)>=0.0);
    let refl=abs(p.x-moon_x-0.026*sin(z*3.0+t*4.0));
    if (refl<0.022+depth*0.10 && crest>0.43) {
        ch=select(5u,7u,crest>0.78);
        ink=mix(ink,mix(vec3(0.39,0.57,0.48),vec3(1.0,0.72,0.32),daylight()),0.36+0.35*crest);
    }
    // Near-side foam at the same waterline used to clip the boat.
    let bx=(params.offset.x-0.5)*aspect+0.028*sin(t*2.0);
    let surface=params.offset.y+ocean_swell(p.x+0.045,t+0.13);
    let foam=1.0-smoothstep(0.18,0.29,abs(p.x-bx));
    if (abs(p.y-surface)<cell_size.y/res.y*0.55 && foam>0.0) {
        ch=select(5u,7u,n>0.48);
        ink=mix(ink,params.color.rgb,foam);
    }
    let alpha=sea_glyph(ch,local)*clamp(params.strength,0.0,1.0);
    // Opaque water hides the celestial object below the horizon.
    let day=daylight();
    let warm=golden_hour();
    let water=mix(vec3(0.0004,0.0010,0.0018),vec3(0.045,0.24,0.37),day);
    let water_bg=mix(water,vec3(0.20,0.115,0.075),warm*0.48);
    let day_ink=mix(ink*0.13,mix(vec3(0.018,0.085,0.145),vec3(0.025,0.145,0.225),crest),day);
    let warm_ink=mix(day_ink,vec3(0.65,0.35,0.14),warm*crest*0.45);
    return vec4(mix(water_bg,warm_ink,alpha),1.0);
}
