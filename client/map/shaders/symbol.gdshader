shader_type spatial;
render_mode unshaded, skip_vertex_transform, cull_disabled, depth_draw_never, depth_test_disabled;
#include "common.gdshaderinc"

uniform sampler2D art : filter_linear_mipmap_anisotropic, repeat_disable;
uniform vec3 ink : source_color;
uniform vec3 paper : source_color;
uniform vec3 moss : source_color;
uniform vec3 sea : source_color;
uniform float beauty = 1.0;

varying flat float cell;
varying float show;

void vertex() {
	cell = INSTANCE_CUSTOM.x;
	float level = INSTANCE_CUSTOM.y;
	float size = INSTANCE_CUSTOM.z;
	vec2 at = vec2(nearest(INSTANCE_CUSTOM.w), MODEL_MATRIX[3].z);
	float second = smoothstep(2300.0, 3100.0, span);
	show = drawn * (level < 0.5 ? second : level < 1.5 ? (1.0 - second) : 1.0);
	float big = cell > 31.5 ? 1.0 : 0.0;
	at += vec2(VERTEX.x, VERTEX.z - mix(0.34, 0.0, big)) * size;
	vec3 world = vec3(at.x, relief(elevation(at, 8.0)), at.y);
	VERTEX = show < 0.01 ? vec3(0.0, 0.0, 10.0) : (VIEW_MATRIX * vec4(world, 1.0)).xyz;
	vec2 slot = big > 0.5 ? vec2(mod(cell - 32.0, 4.0), 2.0 + floor((cell - 32.0) / 4.0)) * 0.25 : vec2(mod(cell, 8.0), floor(cell / 8.0)) * 0.125;
	UV = slot + clamp(UV, vec2(0.004), vec2(0.996)) * mix(0.125, 0.25, big);
}

void fragment() {
	vec3 t = texture(art, UV).rgb;
	vec3 body = paper;
	vec3 wash = paper * vec3(0.62, 0.55, 0.48);
	float solid = 0.62;
	if (cell > 31.5) {
		body = paper * 1.02;
		wash = mix(paper, sea, 0.75) * 0.85;
		solid = 0.95;
	} else if (cell > 27.5) {
		t.r *= 0.5;
	} else if (cell > 15.5) {
		body = mix(paper, moss * 1.6, 0.6);
		wash = moss * 0.85;
		solid = 0.78;
	} else if (cell > 11.5) {
		t.r *= 0.6;
	}
	vec3 c = mix(body, wash, t.b * 0.75);
	float a = max(t.r, t.g * solid);
	ALBEDO = mix(c, ink, t.r / max(a, 0.001) * step(0.001, t.r));
	ALPHA = a * show * 0.95;
}
