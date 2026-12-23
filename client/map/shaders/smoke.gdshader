shader_type spatial;
render_mode unshaded, skip_vertex_transform, cull_disabled, depth_draw_never;
#include "common.gdshaderinc"

uniform sampler2D noise_tex : filter_linear_mipmap, repeat_enable;
uniform float reach = 90.0;

varying vec2 puff;
varying float alpha;
varying vec3 tint;
varying float seed;

void vertex() {
	vec2 place = vec2(nearest(MODEL_MATRIX[3].x), MODEL_MATRIX[3].z);
	float size = MODEL_MATRIX[0].x;
	float top = MODEL_MATRIX[3].y;
	seed = INSTANCE_CUSTOM.x;
	float dark = INSTANCE_CUSTOM.y;
	float life = fract(TIME * 0.09 + seed * 7.13);
	vec3 root = vec3(place.x, relief(elevation(place, 0.35)) + top, place.y);
	float dist = distance(root, eye);
	float k = 1.0 - smoothstep(reach * 0.7, reach, dist);
	float grow = mix(0.35, 1.8, life) * size * k;
	root += vec3(0.55, 1.5, 0.18) * life * size * 3.2 + vec3(sin(seed * 40.0 + TIME * 0.4), 0.0, cos(seed * 31.0)) * size * 0.25 * life;
	vec4 view = VIEW_MATRIX * vec4(root, 1.0);
	view.xy += VERTEX.xy * grow;
	VERTEX = k < 0.01 ? vec3(0.0, 0.0, 10.0) : view.xyz;
	puff = VERTEX.xy * 0.0 + UV;
	alpha = smoothstep(0.0, 0.12, life) * (1.0 - smoothstep(0.35, 1.0, life)) * k * INSTANCE_CUSTOM.z;
	tint = mix(vec3(0.82, 0.83, 0.81), vec3(0.07, 0.065, 0.065), dark);
	tint = mix(tint, vec3(0.75, 0.2, 0.05), dark * (1.0 - smoothstep(0.0, 0.2, life)));
}

void fragment() {
	vec2 u = puff * 2.0 - 1.0;
	float n = texture(noise_tex, puff * 0.35 + seed + vec2(0.0, TIME * 0.02)).b;
	float a = smoothstep(1.0, 0.25, length(u) + (n - 0.5) * 1.1);
	ALBEDO = tint * (0.85 + 0.3 * n);
	ALPHA = a * alpha * 0.7;
}
