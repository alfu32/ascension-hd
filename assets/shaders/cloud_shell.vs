#version 330
// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// The cloud shell (HD-3b): a unit sphere placed round a body by the model matrix (its centre,
// its axes and the shell's radius). The sphere's own points are directions in the body's frame,
// where the weather map lies.
in vec3 vertexPosition;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matView;
out vec3 bodyDir;
out vec3 worldPos;
out vec3 eyePos;
void main() {
    bodyDir = vertexPosition;
    worldPos = (matModel * vec4(vertexPosition, 1.0)).xyz;
    eyePos = -transpose(mat3(matView)) * matView[3].xyz;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
