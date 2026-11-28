// Campfire lighting and radially rising smoke, attached to the rotating planet.
// Scene contract: offset = normalized planet center, spacing = SVG quad height
// as a fraction of viewport height, rotation = initial clockwise angle, period
// = one planet revolution. Apply to the isolated planet layer (transparent).
fn camp_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f*f*(vec2(3.0)-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1.0,0.0)),w.x),
               mix(hash(i+vec2(0.0,1.0)),hash(i+vec2(1.0,1.0)),w.x),w.y);
}
// The river's unique SVG fill is a water-only material mask. The centerline
// follows the original meander in SVG coordinates, with distance measured
// along the stream rather than along a fixed screen axis.
fn river_coordinates(p: vec2<f32>) -> vec2<f32> {
    var points = array<vec2<f32>, 24>(vec2(-218.0,-187.0), vec2(-177.0,-168.0), vec2(-144.0,-146.0), vec2(-124.0,-124.0), vec2(-124.0,-105.0), vec2(-137.0,-83.0), vec2(-157.0,-56.0), vec2(-164.0,-32.0), vec2(-154.0,-7.0), vec2(-132.0,8.0), vec2(-96.0,16.0), vec2(-60.0,24.0), vec2(-30.0,39.0), vec2(-11.0,61.0), vec2(-8.0,80.0), vec2(-20.0,103.0), vec2(-32.0,128.0), vec2(-31.0,150.0), vec2(-12.0,172.0), vec2(20.0,191.0), vec2(65.0,205.0), vec2(111.0,222.0), vec2(143.0,243.0), vec2(171.0,267.0));
    var best = 1e9;
    var result = vec2(0.0);
    var along = 0.0;
    for (var i = 0; i < 23; i = i+1) {
        let start = points[i];
        let segment = points[i+1]-start;
        let len = length(segment);
        let dir = segment/len;
        let u = clamp(dot(p-start,dir),0.0,len);
        let delta = p-start-dir*u;
        let d = dot(delta,delta);
        if d < best {
            best = d;
            result = vec2(along+u,dot(delta,vec2(-dir.y,dir.x)));
        }
        along += len;
    }
    return result;
}

// Periodic noise in downstream distance. Wrap the hash lattice, not the
// interpolated value, so advection remains continuous at the loop seam.
fn river_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f*f*(vec2(3.0)-2.0*f);
    let x0 = i.x-floor(i.x/32.0)*32.0;
    let x1 = x0+1.0-floor((x0+1.0)/32.0)*32.0;
    return mix(mix(hash(vec2(x0,i.y)),hash(vec2(x1,i.y)),w.x),
               mix(hash(vec2(x0,i.y+1.0)),hash(vec2(x1,i.y+1.0)),w.x),w.y);
}

