shader_type spatial;
render_mode unshaded, skip_vertex_transform, cull_disabled, depth_draw_never, depth_test_disabled;
#include "common.gdshaderinc"

uniform sampler2D glyphs : filter_linear_mipmap, repeat_disable;
uniform float pixel = 1.0;
uniform float hush = 1.0;
uniform vec3 ink : source_color;
uniform vec3 paper : source_color;
uniform vec3 deep : source_color;
uniform bool plain = false;
uniform float map_halo = 0.0;
uniform float map_most = 0.0;
uniform float map_regions = 0.0;
uniform vec4 window = vec4(0.0);
uniform vec2 wings = vec2(0.0);

varying flat float kind;
varying float show;
varying flat float turned;

void vertex() {
	vec2 anchor = CUSTOM0.xy;
	float size = CUSTOM0.z;
	turned = step(9.5, CUSTOM0.w);
	kind = CUSTOM0.w - 10.0 * turned;
	float shift = nearest(anchor.x) - anchor.x;
	vec2 at = VERTEX.xz + vec2(shift, 0.0);
	float dist = distance(vec3(anchor.x + shift, 0.0, anchor.y), eye);
	float em = size / (pixel * dist / max(distance(vec3(focus.x, 0.0, focus.y), eye), 0.01));
	float cap = map_most > 0.0 && kind < 2.5 ? min(1.0, map_most * (kind < 0.5 ? 1.0 : 0.62) / em) : 1.0;
	em *= cap;
	at = anchor + vec2(shift, 0.0) + (VERTEX.xz - anchor) * cap;
	float roomy = VIEWPORT_SIZE.y / 900.0 * mix(1.0, 2.0, drawn);
	if (kind < 0.5) {
		show = smoothstep(7.5, 12.0, em) * (1.0 - smoothstep(82.0, 104.0, em / roomy)) * 0.86;
	} else if (kind < 2.5) {
		float above = em / size * (kind - 1.0) * 1000.0;
		show = smoothstep(98.0, 122.0, above / roomy) * smoothstep(12.0, 16.0, em) * (1.0 - smoothstep(48.0, 90.0, em)) * 0.62 * hush;
		if (map_regions > 0.0) {
			show = smoothstep(8.0, 11.0, em) * (1.0 - smoothstep(map_regions * 0.88, map_regions, span)) * 0.5;
		}
	} else {
		show = smoothstep(9.0, 13.0, em) * (1.0 - smoothstep(70.0, 130.0, em)) * 0.72;
	}
	if (window.z > window.x) {
		float k = em / (size * cap);
		vec2 half_px = UV2 * cap * k;
		vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * vec4(anchor.x + shift, 0.0, anchor.y, 1.0);
		vec2 on = (clip.xy / clip.w * vec2(0.5, -0.5 * sign(PROJECTION_MATRIX[1][1])) + 0.5) * VIEWPORT_SIZE;
		vec2 low = window.xy + half_px + 14.0;
		vec2 high = window.zw - half_px - 14.0;
		vec2 off = clamp(on, low, max(low, high)) - on;
		float far = max(abs(off.x) / half_px.x, abs(off.y) / max(half_px.y, half_px.x * 0.4));
		if (on.x + half_px.x + 14.0 > wings.x && on.x - half_px.x - 14.0 < wings.y) {
			show *= step(far * (kind < 0.5 ? 1.0 : 4.0), 0.9) * step(low.x, high.x);
			at += off / k;
		}
	}
	vec3 world = vec3(at.x, relief(elevation(anchor, 6.0)) * step(kind, 2.5), at.y);
	VERTEX = show < 0.01 ? vec3(0.0, 0.0, 10.0) : (VIEW_MATRIX * vec4(world, 1.0)).xyz;
}

void fragment() {
	float d = texture(glyphs, UV).r - 0.5;
	float w = max(fwidth(d) * 0.75, 0.004);
	float body = smoothstep(-w, w, d);
	float halo = smoothstep(-0.42, 0.02, d);
	halo *= halo * mix(0.42, 0.3, drawn) * (kind > 2.5 ? 0.0 : 1.0);
	halo = plain ? halo * map_halo * 2.4 : halo;
	vec3 c = kind > 2.5 ? mix(mix(deep, ink, 0.72), ink, drawn) : mix(ink, paper, turned);
	float a = max(body, halo);
	ALBEDO = mix(paper, c, body / max(a, 0.001));
	ALPHA = plain && kind < 2.5 ? min(a * show * (kind < 0.5 ? 1.16 : 1.5), 1.0) : a * show;
}
