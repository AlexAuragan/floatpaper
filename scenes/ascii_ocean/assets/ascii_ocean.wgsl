// ASCII Ocean: bitmap characters on a fixed sea grid and a rigid local boat grid.
// No external textures, no font dependency. Shared wave field drives buoyancy.
// Original 5x7 bitmap glyphs, one character per fixed 6x9 cell.
fn ocean_glyph(ch: u32, local: vec2<f32>) -> f32 {
    let x = u32(floor(local.x*6.0));
    let y = u32(floor(local.y*9.0));
    if (x>=5u || y<1u || y>7u) { return 0.0; }
    var lo=0u; var hi=0u;
    switch ch {
        case 0u: { lo=0u; hi=0u; }
        case 1u: { lo=134217728u; hi=4u; }
        case 2u: { lo=138416256u; hi=0u; }
        case 3u: { lo=1015808u; hi=0u; }
        case 4u: { lo=0u; hi=31u; }
        case 5u: { lo=444416u; hi=0u; }
        case 6u: { lo=32537600u; hi=0u; }
        case 7u: { lo=455095872u; hi=0u; }
        case 8u: { lo=618201522u; hi=13u; }
        case 9u: { lo=720353952u; hi=0u; }
        case 10u: { lo=139432064u; hi=0u; }
        case 11u: { lo=35791376u; hi=1u; }
        case 12u: { lo=545392673u; hi=16u; }
        case 13u: { lo=138547332u; hi=4u; }
        case 14u: { lo=368409930u; hi=10u; }
        case 15u: { lo=588822528u; hi=14u; }
        case 16u: { lo=42025089u; hi=4u; }
        case 17u: { lo=357913941u; hi=21u; }
        case 18u: { lo=998170551u; hi=23u; }
        case 19u: { lo=1073741823u; hi=31u; }
        case 20u: { lo=2180u; hi=0u; }
        case 21u: { lo=71569473u; hi=1u; }
        case 22u: { lo=272699664u; hi=16u; }
        case 23u: { lo=588826158u; hi=14u; }
        case 24u: { lo=340083712u; hi=17u; } // x
        default: {}
    }
    let bit=(y-1u)*5u+x;
    if (bit<30u) { return f32((lo>>bit)&1u); }
    return f32((hi>>(bit-30u))&1u);
}

