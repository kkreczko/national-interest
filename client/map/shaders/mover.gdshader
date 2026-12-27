shader_type spatial;
render_mode skip_vertex_transform, cull_back, diffuse_lambert_wrap, specular_disabled;
#include "common.gdshaderinc"

uniform sampler2D tracks : filter_nearest, repeat_disable;
uniform float reach = 60.0;
uniform float broad = 1.0;
uniform float size = 0.05;
uniform float swell = 0.0;
uniform float lane = 0.02;
uniform float speed = 0.1;
uniform float floating = 0.0;

varying vec3 paint;
varying float glow;

vec2 track(int i) {
	return texelFetch(tracks, ivec2(i % 512, i / 512), 0).rg;
}

void vertex() {
	int start = int(MODEL_MATRIX[3].x + 0.5);
	int count = int(MODEL_MATRIX[3].z + 0.5);
	float total = INSTANCE_CUSTOM.x;
	float phase = INSTANCE_CUSTOM.y;
	float way = INSTANCE_CUSTOM.z;
	float lag = INSTANCE_CUSTOM.w;
	vec2 first = track(start);
	float grow = 1.0;
	float dist = length((vec3(nearest(first.x), 0.0, first.y) - eye) / vec3(broad, 1.0, 1.0));
	vec3 world = vec3(0.0);
	float k = 0.0;
	if (dist < reach + total) {
		float s = fract(phase + TIME * speed / total) * (total + 0.001);
		s = clamp(s - lag, 0.0, total - 0.001);
		s = way > 0.0 ? s : total - s;
		float f = s / total * float(count - 1);
		int i = int(clamp(floor(f), 0.0, float(count - 2)));
		vec2 a = track(start + i);
		vec2 b = track(start + i + 1);
		vec2 before = i > 0 ? track(start + i - 1) : a * 2.0 - b;
		vec2 after = i < count - 2 ? track(start + i + 2) : b * 2.0 - a;
		float t = f - float(i);
		vec2 at = 0.5 * (2.0 * a + (b - before) * t + (2.0 * before - 5.0 * a + 4.0 * b - after) * t * t + (3.0 * a - before - 3.0 * b + after) * t * t * t);
		vec2 d = normalize(mix(a - before, b - a, 0.5 + min(t, 0.5)) * (1.0 - max(t - 0.5, 0.0)) + (after - b) * max(t - 0.5, 0.0) + 1e-6) * way;
		vec2 side = vec2(-d.y, d.x);
		at += side * lane;
		at.x = nearest(at.x);
		float y = floating > 0.5 ? 0.0 : relief(elevation(at, 0.35));
		vec3 root = vec3(at.x, y, at.y);
		dist = length((root - eye) / vec3(broad, 1.0, 1.0));
		k = size * (1.0 + swell * dist) * (1.0 - smoothstep(reach * 0.72, reach, dist));
		k *= smoothstep(0.0, 0.03, s / total) * (1.0 - smoothstep(0.97, 1.0, s / total));
		vec3 v = VERTEX * k;
		float bob = floating * sin(TIME * 1.1 + phase * 20.0) * 0.05;
		v.y += bob * v.z;
		world = root + vec3(d.x, 0.0, d.y) * v.z + vec3(side.x, 0.0, side.y) * v.x + vec3(0.0, v.y + (floating > 0.5 ? 0.0 : 0.012 * k / size), 0.0);
		vec3 n = vec3(d.x, 0.0, d.y) * NORMAL.z + vec3(side.x, 0.0, side.y) * NORMAL.x + vec3(0.0, NORMAL.y, 0.0);
		NORMAL = normalize(mat3(VIEW_MATRIX) * n);
	}
	VERTEX = k < 0.002 ? vec3(0.0, 0.0, 10.0) : (VIEW_MATRIX * vec4(world, 1.0)).xyz;
	paint = lin(COLOR.rgb) * (0.75 + 0.25 * smoothstep(0.0, 0.3, world.y / max(k, 0.001)));
}

void fragment() {
	ALBEDO = paint;
	ROUGHNESS = 1.0;
}
