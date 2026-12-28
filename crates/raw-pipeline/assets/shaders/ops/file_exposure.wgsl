fn file_exposure_apply(c: vec3<f32>, p: vec4<f32>) -> vec3<f32> {
    let source_peak = max(c.r, max(c.g, c.b)) * p.y;
    return c * mix(1.0, p.x, smoothstep(p.z, p.w, source_peak));
}
