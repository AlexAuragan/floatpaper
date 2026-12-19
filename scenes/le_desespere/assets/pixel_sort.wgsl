// Bounded, local vertical pixel sorting. Unlike UV displacement, this
// reorders the actual RGB samples of each contiguous eligible interval by
// quantized perceptual luminance, with stable ties.
//
// The 40-cell limit bounds per-fragment work; a histogram replaces an O(n^2)
// comparison sort. Each cell represents a sample along a vertical column.
// All positions below are in the original Courbet image's UV coordinates.

const PORTRAIT_ASPECT: f32 = 1500.0 / 1228.0;
const CELLS: i32 = 40;
const BINS: i32 = 32;

fn portrait_uv(uv: vec2<f32>) -> vec2<f32> {
    let aspect = params.resolution.x / params.resolution.y;
    return vec2(
        0.5 + (uv.x - 0.5) * aspect / 1.7777778,
        0.5 + (uv.y - 0.5) / 1.4554074
    );
}

fn screen_uv(p: vec2<f32>) -> vec2<f32> {
    let aspect = params.resolution.x / params.resolution.y;
    return vec2(
        0.5 + (p.x - 0.5) * 1.7777778 / aspect,
        0.5 + (p.y - 0.5) * 1.4554074
    );
}


fn ellipse_mask(p: vec2<f32>, center: vec2<f32>, radius: vec2<f32>) -> f32 {
    let d = length((p - center) / radius);
    return 1.0 - smoothstep(0.65, 1.0, d);
}

fn sort_mask(p: vec2<f32>) -> f32 {
    // Broad face-centered distortion, from forehead to jaw. The hair halo
    // and a softer arm mask extend the streaks onto the raised left arm
    // (on the viewer's right), keeping the face as the center of the effect.
    let face = ellipse_mask(p, vec2(0.492, 0.452), vec2(0.235, 0.342));
    let forehead = ellipse_mask(p, vec2(0.478, 0.260), vec2(0.205, 0.150));
    let jaw = ellipse_mask(p, vec2(0.501, 0.626), vec2(0.175, 0.168));
    let hair = 0.70 * ellipse_mask(p, vec2(0.666, 0.438), vec2(0.120, 0.235));
    let arm = 0.82 * ellipse_mask(p, vec2(0.765, 0.365), vec2(0.150, 0.160));

    // The viewer-left eye is an untouched island. Both destination pixels
    // and source cells respect this mask; the right eye is now sortable.
    let left_eye = ellipse_mask(p, vec2(0.409, 0.391), vec2(0.105, 0.083));
    return max(max(face, forehead), max(jaw, max(hair, arm))) * (1.0 - left_eye);
}

