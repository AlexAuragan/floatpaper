// Bounded, local vertical pixel sorting. Unlike UV displacement, this
// reorders the actual RGB samples of each contrast- and color-adaptive span
// by quantized perceptual luminance, with stable ties.
//
// The 40-cell limit bounds per-fragment work; a histogram replaces an O(n^2)
// comparison sort. Each cell represents a sample along a vertical column.
// All positions below are in the original Courbet image's UV coordinates.

const PORTRAIT_ASPECT: f32 = 1500.0 / 1228.0;
const CELLS: i32 = 40;
const BINS: i32 = 32;
const OUTER_EDGE_NOISE: f32 = 0.38;
const EYE_EDGE_NOISE: f32 = 0.48;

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

// Two scales of image-anchored value noise. Stretch the features vertically
// so the irregular boundary follows the direction of the sorted pixels.
fn edge_noise(p: vec2<f32>) -> f32 {
    let q = floor(p);
    let f = smoothstep(vec2(0.0), vec2(1.0), fract(p));
    let a = mix(hash(q), hash(q + vec2(1.0, 0.0)), f.x);
    let b = mix(hash(q + vec2(0.0, 1.0)), hash(q + vec2(1.0, 1.0)), f.x);
    return 2.0 * mix(a, b, f.y) - 1.0;
}

fn feathered_ellipse(p: vec2<f32>, center: vec2<f32>, radius: vec2<f32>, noise: f32) -> f32 {
    let d = length((p - center) / radius);
    // Widen the transition, and jitter its contour rather than adding
    // noise to the opacity of the fully sorted interior.
    return 1.0 - smoothstep(0.48, 1.08, d + OUTER_EDGE_NOISE * noise);
}

