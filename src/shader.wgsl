struct VsData {
    @builtin(position) frag_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

const verts = array<vec2<f32>, 3>(
    vec2<f32>(-1.0, -1.0),
    vec2<f32>(3.0, -1.0),
    vec2<f32>(-1.0, 3.0),
);

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsData {
    // Would like to do `let pos = verts[vi]`, but can't
    var pos: vec2<f32>;
    if vi == 0u {
        pos = verts[0u];
    } else if vi == 1u {
        pos = verts[1u];
    } else if vi == 2u {
        pos = verts[2u];
    }

    let frag_pos = vec4(pos, 0.0, 1.0);
    let uv = frag_pos.xy;

    return VsData(frag_pos, uv);
}

// Fragment shader adapted from https://www.shadertoy.com/view/WtGXDD

const MAX_STEPS = 1000u;
const MAX_DIST = 100.0;
const SURF_DIST = 0.001;
const TAU = 6.283185;
const PI = 3.141592;

struct Uniforms {
    time_and_dt: vec2<f32>,
    screen_size: vec2<f32>,
    mouse_pos: vec2<f32>,
    mouse_delta: vec2<f32>,
    scroll_delta: vec2<f32>,
    rot: vec2<f32>,
}

@binding(0)
@group(0)
var<uniform> uniforms: Uniforms;

struct Data {
    d: f32,
    col: vec3<f32>,
}

fn map(x: f32, min_src: f32, max_src: f32, min_dst: f32, max_dst: f32) -> f32 {
    return min_dst + (x - min_src) * (max_dst - min_dst) / (max_src - min_src);
}

fn mod_f(n: f32, d: f32) -> f32 {
    return n - floor(n / d) * d;
}

fn repeat(x: f32, size: f32) -> f32 {
    let half = size * 0.5;
    return mod_f(x + half, size) - half;
}

fn sd_box(p: vec3<f32>, s: vec3<f32>) -> f32 {
    let q = abs(p) - s;
    return length(max(q, vec3(0.0))) + min(max(q.x, max(q.y, q.z)), 0.);
}

fn sd_cone(p: vec3<f32>, c: vec2<f32>, h: f32) -> f32 {
    let q = length(p.xz);
    return max(dot(c.xy, vec2(q, p.y)), -h - p.y);
}

fn sd_cylinder(p: vec3<f32>, h: f32, r: f32) -> f32 {
    let d = abs(vec2(length(p.xz), p.y)) - vec2(r, h);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2(0.0)));
}

fn sd_plane(p: vec3<f32>, n: vec3<f32>, h: f32) -> f32 {
    return dot(p, n) + h;
}

fn sd_tree(x: vec3<f32>) -> Data {
    var p = x;
    var d = sd_plane(p, vec3(0.0, 1.0, 0.0), 0.0);
    var data = Data(d, vec3(0.8, 0.8, 0.9));

    p.x = repeat(p.x, 5.0);
    p.z = repeat(p.z, 5.0);

    d = sd_cylinder(p, 0.4, 0.2);
    if d < abs(data.d) {
        data.d = d;
        data.col = vec3(0.2, 0.1, 0.0);
    }

    p = p - vec3(0.0, 2.4, 0.0);
    d = sd_cone(p, vec2(sqrt(3.0) * 0.5, 0.5), 2.0);
    p = p - vec3(0.0, 0.4, 0.0);
    d = min(d, sd_cone(p, vec2(sqrt(3.0) * 0.5, 0.5), 1.5));
    p = p - vec3(0.0, 0.4, 0.0);
    d = min(d, sd_cone(p, vec2(sqrt(3.0) * 0.5, 0.5), 1.0));

    if d < abs(data.d) {
        data.d = d;
        data.col = vec3(0.0, 0.1, 0.01);
    }

    return data;
}


fn dist_func(p: vec3<f32>) -> Data {
    // let d = sd_box(p, vec3(1.0));

    let d = sd_tree(p);
    return d;
}

fn ray_march(ro: vec3<f32>, rd: vec3<f32>) -> Data {
    var dout = 0.0;
    var col = vec3(0.0);

    for (var i = 0u; i < MAX_STEPS; i = i + 1u) {
        let p = ro + rd * dout;
        let data = dist_func(p);
        dout += data.d;
        col = data.col;

        if dout > MAX_DIST || abs(data.d) < SURF_DIST {
            break;
        }
    }

    return Data(dout, col);
}

fn get_normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2(0.001, 0.0);
    let n = dist_func(p).d - vec3(
        dist_func(p - e.xyy).d,
        dist_func(p - e.yxy).d,
        dist_func(p - e.yyx).d,
    );
    return normalize(n);
}

fn get_ray_dir(uv: vec2<f32>, p: vec3<f32>, l: vec3<f32>, z: f32) -> vec3<f32> {
    let f = normalize(l - p);
    let r = normalize(cross(vec3(0.0, 1.0, 0.0), f));
    let u = cross(f, r);
    let c = f * z;
    let i = c + uv.x * r + uv.y * u;
    return normalize(i);
}

fn diffuse(n: vec3<f32>, dir: vec3<f32>) -> f32 {
    return clamp(dot(n, dir), 0.0, 1.0);
}

@fragment
fn fs_main(in: VsData) -> @location(0) vec4<f32> {
    // TODO: adjust uv for resolution

    let a = uniforms.time_and_dt.x * PI / 16.0;
    let sc = vec2(cos(a), sin(a)) * 3.5;
    let ro = vec3(sc.x, 1.5, sc.y);
    let eye = vec3(0.0, 1.0, 0.0);

    let rd = get_ray_dir(in.uv, ro, eye, 1.0);

    let sky_color = vec3(0.0, 0.0, 0.05);
    let moon_dir = normalize(vec3(1.0, 1.0, 3.0));
    let moon_contribution = clamp(map(
        dot(rd, moon_dir),
        0.99, 1.0,
        0.0, 1.0,
    ), 0.0, 1.0);


    var col = sky_color + vec3(moon_contribution);

    let data = ray_march(ro, rd);
    let d = data.d;
    let mcol = data.col;

    if d < MAX_DIST {
        let p = ro + rd * d;
        let n = get_normal(p);
        let r = reflect(rd, n);

        var moon_diffuse = diffuse(n, moon_dir);
        let shadow_d = ray_march(p + n * (SURF_DIST * 2.0), moon_dir).d;
        if (shadow_d < MAX_DIST) {
            moon_diffuse *= .1;
        }

        let ambient = max(n.y, 0.0) * sky_color;

        col = mcol * moon_diffuse + ambient;

        // Fog
        let dworld = d / MAX_DIST;
        let density = 5.0;
        let fog = clamp(1.0 - exp(-density * dworld), 0.0, 1.0);
        col = mix(col, sky_color, fog);

        // col = vec3(moon_diffuse);
    }

    // Gamma correction (May not be needed/accurate as surface should be SRGB)
    // col = pow(col, vec3(0.4545));

    return vec4(col, 1.0);
}

//========================
// UTILS
//========================

// fn noise31()