// Everything on the screen is triangles with a picture on them; plain colours use a white one.
struct Screen {
    // width, height, and whether everything comes out in the opposite colours
    size: vec4f,
    // how corners are scaled and then moved
    place: vec4f,
}
@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var how: sampler;

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) size: vec3f,
    @location(2) @interpolate(flat) color: vec4f,
}

@vertex
fn corner(@location(0) at: vec2f, @location(1) uv: vec2f, @location(2) size: vec3f, @location(3) color: vec4f) -> Corner {
    let p = at * screen.place.xy + screen.place.zw;
    return Corner(vec4f(p.x / screen.size.x * 2.0 - 1.0, 1.0 - p.y / screen.size.y * 2.0, 0.0, 1.0), uv, size, color);
}

@fragment
fn pixel(c: Corner) -> @location(0) vec4f {
    var color = textureSampleLevel(picture, how, c.uv, c.size.z) * c.color;
    if (c.size.x > 0.0) {
        // the frame's edge, as much of the pixel as it covers
        let inside = clamp(min(c.uv, 1.0 - c.uv) * c.size.xy + 0.5, vec2f(0.0), vec2f(1.0));
        color *= inside.x * inside.y;
    }
    if (screen.size.z > 0.0) {
        color = vec4f(color.a - color.rgb, color.a);
    }
    return color;
}
