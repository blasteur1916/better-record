
// A premultiplied image (the cursor) on the canvas.

@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct Sprite {
    rect: vec4<f32>,
    canvas: vec2<f32>,
    opacity: f32,
    _pad: f32,
    // Top-left of the canvas in the render target (framebuffer pixels).
    origin: vec2<f32>,
}

@group(0) @binding(0) var<uniform> sprite: Sprite;

@vertex
fn vs_sprite(@builtin(vertex_index) i: u32) -> QuadOut {
    return QuadOut(to_clip(quad_corner(i, sprite.rect), sprite.canvas));
}

@fragment
fn fs_sprite(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (frag.xy - sprite.origin - sprite.rect.xy) / sprite.rect.zw;
    // Premultiplied linear texels: filtering cannot darken the edges.
    return textureSampleLevel(image, image_sampler, uv, 0.0) * sprite.opacity;
}
