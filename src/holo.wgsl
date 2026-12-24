struct Varying {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) style: vec2f,
    @location(2) mark: f32,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(1) @binding(0) var<uniform> tuning: vec4f;

@vertex fn vertex(@location(0) clip: vec4f, @location(1) uv: vec2f,
                  @location(2) style: vec2f, @location(3) mark: f32) -> Varying {
    return Varying(clip, uv, style, mark);
}

fn hud(uv: vec2f, art: vec4f, style: vec2f) -> vec4f {
    let p = (uv - 0.5) * vec2f(1.77778, 1.0);
    var base = vec4f(0.0);
    if style.x > -1.5 {
        let light = exp(-3.7 * dot(p, p));
        let grid = abs(fract(p * 16.0 + 0.5) - 0.5);
        let dots = 1.0 - smoothstep(0.008, 0.029, length(grid));
        let surface = vec3f(0.018,0.036,0.068) + vec3f(0.018,0.117,0.148) * light;
        base = vec4f(surface + dots * vec3f(0.068,0.112,0.124), 1.0);
        return base;
    }
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) { return base; }
    return art + base * (1.0 - art.a);
}

@fragment fn fragment(input: Varying) -> @location(0) vec4f {
    let uv = input.uv;
    // Fit the whole source inside the curved panel, including portrait windows.
    let size = vec2f(textureDimensions(image));
    let ratio = (size.x / size.y) / (1200.0 / 820.0);
    let fit = max(vec2f(1.0 / ratio, ratio), vec2f(1.0));
    let sample_uv = select((uv - 0.5) * fit + 0.5, uv, input.style.x < 0.0);
    let texel = textureSample(image, filtering, sample_uv);
    let dx = dpdx(sample_uv);
    let dy = dpdy(sample_uv);
    let q = abs(uv - 0.5) * vec2f(1200.0, 820.0) - vec2f(572.0,382.0);
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - 28.0;
    let aa = max(0.75, fwidth(d));
    if input.style.x < 0.0 { return hud(uv, texel, input.style); }
    let focus = input.style.x;
    let hover = input.style.y;
    let chosen = input.mark > 0.5;
    let left = input.mark < 1.5;
    let side_color = select(vec3f(1.0, 0.73, 0.38),vec3f(0.38,1.0,0.81),left);
    let edge_width = select(3.0, 11.0, chosen);
    let edge = smoothstep(-edge_width - aa, -edge_width + aa, d);
    let accent = select(mix(vec3f(0.29,0.44,0.55),vec3f(0.38,0.98,0.91),max(focus, hover)),side_color,chosen);
    let glow = exp(min(d, 0.0) * 0.045) * (focus * 0.115 + hover * 0.16) * tuning.w;
    let inside = all(sample_uv >= vec2f(0.0)) && all(sample_uv <= vec2f(1.0));
    var content = select(vec3f(0.027,0.052,0.082),texel.rgb,inside);
    var opacity = tuning.x;
    if inside && (tuning.y > 0.0 || tuning.z > 0.0) {
        // Estimate detail at the projected pixel scale, including the side panels.
        let delta = max(abs(dx) + abs(dy), 1.0 / size);
        let u = vec2f(delta.x, 0.0);
        let v = vec2f(0.0, delta.y);
        let avg = 0.25 * (
            textureSampleGrad(image, filtering, sample_uv + u, dx, dy).rgb +
            textureSampleGrad(image, filtering, sample_uv - u, dx, dy).rgb +
            textureSampleGrad(image, filtering, sample_uv + v, dx, dy).rgb +
            textureSampleGrad(image, filtering, sample_uv - v, dx, dy).rgb);
        let detail = content - avg;
        let luma = dot(content, vec3f(0.2126, 0.7152, 0.0722));
        let flat = 1.0 - smoothstep(0.015, 0.10, length(detail));
        let extreme = smoothstep(0.30, 0.47, abs(luma - 0.5));
        opacity = max(0.15, opacity * (1.0 - 0.48 * tuning.z * flat * extreme));
        content = saturate(content + tuning.y * clamp(1.65 * detail, vec3f(-0.18), vec3f(0.18)));
    }
    opacity = mix(opacity, max(opacity, 0.85), edge);
    var color = mix(content * (0.85 + focus * 0.15) + accent * glow, accent, edge);
    // Split icon in the selected corner, with the assigned side filled in.
    let badge = vec2f(1200.0, 820.0) * uv - vec2f(select(1110.0,90.0,left), 75.0);
    if chosen && all(abs(badge) < vec2f(66.0,49.0)) {
        opacity = 1.0;
        color = vec3f(0.025,0.055,0.09);
        if all(abs(badge) < vec2f(51.0,34.0)) && abs(badge.x) > 3.0 {
            color = select(side_color * 0.25,side_color,(badge.x < 0.0)==left);
        }
    }
    let alpha = (1.0 - smoothstep(-aa, 0.0, d)) * opacity;
    // Glow can exceed 1.0. Clamp before premultiplication for DirectComposition.
    return vec4f(saturate(color) * alpha, alpha);
}
