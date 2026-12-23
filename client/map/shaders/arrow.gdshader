shader_type spatial;
render_mode unshaded, skip_vertex_transform, cull_disabled, depth_draw_never, depth_test_disabled;
#include "common.gdshaderinc"

uniform vec3 alarm : source_color;
uniform vec3 ink : source_color;
uniform vec3 paper : source_color;
uniform float pixel = 1.0;

varying float at_line;

void vertex() {
	vec2 at = vec2(VERTEX.x + nearest(CUSTOM0.x) - CUSTOM0.x, VERTEX.z);
	vec3 world = vec3(at.x, relief(elevation(at, 1.0)) + CUSTOM0.z * 0.2, at.y);
	at_line = CUSTOM0.y;
	VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
}

void fragment() {
	float rim = min(UV.y, 1.0 - UV.y);
	float w = fwidth(UV.y);
	float line = 1.0 - smoothstep(w * 1.2, w * 2.4, rim);
	float flow = smoothstep(0.55, 0.9, fract(UV.x * 5.0 - TIME * 0.55 + abs(UV.y - 0.5) * 0.7));
	vec3 c = mix(alarm, mix(alarm, paper, 0.45), flow * 0.5);
	ALBEDO = mix(c, ink, line * 0.85);
	ALPHA = smoothstep(0.0, 0.25, at_line) * 0.9;
}