fn sort_mask(p: vec2<f32>) -> f32 {
    // The center of the viewer-left eye is an untouched island. Never
    // allow edge noise to make this region eligible as a source either.
    let eye_d = length((p - vec2(0.409, 0.391)) / vec2(0.105, 0.083));
    if eye_d <= 0.65 {
        return 0.0;
    }

    let noise = 0.70 * edge_noise(p * vec2(90.0, 19.0))
              + 0.30 * edge_noise(p * vec2(260.0, 72.0) + vec2(13.2, 7.1));

    // Keep the original regions and strengths, but feather their boundaries
    // with spatially coherent noise. Both scans and destinations share it.
    let face = feathered_ellipse(p, vec2(0.492, 0.452), vec2(0.235, 0.342), noise);
    let forehead = feathered_ellipse(p, vec2(0.478, 0.260), vec2(0.205, 0.150), noise);
    let jaw = feathered_ellipse(p, vec2(0.501, 0.626), vec2(0.175, 0.168), noise);
    let hair = 0.70 * feathered_ellipse(p, vec2(0.666, 0.438), vec2(0.120, 0.235), noise);
    let arm = 0.82 * feathered_ellipse(p, vec2(0.765, 0.365), vec2(0.150, 0.160), noise);

    // Noise breaks up the inner contour but the radial guard keeps the
    // original protected eye core exactly intact.
    let eye_edge = smoothstep(0.65, 0.82, eye_d)
                 * smoothstep(0.65, 1.12, eye_d + EYE_EDGE_NOISE * noise);
    return max(max(face, forehead), max(jaw, max(hair, arm))) * eye_edge;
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
struct SortCell {
    key: i32,
    color: vec3<f32>,
    tolerance_scale: f32,
}

fn cell_info(x: f32, y: f32, low: f32, high: f32) -> SortCell {
    let p = vec2(x, y);
    let u = screen_uv(p);
    if any(p < vec2(0.0)) || any(p > vec2(1.0))
        || any(u < vec2(0.0)) || any(u > vec2(1.0)) || sort_mask(p) < 0.045 {
        return SortCell(-1, vec3(0.0), 1.0);
    }
    let c = cell_sample(x, y);
    let luma = sort_luma(c);
    // Keep dark iris and eyebrow samples eligible even at the quiet phase.
    let right_eye = ellipse_mask(p, vec2(0.550, 0.394), vec2(0.112, 0.085));
    let local_low = low * (1.0 - 0.85 * right_eye);
    if luma < local_low || luma > high {
        return SortCell(-1, vec3(0.0), 1.0);
    }
    // Approximate display-space RGB: compare both color and brightness,
    // with an inexpensive perceptual transform of the linear source.
    let color = sqrt(clamp(c.rgb, vec3(0.0), vec3(1.0)));
    return SortCell(min(i32(luma * f32(BINS)), BINS - 1), color, 1.0 + 0.65 * right_eye);
}

// A span ends at a strong transition between adjacent original samples.
// This is symmetric: both search directions agree on the same boundaries.
fn joins_span(a: SortCell, b: SortCell, tolerance: f32) -> bool {
    if a.key < 0 || b.key < 0 {
        return false;
    }
    let diff = a.color - b.color;
    let distance_squared = dot(diff * diff, vec3(0.30, 0.50, 0.20));
    let limit = tolerance * max(a.tolerance_scale, b.tolerance_scale);
    return distance_squared <= limit * limit;
}

// Independent, repeatable time signals for neighboring noise anchors.
// Interpolate in X rather than duplicating the anchor's image pixels.
fn span_motion(band: f32, phase: f32) -> vec4<f32> {
    let steps = 96.0 + floor(hash(vec2(band, 27.1)) * 80.0);
    let clock = fract(fract(phase) + hash(vec2(band, 42.8))) * steps;
    let tick = floor(clock);
    let next_tick = (tick + 1.0) % steps;
    let blend = smoothstep(0.0, 1.0, fract(clock));
    let held = hash(vec2(band, tick + 101.0));
    let noise = mix(hash(vec2(band, tick + 301.0)),
                    hash(vec2(band, next_tick + 301.0)), blend);
    let pulse = mix(hash(vec2(band, tick + 701.0)),
                    hash(vec2(band, next_tick + 701.0)), blend);
    return vec4(held, noise, pulse, hash(vec2(band, tick + 9.11)));
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let original = sample_source(uv);
    let p = portrait_uv(uv);
    let mask = sort_mask(p);
    let strength = clamp(params.strength, 0.0, 1.0);
    if mask < 0.025 || strength <= 0.0 {
        return original;
    }

    // offset.x controls lateral noise coherence, not a rigid strip width.
    // Always sort the actual image column; adjacent columns with similar
    // colors naturally have similar spans without cloning their RGB values.
    let width_at_1080 = select(12.0, max(params.offset.x, 1.0), params.offset.x > 0.0);
    let columns = max(1.0, floor(PORTRAIT_ASPECT * 1080.0 / width_at_1080 + 0.5));
    let anchor = p.x * columns - 0.5;
    let band = floor(anchor);
    let lateral = smoothstep(0.0, 1.0, fract(anchor));
    let motion = mix(span_motion(band, params.phase), span_motion(band + 1.0, params.phase), lateral);
    let held = motion.x;
    let noise = motion.y;
    let pulse = motion.z;
    let sample_x = p.x;

    // Contrast thresholds protect extreme darks and highlights. A separate
    // animated color tolerance creates boundaries within the eligible area.
    // offset.y is optional: zero selects the scene's default tolerance.
    let low = mix(0.065, 0.235, noise);
    let high = mix(0.84, 0.99, pulse);
    let base_tolerance = select(0.22, clamp(params.offset.y, 0.02, 1.0), params.offset.y > 0.0);
    let tolerance = base_tolerance * mix(0.75, 1.35, pulse);

    // Bound the maximum work with staggered windows as before, but the
    // actual contiguous spans inside them now follow the image's contrast.
    let pitch = max(params.spacing * params.resolution.y / 1080.0, 1.0)
        / params.resolution.y;
    let stagger = mix(hash(vec2(band, 18.43)), hash(vec2(band + 1.0, 18.43)), lateral)
        * f32(CELLS) + floor(held * 19.0);
    let coordinate = p.y / pitch + stagger;
    let block = floor(coordinate / f32(CELLS)) * f32(CELLS) - stagger;
    let lane = clamp(i32(floor(coordinate - floor(coordinate / f32(CELLS)) * f32(CELLS))), 0, CELLS - 1);
    let first_y = (block + 0.5) * pitch;
    let target_cell = cell_info(sample_x, first_y + f32(lane) * pitch, low, high);
    let target_bin = target_cell.key;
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

    // Scan in both directions. Compare adjacent source cells rather than
    // comparing every candidate against the destination pixel; the latter
    // would create inconsistent runs depending on where the scan starts.
    var neighbor = target_cell;
    for (var j = lane - 1; j >= 0; j -= 1) {
        let candidate = cell_info(sample_x, first_y + f32(j) * pitch, low, high);
        if !joins_span(candidate, neighbor, tolerance) { break; }
        keys[j] = candidate.key;
        histogram[candidate.key] += 1;
        start = j;
        neighbor = candidate;
    }
    neighbor = target_cell;
    for (var j = lane + 1; j < CELLS; j += 1) {
        let candidate = cell_info(sample_x, first_y + f32(j) * pitch, low, high);
        if !joins_span(candidate, neighbor, tolerance) { break; }
        keys[j] = candidate.key;
        histogram[candidate.key] += 1;
        end = j;
        neighbor = candidate;
    }
    if end - start < 2 {
        return original;
    }

    // Adjacent columns share a smoothly varying direction signal rather
    // than flipping every pixel independently.
    var rank = lane - start;
    if motion.w < 0.30 {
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
