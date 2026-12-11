// Dice tray shader: felt, contact shadows, dice bodies and printed numbers.

struct Uniforms {
    view_proj: mat4x4<f32>,
    dice_color: vec4<f32>,
    ink_color: vec4<f32>,
    tray_color: vec4<f32>,
    // xyz: direction towards the light.
    light_dir: vec4<f32>,
    // x, y: viewport size in pixels; z: corner radius in pixels.
    viewport: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // Brightness multiplier (dimmed dice) or shadow strength.
    @location(3) tint: f32,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) tint: f32,
};

@vertex
fn vs_world(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = u.view_proj * vec4<f32>(v.position, 1.0);
    out.normal = v.normal;
    out.uv = v.uv;
    out.tint = v.tint;
    return out;
}

// Felt: positions are already in clip space, uv spans the tray 0..1.
@vertex
fn vs_screen(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = vec4<f32>(v.position.xy, 0.999, 1.0);
    out.normal = v.normal;
    out.uv = v.uv;
    out.tint = v.tint;
    return out;
}

fn rounded_rect_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

@fragment
fn fs_felt(in: VertexOut) -> @location(0) vec4<f32> {
    let size = u.viewport.xy;
    let px = in.uv * size;
    let aspect = vec2<f32>(size.x / size.y, 1.0);
    let d = length((in.uv - vec2<f32>(0.5, 0.45)) * aspect);
    let light = mix(1.18, 0.62, smoothstep(0.05, 0.95, d));
    let grain = 0.965 + 0.07 * hash(floor(px));
    let sdf = rounded_rect_sdf(px - size * 0.5, size * 0.5, u.viewport.z);
    let inner_shadow = mix(0.55, 1.0, smoothstep(0.0, 28.0, -sdf));
    let alpha = clamp(0.5 - sdf, 0.0, 1.0);
    let rgb = u.tray_color.rgb * light * grain * inner_shadow;
    return vec4<f32>(rgb, alpha);
}

@fragment
fn fs_shadow(in: VertexOut) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    let a = (1.0 - smoothstep(0.15, 1.0, r)) * in.tint * 0.5;
    return vec4<f32>(0.0, 0.0, 0.0, a);
}

fn shade(normal: vec3<f32>) -> vec2<f32> {
    let n = normalize(normal);
    let l = normalize(u.light_dir.xyz);
    let diffuse = max(dot(n, l), 0.0);
    let h = normalize(l + vec3<f32>(0.0, 0.0, 1.0));
    let specular = pow(max(dot(n, h), 0.0), 48.0);
    return vec2<f32>(0.42 + 0.68 * diffuse, specular);
}

@fragment
fn fs_body(in: VertexOut) -> @location(0) vec4<f32> {
    let s = shade(in.normal);
    let rgb = u.dice_color.rgb * s.x + vec3<f32>(0.28 * s.y);
    return vec4<f32>(rgb * in.tint, 1.0);
}

@fragment
fn fs_label(in: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(atlas, atlas_sampler, in.uv).r;
    let s = shade(in.normal);
    let rgb = u.ink_color.rgb * (0.75 + 0.25 * s.x);
    return vec4<f32>(rgb * in.tint, coverage);
}
