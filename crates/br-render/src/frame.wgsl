
// The video's frame: its shadow, then the video with rounded corners.

@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct FrameParams {
    // Video rectangle: x, y, width, height.
    rect: vec4<f32>,
    canvas: vec2<f32>,
    radius: f32,
    sigma: f32,
    opacity: f32,
    offset_y: f32,
    // Top-left of the canvas in the render target (framebuffer pixels).
    origin: vec2<f32>,
    // Rows of projective maps, from the canvas as seen: to the canvas before
    // the tilt, and to fractions of the video when the shutter opens and closes.
    to_flat: array<vec4<f32>, 3>,
    opening: array<vec4<f32>, 3>,
    closing: array<vec4<f32>, 3>,
    // Images averaged while the shutter is open.
    samples: f32,
}

fn project(row0: vec4<f32>, row1: vec4<f32>, row2: vec4<f32>, p: vec2<f32>) -> vec2<f32> {
    let q = vec3<f32>(p, 1.0);
    return vec2<f32>(dot(row0.xyz, q), dot(row1.xyz, q)) / dot(row2.xyz, q);
}

@group(0) @binding(0) var<uniform> frame: FrameParams;

fn gaussian(x: f32, sigma: f32) -> f32 {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (2.5066283 * sigma);
}

// erf approximation (Abramowitz and Stegun 7.1.27), two at a time.
fn erf2(x: vec2<f32>) -> vec2<f32> {
    let s = sign(x);
    let a = abs(x);
    var r = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
    r = r * r;
    return s - s / (r * r);
}

// Blurred rounded box: the box's indicator convolved with a Gaussian,
// exact along x (erf) for each row of the rounded profile, and integrated
// numerically along y over +-3 sigma.
fn shadow_x(x: f32, y: f32, sigma: f32, corner: f32, half: vec2<f32>) -> f32 {
    let delta = min(half.y - corner - abs(y), 0.0);
    let curved = half.x - corner + sqrt(max(0.0, corner * corner - delta * delta));
    let integral = 0.5 + 0.5 * erf2((x + vec2<f32>(-curved, curved)) * (0.70710678 / sigma));
    return integral.y - integral.x;
}

fn rounded_box_shadow(centre: vec2<f32>, half: vec2<f32>, p: vec2<f32>, sigma: f32, corner: f32) -> f32 {
    let q = p - centre;
    let low = q.y - half.y;
    let high = q.y + half.y;
    let start = clamp(-3.0 * sigma, low, high);
    let end = clamp(3.0 * sigma, low, high);
    let step = (end - start) / 4.0;
    var y = start + step * 0.5;
    var value = 0.0;
    for (var i = 0; i < 4; i++) {
        value += shadow_x(q.x, q.y - y, sigma, corner, half) * gaussian(y, sigma) * step;
        y += step;
    }
    return value;
}

@fragment
fn fs_shadow(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let p = project(frame.to_flat[0], frame.to_flat[1], frame.to_flat[2], frag.xy - frame.origin);
    let half = frame.rect.zw * 0.5;
    let centre = frame.rect.xy + half + vec2<f32>(0.0, frame.offset_y);
    let a = frame.opacity * clamp(rounded_box_shadow(centre, half, p, max(frame.sigma, 0.5), frame.radius), 0.0, 1.0);
    // Black, premultiplied.
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

@fragment
fn fs_video(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let p = frag.xy - frame.origin;
    let first = project(frame.opening[0], frame.opening[1], frame.opening[2], p);
    let last = project(frame.closing[0], frame.closing[1], frame.closing[2], p);
    let half = frame.rect.zw * 0.5;
    // Lengths of the video as laid out, per pixel of the screen.
    let middle = mix(first, last, 0.5) * frame.rect.zw;
    let pixel = max(max(length(dpdx(middle)), length(dpdy(middle))), 1e-4);
    let count = i32(frame.samples);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < count; i++) {
        let uv = mix(first, last, (f32(i) + 0.5) / f32(count));
        let d = sd_rounded_box(uv * frame.rect.zw - half, half, frame.radius) / pixel;
        let coverage = clamp(0.5 - d, 0.0, 1.0);
        // The view decodes sRGB: the sample is linear light.
        let color = textureSampleLevel(image, image_sampler, uv, 0.0).rgb;
        sum += vec4<f32>(color * coverage, coverage);
    }
    return sum / f32(count);
}
