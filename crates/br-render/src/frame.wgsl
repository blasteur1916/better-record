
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
}

@group(0) @binding(0) var<uniform> frame: FrameParams;

@vertex
fn vs_shadow(@builtin(vertex_index) i: u32) -> QuadOut {
    let grow = 3.0 * frame.sigma;
    let rect = vec4<f32>(frame.rect.xy + vec2<f32>(-grow, frame.offset_y - grow), frame.rect.zw + vec2<f32>(2.0 * grow));
    return QuadOut(to_clip(quad_corner(i, rect), frame.canvas));
}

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
    let p = frag.xy - frame.origin;
    let half = frame.rect.zw * 0.5;
    let centre = frame.rect.xy + half + vec2<f32>(0.0, frame.offset_y);
    let a = frame.opacity * clamp(rounded_box_shadow(centre, half, p, max(frame.sigma, 0.5), frame.radius), 0.0, 1.0);
    // Black, premultiplied.
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

@vertex
fn vs_video(@builtin(vertex_index) i: u32) -> QuadOut {
    return QuadOut(to_clip(quad_corner(i, frame.rect), frame.canvas));
}

@fragment
fn fs_video(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let p = frag.xy - frame.origin;
    let half = frame.rect.zw * 0.5;
    let d = sd_rounded_box(p - frame.rect.xy - half, half, frame.radius);
    let coverage = clamp(0.5 - d, 0.0, 1.0);
    let uv = (p - frame.rect.xy) / frame.rect.zw;
    // The view decodes sRGB: the sample is linear light.
    let color = textureSampleLevel(image, image_sampler, uv, 0.0).rgb;
    return vec4<f32>(color * coverage, coverage);
}
