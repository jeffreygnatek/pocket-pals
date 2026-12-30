struct Pose {
    bones: array<mat4x4<f32>, 6>,
}
@group(0) @binding(0) var<uniform> pose: Pose;
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) rgb: vec3<f32>,
}
@vertex fn vertex(@location(0) p: vec3<f32>, @location(1) color: vec3<f32>, @location(2) part: u32) -> Out {
    let v = pose.bones[part] * vec4(p, 1.);
    var o: Out;
    o.clip = vec4(v.xy, 0.5 - 0.5 * v.z, 1.);
    o.rgb = color;
    return o;
}
@fragment fn fragment(o: Out) -> @location(0) vec4<f32> {
    return vec4(o.rgb, 1.);
}
