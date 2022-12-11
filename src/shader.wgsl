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
    let uv = frag_pos.xy * 0.5 + 0.5;

    return VsData(frag_pos, uv);
}

@fragment
fn fs_main(in: VsData) -> @location(0) vec4<f32> {
    return vec4(in.uv, 0.0, 1.0);
}

