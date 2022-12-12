struct VsData {
    @builtin(position) frag_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

let verts = array<vec2<f32>, 3>(
    vec2<f32>(-1.0, -1.0),
    vec2<f32>(3.0, -1.0),
    vec2<f32>(-1.0, 3.0),
);

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsData {
    // Would like to do `let pos = verts[vi]`, but can't
    var pos: vec2<f32>;
    if vi == 0u {pos = verts[0u]; }
    else if vi == 1u {pos = verts[1u]; }
    else if vi == 2u {pos = verts[2u]; }

    let frag_pos = vec4(pos, 0.0, 1.0);
    let uv = frag_pos.xy;

    return VsData(frag_pos, uv);
}

// Fragment shader adapted from https://www.shadertoy.com/view/WtGXDD

let MAX_STEPS = 100u;
let MAX_DIST = 100.0;
let SURF_DIST = 0.001;
let TAU = 6.283185;
let PI = 3.141592;

fn sd_box(p: vec3<f32>, s: vec3<f32>) -> f32 {
    let p = abs(p)-s;
	return length(max(p, vec3(0.0))) + min(max(p.x, max(p.y, p.z)), 0.);
}

fn dist_func(p: vec3<f32>) -> f32 {
    let d = sd_box(p, vec3(1.0));
    return d;
}

fn ray_march(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    var dout = 0.0;

    for (var i=0u; i < MAX_STEPS; i = i + 1u) {
        let p = ro + rd * dout;
        let ds = dist_func(p);
        dout += ds;

        if dout > MAX_DIST || abs(ds) < SURF_DIST {
            break;
        }
    }
    
    return dout;
}

fn get_normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2(0.001, 0.0);
    let n = dist_func(p) - vec3(
        dist_func(p - e.xyy),
        dist_func(p - e.yxy),
        dist_func(p - e.yyx),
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

@fragment
fn fs_main(in: VsData) -> @location(0) vec4<f32> {
    // TODO: adjust uv for resolution

    let ro = vec3(0.0, 3.0, -3.0);
    // TODO: add rotation and camera

    let rd = get_ray_dir(in.uv, ro, vec3(0.0, 0.0, 0.0), 1.0);
    var col = vec3(0.0);

    let d = ray_march(ro, rd);
    if d < MAX_DIST {
        let p = ro + rd * d;
        let n = get_normal(p);
        let r = reflect(rd, n);

        let diffuse = dot(n, normalize(vec3(1.0, 2.0, 3.0))) * 0.5 + 0.5;
        col = vec3(diffuse);
    }

    // Gamma correction
    col = pow(col, vec3(0.4545));

    return vec4(col, 1.0);
}

