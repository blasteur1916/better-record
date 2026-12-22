
// A premultiplied image (the cursor) on the canvas.

@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct Sprite {
    rect: vec4<f32>,
    canvas: vec2<f32>,
    opacity: f32,
    // Images averaged while the shutter is open.
    samples: f32,
    // Top-left of the canvas in the render target (framebuffer pixels).
    origin: vec2<f32>,
    // How far the image moves while the shutter is open.
    motion: vec2<f32>,
}

@group(0) @binding(0) var<uniform> sprite: Sprite;

@vertex
fn vs_sprite(@builtin(vertex_index) i: u32) -> QuadOut {
    var rect = sprite.rect;
    if sprite.samples > 1.0 {
        let reach = abs(sprite.motion) * 0.5;
        rect = vec4<f32>(rect.xy - reach, rect.zw + reach * 2.0);
    }
    return QuadOut(to_clip(quad_corner(i, rect), sprite.canvas));
}

@fragment
fn fs_sprite(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let p = frag.xy - sprite.origin - sprite.rect.xy;
    // Premultiplied linear texels: filtering cannot darken the edges.
    if sprite.samples <= 1.0 {
        return textureSampleLevel(image, image_sampler, p / sprite.rect.zw, 0.0) * sprite.opacity;
    }
    let count = i32(sprite.samples);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < count; i++) {
        let shift = sprite.motion * ((f32(i) + 0.5) / f32(count) - 0.5);
        let uv = (p - shift) / sprite.rect.zw;
        if all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) {
            sum += textureSampleLevel(image, image_sampler, uv, 0.0);
        }
    }
    return sum / f32(count) * sprite.opacity;
}
