// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// The weather map's lookups (HD-3b), shared by the cloud shell and the game's programs as the
// weather edits them. The HD program puts `HD_CLOUD_EDGE` and `HD_CLOUD_BODY` before this text
// (`cloudmap::EDGE` and `cloudmap::BODY`).

// The map coordinates of the unit direction `d` of the planet's frame, the layer turned by
// `turn` (cosine, sine) about the axis: the same functions as `cloudmap::turned` and
// `cloudmap::uv`.
vec2 hdCloudUv(vec3 d, vec2 turn) {
    vec3 r = vec3(turn.x * d.x + turn.y * d.z, d.y, -turn.y * d.x + turn.x * d.z);
    return vec2(atan(r.z, r.x) * 0.15915494 + 0.5, acos(clamp(r.y, -1.0, 1.0)) * 0.31830989);
}

// The density of cloud for a map value `v`, the threshold moved by `shift`
// (`cloudmap::density`).
float hdCloudDensity(float v, float shift) {
    return smoothstep(0.5 + shift - HD_CLOUD_EDGE, 0.5 + shift + HD_CLOUD_BODY, v);
}