fn ocean_boat(x: i32, y: i32) -> u32 {
    switch y {
        case 0: { if (x==21) { return 13u; } if (x==22) { return 20u; } if (x==23 || x==24) { return 3u; } if (x==25) { return 1u; } }
        case 1: { if (x==21) { return 13u; } if (x==25) { return 11u; } }
        case 2: { if (x==21) { return 13u; } if (x==22 || x==23) { return 3u; } if (x==24) { return 20u; } }
        case 3: { if (x==20) { return 11u; } if (x==21) { return 13u; } if (x==22) { return 12u; } }
        case 4: { if (x==19) { return 11u; } if (x==21) { return 13u; } if (x==23) { return 12u; } }
        case 5: { if (x==18) { return 11u; } if (x==21) { return 13u; } if (x==24) { return 12u; } }
        case 6: { if (x==17) { return 11u; } if (x==21) { return 13u; } if (x==25) { return 12u; } }
        case 7: { if (x==16) { return 11u; } if (x==21) { return 13u; } if (x==26) { return 12u; } }
        case 8: { if (x==15) { return 11u; } if (x==21) { return 13u; } if (x==27) { return 12u; } }
        case 9: { if (x==14) { return 11u; } if (x==21) { return 13u; } if (x==28) { return 12u; } }
        case 10: { if (x==13) { return 11u; } if (x==21) { return 13u; } if (x==29) { return 12u; } }
        case 11: { if (x==12) { return 11u; } if (x==21) { return 13u; } if (x==30) { return 12u; } }
        case 12: { if (x==11) { return 11u; } if (x==21) { return 13u; } if (x==31) { return 12u; } }
        case 13: { if (x==10) { return 11u; } if (x==21) { return 13u; } if (x==32) { return 12u; } }
        case 14: { if (x==9) { return 11u; } if (x==10 || x==11 || x==12 || x==13 || x==14 || x==15 || x==16 || x==17 || x==18 || x==19 || x==20 || x==22 || x==23 || x==24 || x==25 || x==26 || x==27 || x==28 || x==29 || x==30 || x==31 || x==32) { return 4u; } if (x==21) { return 13u; } if (x==33) { return 12u; } }
        case 15: { if (x==21) { return 13u; } }
        case 16: { if (x==7 || x==8 || x==9 || x==10 || x==11 || x==12 || x==13 || x==14 || x==15 || x==16 || x==17 || x==18 || x==19 || x==20 || x==22 || x==23 || x==24 || x==25 || x==26 || x==27 || x==28 || x==29 || x==30 || x==31 || x==32 || x==33 || x==34 || x==35 || x==36 || x==37) { return 4u; } if (x==21) { return 13u; } }
        case 17: { if (x==7) { return 12u; } if (x==37) { return 11u; } }
        case 18: { if (x==8) { return 12u; } if (x==36) { return 11u; } if (x==12 || x==17 || x==22 || x==27 || x==32) { return 15u; } }
        case 19: { if (x==9) { return 12u; } if (x==35) { return 11u; } }
        case 20: { if (x==10) { return 12u; } if (x==34) { return 11u; } if (x>=11 && x<=33) { return 3u; } }
        case 21: { if (x==11) { return 12u; } if (x==33) { return 11u; } }
        case 22: { if (x==12) { return 12u; } if (x==32) { return 11u; } if (x>=13 && x<=31) { return 4u; } }
        default: {}
    }
    return 0u;
}
// Rigid boat artwork in its own character grid. Sampling in local coordinates
// preserves every glyph as the whole boat translates and rotates.
// Six hand-authored ASCII poses, with long holds at the telescope.
// The sailor stands on the starboard deck, in the boat's rigid local space.
fn ocean_sailor(x: i32, y: i32, phase: f32) -> u32 {
    let age=fract(phase*10.0)*12.0;
    var pose=0;
    if (age>=2.5 && age<3.0) { pose=1; }
    if (age>=3.0 && age<5.5) { pose=2; }
    if (age>=5.5 && age<7.0) { pose=3; }
    if (age>=7.0 && age<9.0) { pose=2; }
    if (age>=9.0 && age<9.6) { pose=4; }
    if (age>=9.6 && age<10.1) { pose=5; }
    switch pose {
        case 0: {
            if (y==0) { if (x==2) { return 23u; } }
            if (y==1) { if (x==1) { return 11u; } if (x==2) { return 13u; } if (x==3) { return 12u; } }
            if (y==2) { if (x==2) { return 13u; } if (x==4) { return 12u; } }
            if (y==3) { if (x==1) { return 11u; } if (x==3) { return 12u; } if (x==5) { return 6u; } }
        }
        case 1: {
            if (y==0) { if (x==2) { return 23u; } }
            if (y==1) { if (x==1) { return 11u; } if (x==2) { return 13u; } if (x==3) { return 12u; } if (x==5) { return 6u; } }
            if (y==2) { if (x==2) { return 13u; } if (x==4) { return 11u; } }
            if (y==3) { if (x==1) { return 11u; } if (x==3) { return 12u; } }
        }
        case 2: {
            if (y==0) { if (x==2) { return 23u; } if (x==3 || x==4) { return 6u; } if (x==5) { return 21u; } }
            if (y==1) { if (x==1 || x==3) { return 11u; } if (x==2) { return 13u; } }
            if (y==2) { if (x==2) { return 13u; } }
            if (y==3) { if (x==1) { return 11u; } if (x==3) { return 12u; } }
        }
        case 3: {
            if (y==0) { if (x==2) { return 23u; } if (x==3 || x==4 || x==5) { return 6u; } if (x==6) { return 21u; } }
            if (y==1) { if (x==1 || x==3) { return 11u; } if (x==2) { return 13u; } }
            if (y==2) { if (x==2) { return 13u; } }
            if (y==3) { if (x==1) { return 11u; } if (x==3) { return 12u; } }
        }
        case 4: {
            if (y==0) { if (x==2) { return 23u; } if (x==3 || x==4) { return 3u; } if (x==5) { return 11u; } }
            if (y==1) { if (x==1 || x==3) { return 11u; } if (x==2) { return 13u; } }
            if (y==2) { if (x==2) { return 13u; } }
            if (y==3) { if (x==1) { return 11u; } if (x==3) { return 12u; } }
        }
        case 5: {
            if (y==0) { if (x==2) { return 23u; } }
            if (y==1) { if (x==1) { return 11u; } if (x==2) { return 13u; } if (x==3) { return 12u; } if (x==5) { return 6u; } }
            if (y==2) { if (x==2) { return 13u; } if (x==4) { return 11u; } }
            if (y==3) { if (x==1) { return 11u; } if (x==3) { return 12u; } }
        }
        default: {}
    }
    return 0u;
}
// Independent sailor sprite, attached to the deck in boat-local coordinates.
fn ocean_sailor_sample(b: vec2<f32>, phase: f32) -> f32 {
    // The deck underscore occupies y=16+7/9 through 16+8/9.
    // The bottom pixels of the sailor's legs reach local y=3+8/9.
    // Align those pixel edges, not the character cell boundaries.
    let deck_y=16.0+7.0/9.0;
    let scale=1.0;
    let sailor=(b-vec2(31.0,deck_y-(3.0+8.0/9.0)*scale))/scale;
    let sx=i32(floor(sailor.x));
    let sy=i32(floor(sailor.y));
    if (sx<0 || sx>=8 || sy<0 || sy>=4) { return 0.0; }
    return ocean_glyph(ocean_sailor(sx,sy,phase),fract(sailor));
}
fn ocean_boat_sample(b: vec2<f32>) -> vec2<f32> {
    let ix=i32(floor(b.x));
    let iy=i32(floor(b.y));
    if (ix<0 || ix>=38 || iy<0 || iy>=23) { return vec2(0.0); }
    let ch=ocean_boat(ix,iy);
    let in_sail=iy>=3 && iy<=14 && abs(f32(ix)-21.0)<=f32(iy-2);
    let in_hull=iy>=16 && iy<=22 && ix>=7+max(0,iy-17) && ix<=37-max(0,iy-17);
    let coverage=select(0.0,1.0,in_sail || in_hull || ch!=0u);
    return vec2(ocean_glyph(ch,fract(b)),coverage);
}
fn ocean_linear(c: vec3<f32>) -> vec3<f32> {
    return select(c/12.92,pow((c+vec3(0.055))/1.055,vec3(2.4)),c>vec3(0.04045));
}
fn ocean_swell(x: f32, t: f32) -> f32 {
    return 0.019*sin(x*9.0-t*9.0)+0.009*sin(x*17.0+t*13.0+0.8)+0.004*sin(x*28.0-t*17.0);
}
// Three ASCII wing poses in a rigid local sprite: \\ /, - -, / \\.
fn ocean_bird_sample(b: vec2<f32>, flap: f32) -> f32 {
    let x=i32(floor(b.x));
    let y=i32(floor(b.y));
    if (x<0 || x>=3 || y<0 || y>=1) { return 0.0; }
    var ch=3u;
    if (x==1) { ch=1u; }
    else if (flap>0.30) { ch=select(11u,12u,x==0); }
    else if (flap< -0.30) { ch=select(12u,11u,x==0); }
    return ocean_glyph(ch,fract(b));
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let res=params.resolution;
    let aspect=res.x/res.y;
    // Keep a consistent number of rows and physically square glyph pixels.
    let pixel=max(1.0,floor(res.y/540.0));
    let cell_size=vec2(6.0,9.0)*pixel;
    let grid=uv*res/cell_size;
    let cell=floor(grid);
    let local=fract(grid);
    let pos=(cell+vec2(0.5))*cell_size/res;
    let p=vec2((pos.x-0.5)*aspect,pos.y);
    let t=params.loop_phase*6.283185307;
    let horizon=0.43;
    let waterline=0.64;
    let ink_sky=ocean_linear(vec3(0.49,0.63,0.67));
    let ink_boat=ocean_linear(vec3(0.83,0.87,0.79));
    let bg=ocean_linear(vec3(0.035,0.067,0.090));
    var ink=ink_sky;
    var ch=0u;
    // Quiet background stars; only four deliberately placed stars twinkle.
    let star=hash(cell+vec2(13.0,81.0));
    if (p.y<horizon-0.035 && star>0.982) {
        ch=select(1u,10u,star>0.997);
        ink=ink_sky*0.75;
    }
    var twinkle_positions=array<vec2<f32>,4>(
        vec2(0.13,0.12),vec2(0.43,0.085),vec2(0.61,0.24),vec2(0.91,0.11)
    );
    for (var i=0u; i<4u; i=i+1u) {
        let star_cell=floor(twinkle_positions[i]*res/cell_size);
        if (all(cell==star_cell)) {
            // Integer cycles preserve the seamless 120-second loop.
            let blink=fract(params.loop_phase*(24.0+f32(i)*4.0)+f32(i)*0.237);
            ch=select(10u,24u,blink>0.72);
            ink=ink_sky*select(0.85,1.25,blink>0.72);
        }
    }
    // Static ASCII moon and halo; only continuous moonlight breathes.
    let moon=vec2(aspect*0.31,0.17);
    let moon_ink=ocean_linear(vec3(0.90,0.94,0.86));
    let md=length(p-moon);
    let light_pos=vec2((uv.x-0.5)*aspect,uv.y);
    let light_dist=length(light_pos-moon);
    let sphere=exp(-pow(light_dist/0.145,2.0));
    let glow=0.5+0.5*sin(t*15.0);
    let lit_bg=bg+moon_ink*sphere*mix(0.025,0.045,glow);
    if (md<0.047) {
        ch=select(18u,19u,md<0.036);
        ink=moon_ink*0.85;
    } else if (md<0.094) {
        let halo=1.0-smoothstep(0.047,0.094,md);
        let density=0.44+0.35*halo;
        ch=16u;
        if (density>0.52) { ch=17u; }
        ink=moon_ink*(0.18+0.29*halo);
    }
    // The sea is a perspective field of travelling, interfering wave crests.
    let depth=clamp((p.y-horizon)/(1.0-horizon),0.0,1.0);
    if (p.y>=horizon) {
        let z=1.0/(0.12+depth);
        let world_x=p.x*z;
        let phase=world_x*7.0+z*5.0-t*11.0;
        let w=sin(phase)+0.43*sin(world_x*12.0-z*3.0+t*7.0);
        let crest=smoothstep(0.35,1.1,w);
        let trough=(1.0-smoothstep(-1.2,-0.15,w));
        let noise=hash(cell+vec2(51.0,7.0));
        ch=select(1u,3u,noise>0.55);
        if (crest>0.15) { ch=5u; }
        if (crest>0.55) { ch=7u; }
        if (crest>0.87 && depth>0.25) { ch=8u; }
        if (trough>0.55) { ch=select(0u,1u,noise>0.55); }
        let intensity=(0.32+0.68*crest)*(0.52+0.48*depth);
        ink=ocean_linear(mix(vec3(0.16,0.34,0.40),vec3(0.47,0.71,0.72),crest))*intensity;
        // Broken moon reflection follows the same crests.
        let refl=abs(p.x-moon.x-0.026*sin(z*3.0+t*4.0));
        if (refl<0.022+depth*0.10 && crest>0.43) {
            ch=select(5u,7u,crest>0.78);
            ink=mix(ink,ocean_linear(vec3(0.66,0.78,0.72)),0.36+0.35*crest);
        }
    }
    // The sea stays on the screen character grid; the boat does not.
    let sea=mix(lit_bg,ink,ocean_glyph(ch,local));
    let bx=-aspect/6.0+0.028*sin(t*2.0);
    let by=waterline+ocean_swell(bx,t);
    let span=0.13;
    let slope=(ocean_swell(bx+span,t)-ocean_swell(bx-span,t))/(2.0*span);
    let roll=clamp(atan(slope)*0.65,-0.18,0.18);
    let boat_cell=cell_size/res.y;
    let screen=vec2((uv.x-0.5)*aspect,uv.y);
    let q=rotate_point(screen-vec2(bx,by),-roll);
    let b=q/boat_cell+vec2(19.0,19.5);
    var boat=vec2(0.0);
    // Four subpixel samples soften the rotated bitmap edges without changing
    // the ASCII layout. Only sample inside the boat's bounding rectangle.
    if (b.x>=-1.0 && b.x<39.0 && b.y>=-1.0 && b.y<24.0) {
        let dx=rotate_point(vec2(0.25/res.y,0.0),-roll)/boat_cell;
        let dy=rotate_point(vec2(0.0,0.25/res.y),-roll)/boat_cell;
        boat=(ocean_boat_sample(b-dx-dy)+ocean_boat_sample(b+dx-dy)
             +ocean_boat_sample(b-dx+dy)+ocean_boat_sample(b+dx+dy))*0.25;
    }
    var rgb=sea*(1.0-boat.y)+bg*(boat.y-boat.x)+ink_boat*boat.x;
    // Occasional seabirds. Three crossings per 120-second loop, two of
    // them in pairs. Enter and leave beyond the screen, never teleport visibly.
    let flight_time=fract(params.loop_phase*3.0)*40.0;
    let flight_index=i32(floor(params.loop_phase*3.0));
    for (var bird=0; bird<2; bird=bird+1) {
        if (bird==1 && flight_index==1) { continue; }
        let age=flight_time-4.0-f32(bird)*1.7;
        if (age<0.0 || age>=17.0) { continue; }
        let u=age/17.0;
        let travel=mix(-0.57,0.57,u)*aspect;
        let direction=select(1.0,-1.0,flight_index==1);
        // Seeded altitude waypoints, smoothly interpolated over each crossing.
        // Each bird and crossing has its own trajectory, with no frame jitter.
        let flight_seed=f32(flight_index*2+bird);
        let route=u*5.0;
        let waypoint=floor(route);
        let blend=smoothstep(0.0,1.0,fract(route));
        let h0=hash(vec2(waypoint+11.0,flight_seed+73.0));
        let h1=hash(vec2(waypoint+12.0,flight_seed+73.0));
        let base_height=0.14+0.12*hash(vec2(f32(flight_index)+4.0,91.0));
        let altitude=base_height+0.035*f32(bird)+0.13*(mix(h0,h1,blend)-0.5)
                     +0.008*sin(age*2.1+flight_seed);
        let center=vec2(travel*direction,altitude);
        let bird_cell=boat_cell*0.9;
        let bird_pos=(screen-center)/bird_cell+vec2(1.5,0.5);
        if (bird_pos.x>=-1.0 && bird_pos.x<4.0 && bird_pos.y>=-1.0 && bird_pos.y<2.0) {
            let flap=sin(age*6.283185307*1.4+f32(bird)*1.8);
            let delta=vec2(0.25/res.y)/bird_cell;
            let mask=(ocean_bird_sample(bird_pos-delta,flap)
                     +ocean_bird_sample(bird_pos+delta,flap)
                     +ocean_bird_sample(bird_pos+vec2(delta.x,-delta.y),flap)
                     +ocean_bird_sample(bird_pos+vec2(-delta.x,delta.y),flap))*0.25;
            rgb=mix(rgb,ink_sky*0.85,mask*(1.0-boat.y));
        }
    }
    // Composite the sailor independently over the boat, sharing its transform.
    if (b.x>=30.0 && b.x<40.0 && b.y>=11.0 && b.y<18.0) {
        let dx=rotate_point(vec2(0.25/res.y,0.0),-roll)/boat_cell;
        let dy=rotate_point(vec2(0.0,0.25/res.y),-roll)/boat_cell;
        let sailor=(ocean_sailor_sample(b-dx-dy,params.loop_phase)
                  +ocean_sailor_sample(b+dx-dy,params.loop_phase)
                  +ocean_sailor_sample(b-dx+dy,params.loop_phase)
                  +ocean_sailor_sample(b+dx+dy,params.loop_phase))*0.25;
        rgb=mix(rgb,ink_boat,sailor);
    }
    // Foreground water is a true occluder, including the empty spaces
    // between its ASCII glyphs. A nearer swell can rise above the keel.
    let near_swell=ocean_swell(screen.x+0.045,t+0.13);
    let surface=waterline+near_swell;
    let aa=0.75/res.y;
    let submerged=smoothstep(-aa,aa,screen.y-surface);
    // Restore the original sea wherever the foreground water hides the boat.
    rgb=mix(rgb,sea,submerged);
    // A short line of foam follows the same foreground crest on the ASCII grid.
    let crest_surface=waterline+ocean_swell(p.x+0.045,t+0.13);
    let foam_span=1.0-smoothstep(0.18,0.29,abs(p.x-bx));
    if (abs(p.y-crest_surface)<boat_cell.y*0.55 && foam_span>0.0) {
        let wave_ch=select(5u,7u,hash(cell)>0.48);
        let wave_mask=ocean_glyph(wave_ch,local);
        rgb=mix(rgb,ocean_linear(vec3(0.45,0.69,0.69)),wave_mask*foam_span);
    }
    return vec4(rgb,1.0);
}