fn sort_luma(c: vec4<f32>) -> f32 {
    // sqrt of linear-light Rec.709 luminance is a cheap perceptual proxy.
    return sqrt(clamp(dot(c.rgb, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0));
}

fn cell_sample(x: f32, y: f32) -> vec4<f32> {
    return textureSampleLevel(source, source_sampler, screen_uv(vec2(x, y)), 0.0);
}

// A cell outside the region, outside the visible viewport, or below/above
// the brightness threshold terminates the current sorting interval.
fn cell_bin(x: f32, y: f32, low: f32, high: f32) -> i32 {
    let p = vec2(x, y);
    let u = screen_uv(p);
    if x < 0.0 || x > 1.0 || u.x < 0.0 || u.x > 1.0 || sort_mask(p) < 0.16 {
        return -1;
    }
    let luma = sort_luma(cell_sample(x, y));
    // Keep dark iris and eyebrow samples eligible even at the quiet phase,
    // so the right eye continues to fracture while the left stays clear.
    let right_eye = ellipse_mask(p, vec2(0.550, 0.394), vec2(0.112, 0.085));
    let local_low = low * (1.0 - 0.85 * right_eye);
    if luma < local_low || luma > high {
        return -1;
    }
    return min(i32(luma * f32(BINS)), BINS - 1);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let original = sample_source(uv);
    let p = portrait_uv(uv);
    let mask = sort_mask(p);
    let strength = clamp(params.strength, 0.0, 1.0);
    if mask < 0.025 || strength <= 0.0 {
        return original;
    }

    // offset.x controls the horizontal strip width at a 1080px canvas
    // height, independently of spacing (the vertical sample-cell pitch).
    // Sample one representative X for every strip: sharing timing alone
    // would still leave individual screen columns sorting independently.
    let width_at_1080 = select(12.0, max(params.offset.x, 1.0), params.offset.x > 0.0);
    let columns = max(1.0, floor(PORTRAIT_ASPECT * 1080.0 / width_at_1080 + 0.5));
    let band = floor(p.x * columns);
    let sample_x = (band + 0.5) / columns;

    // Each strip has its own update rate and phase offset. The fast
    // held random signal gives glitch-like jumps; interpolated noise changes
    // the threshold and intensity between those jumps. Everything wraps at
    // one effect cycle rather than accumulating non-looping random state.
    let steps = 96.0 + floor(hash(vec2(band, 27.1)) * 80.0);
    let clock = fract(fract(params.phase) + hash(vec2(band, 42.8))) * steps;
    let tick = floor(clock);
    let next_tick = (tick + 1.0) % steps;
    let blend = smoothstep(0.0, 1.0, fract(clock));
    let held = hash(vec2(band, tick + 101.0));
    let noise = mix(hash(vec2(band, tick + 301.0)),
                    hash(vec2(band, next_tick + 301.0)), blend);
    let pulse = mix(hash(vec2(band, tick + 701.0)),
                    hash(vec2(band, next_tick + 701.0)), blend);

    // Independent threshold fluctuations let some columns sweep through
    // shadows while others break apart into much shorter sorted intervals.
    let low = mix(0.025, 0.215, noise);
    let high = mix(0.93, 1.0, pulse);

    // Sort along image Y. Scale cells with portrait height and never use
    // subpixel cells. The stagger changes abruptly, giving vertical tears
    // whose start and end jump independently of neighboring columns.
    let pitch = max(params.spacing * params.resolution.y / 1080.0, 1.0)
        / params.resolution.y;
    let stagger = hash(vec2(band, 18.43)) * f32(CELLS)
        + floor(held * 19.0);
    let coordinate = p.y / pitch + stagger;
    let block = floor(coordinate / f32(CELLS)) * f32(CELLS) - stagger;
    let lane = clamp(i32(floor(coordinate - floor(coordinate / f32(CELLS)) * f32(CELLS))), 0, CELLS - 1);
    let first_y = (block + 0.5) * pitch;
    let target_bin = cell_bin(sample_x, first_y + f32(lane) * pitch, low, high);
    if target_bin < 0 {
        return original;
    }

    var keys: array<i32, 40>;
    var histogram: array<i32, 32>;
    for (var j = 0; j < BINS; j += 1) {
        histogram[j] = 0;
    }
    keys[lane] = target_bin;
    histogram[target_bin] = 1;
    var start = lane;
    var end = lane;

    // Walk only the connected eligible interval containing this fragment.
    for (var j = lane - 1; j >= 0; j -= 1) {
        let key = cell_bin(sample_x, first_y + f32(j) * pitch, low, high);
        if key < 0 { break; }
        keys[j] = key;
        histogram[key] += 1;
        start = j;
    }
    for (var j = lane + 1; j < CELLS; j += 1) {
        let key = cell_bin(sample_x, first_y + f32(j) * pitch, low, high);
        if key < 0 { break; }
        keys[j] = key;
        histogram[key] += 1;
        end = j;
    }
    if end - start < 3 {
        return original;
    }

    // Random column-local reversals create twitching upward/downward tears.
    // Stable tie order still preserves each original sample once.
    var rank = lane - start;
    if hash(vec2(band, tick + 9.11)) < 0.30 {
        rank = end - lane;
    }
    var wanted = 0;
    for (var j = 0; j < BINS; j += 1) {
        if rank < histogram[j] {
            wanted = j;
            break;
        }
        rank -= histogram[j];
    }

    var selected = lane;
    for (var j = start; j <= end; j += 1) {
        if keys[j] == wanted {
            if rank == 0 {
                selected = j;
                break;
            }
            rank -= 1;
        }
    }

    let sorted = cell_sample(sample_x, first_y + f32(selected) * pitch);
    // A restrained chromatic fringe inside the sorted intervals. Channel
    // samples stay within the same eligible interval, so they cannot pull
    // pixels from the protected eye.
    let fringe = 0.10 + 0.38 * pulse;
    let red = cell_sample(sample_x, first_y + f32(min(selected + 1, end)) * pitch);
    let blue = cell_sample(sample_x, first_y + f32(max(selected - 1, start)) * pitch);
    let split = vec4(mix(sorted.r, red.r, fringe), sorted.g,
                     mix(sorted.b, blue.b, fringe), sorted.a);
    let amount = mask * strength * (0.79 + 0.21 * pulse);
    return mix(original, split, amount);
}