fn river_current(p: vec2<f32>, phase: f32) -> f32 {
    let st = river_coordinates(p);
    let travel = phase*32.0*9.0;
    let advected = st.x/20.0-travel;
    let across = st.y/5.5;
    let drift = sin(st.x*0.035+phase*6.283185307*13.0)*0.24;
    let n = river_noise(vec2(advected,across+drift));
    let glints = smoothstep(0.62,0.88,n);
    let ripple = 0.5+0.5*sin(6.283185307*(st.x/31.0-phase*186.0)+st.y*0.12);
    return 0.80+0.28*n+0.60*glints*(0.60+0.40*ripple);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_source(uv);
    let aspect = params.resolution.x / params.resolution.y;
    let theta = radians(params.rotation) + params.phase * 6.283185307;
    let screen = (uv - params.offset) * vec2(aspect, 1.0);
    let p = rotate_point(screen, -theta) / params.spacing * 990.0;
    // SVG fire base (638,262), centered on (450,450).
    let radial = normalize(vec2(1.0,-1.0));
    let tangent = vec2(-radial.y,radial.x);
    let q = p - vec2(188.0,-188.0);
    let h = dot(q,radial);
    let x = dot(q,tangent);
    let t = params.loop_phase * 6.283185307;
    let power = clamp(params.strength,0.0,1.0);
    let flicker = 0.83 + 0.10*sin(t*113.0) + 0.07*sin(t*211.0+0.6);
    let light_q = q - radial*12.0;
    let distance2 = dot(light_q,light_q);
    let illumination = exp(-distance2/(58.0*58.0))*flicker;
    let moon = 0.17 + 0.12*clamp(0.5-screen.y/params.spacing,0.0,1.0);
    let warm = vec3(1.0,0.32,0.075);
    // A black-to-transparent radial shadow, confined to the planet's own
    // coverage. The interior disappears into night while the surface rim
    // remains visible. Apply before firelight, so the fire can illuminate it.
    let interior = 1.0 - 0.94*(1.0-smoothstep(95.0,255.0,length(p)));
    var rgb = c.rgb * (moon*interior + 0.76*illumination)
        + warm*c.a*illumination*0.019*power;
    // Only the original river fill receives the moving material. Foreground
    // trees, stones and banks already cover the water in the sprite.
    let water_rgb = vec3(0.0666259,0.1980693,0.2158605);
    let water_distance = length(c.rgb/max(c.a,0.00001)-water_rgb);
    let water = (1.0-smoothstep(0.010,0.045,water_distance))*smoothstep(0.65,0.98,c.a);
    if water > 0.001 && length(p) < 272.0 {
        let current = river_current(p,params.loop_phase);
        rgb *= mix(1.0,current,water*power);
        // Small cool reflections are suppressed in the deliberately dark interior.
        rgb += vec3(0.012,0.030,0.037)*max(current-1.0,0.0)*water*c.a*interior*power;
    }
    var a = c.a;
    // Avoid expensive smoke and spark calculations away from the campfire.
    // This branch contains no texture sampling or implicit derivatives.
    if abs(x) > 105.0 || h < -105.0 || h > 160.0 {
        return vec4(rgb,a);
    }
    let halo = (exp(-distance2/(37.0*37.0))*0.065
              + exp(-distance2/(15.0*15.0))*0.12)*flicker*power;
    rgb = rgb*(1.0-halo)+warm*halo;
    a = a+halo*(1.0-a);
    // Advect overlapping, expanding smoke puffs outward from the flame.
    // Eight staggered births per six-second cycle (100 cycles per scene loop).
    // Fade at both ends so recycling never introduces a visible jump.
    if h > 17.0 && h < 160.0 && abs(x) < 85.0 {
        var smoke_alpha = 0.0;
        var smoke_rgb = vec3(0.0);
        for (var i = 0; i < 8; i = i+1) {
            let id = f32(i);
            let age = fract(params.loop_phase*100.0+id/8.0);
            let height = 25.0+age*99.0;
            let seed = hash(vec2(id,43.0));
            let drift = age*age*(12.0+seed*16.0)
                + sin(age*7.0+id*2.31+t*13.0)*age*11.0;
            let width = 4.5+age*(12.0+seed*7.0);
            let stretch = 7.0+age*15.0;
            let local = vec2((x-drift)/width,(h-height)/stretch);
            let n = camp_noise(local*2.1+vec2(id*19.7,age*2.4));
            let density = exp(-dot(local,local)*1.8)
                * smoothstep(0.05,0.85,n);
            let life = smoothstep(0.0,0.12,age)
                * (1.0-smoothstep(0.42,1.0,age));
            let opacity = density*life*0.19*power;
            let tint = vec3(0.075,0.072,0.070)+warm*0.05*(1.0-age);
            smoke_rgb = smoke_rgb*(1.0-opacity)+tint*opacity;
            smoke_alpha = smoke_alpha+opacity*(1.0-smoke_alpha);
        }
        rgb = rgb*(1.0-smoke_alpha)+smoke_rgb;
        a = a+smoke_alpha*(1.0-a);
    }
    // Two irregular tapered tongues with a warm inner core. Periodic temporal
    // noise changes their silhouette instead of scaling a static flame image.
    let v = clamp(h/34.0,0.0,1.0);
    let gust = sin(t*337.0+v*4.0)*2.3+sin(t*193.0-v*6.0)*1.6;
    let bend = v*gust + v*v*3.0*sin(t*71.0);
    let height = 32.0+4.5*sin(t*239.0)+3.0*sin(t*401.0+1.0);
    let profile = max(0.0,1.0-h/height);
    let outer_width = 10.0*pow(profile,0.70);
    let tongue = sin(v*8.0+t*283.0)*1.6*v;
    let body = (1.0-smoothstep(max(0.0,outer_width-1.1),outer_width+1.1,abs(x-bend-tongue)))
        *smoothstep(-2.0,2.0,h)*(1.0-smoothstep(height-3.0,height,h));
    let side_h = height*0.70+3.5*sin(t*307.0);
    let side_width = 4.0*max(0.0,1.0-h/side_h);
    let side = (1.0-smoothstep(max(0.0,side_width-0.8),side_width+0.8,abs(x+5.0-v*2.0-bend)))
        *smoothstep(-1.0,3.0,h)*(1.0-smoothstep(side_h-3.0,side_h,h));
    let flame = clamp(max(body,side)*power,0.0,1.0);
    let core_width = 4.4*max(0.0,1.0-h/22.0);
    let core = (1.0-smoothstep(max(0.0,core_width-0.8),core_width+0.8,abs(x-bend*0.55)))
        *smoothstep(-1.0,2.0,h)*(1.0-smoothstep(18.0,23.0,h));
    let flame_color = mix(vec3(0.95,0.15,0.022),vec3(1.0,0.77,0.29),
        clamp(core+0.20*(1.0-v),0.0,1.0));
    rgb = rgb*(1.0-flame)+flame_color*flame;
    a = a+flame*(1.0-a);
    var sparks = 0.0;
    for (var i = 0; i < 9; i = i+1) {
        let id = f32(i);
        let age = fract(params.loop_phase*(85.0+floor(hash(vec2(id,13.0))*65.0))+hash(vec2(id,9.0)));
        let height = 10.0+age*(38.0+hash(vec2(id,51.0))*72.0);
        let side = (hash(vec2(id,91.0))-0.5)*(7.0+age*44.0)+sin(age*6.0+id)*5.0*age;
        let d = length(vec2(x-side,h-height));
        let radius = 0.9+hash(vec2(id,44.0))*1.2;
        let life = smoothstep(0.0,0.08,age)*(1.0-smoothstep(0.40,1.0,age));
        sparks += (1.0-smoothstep(radius*0.3,radius,d))*life;
    }
    let ember = clamp(sparks*power,0.0,1.0);
    rgb = rgb*(1.0-ember)+vec3(1.0,0.48,0.11)*ember;
    a = a+ember*(1.0-a);
    return vec4(rgb,a);
}
