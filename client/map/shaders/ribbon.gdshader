shader_type spatial;
render_mode unshaded, skip_vertex_transform, cull_disabled, depth_draw_never;
#include "common.gdshaderinc"

uniform sampler2D edges : filter_nearest, repeat_disable, hint_default_black;
uniform float pixel = 1.0;
uniform int spotlight = -1;
uniform vec3 ink : source_color;
uniform vec3 paper : source_color;
uniform vec3 sea : source_color;
uniform vec3 deep : source_color;
uniform vec3 alarm : source_color;
uniform vec3 mark : source_color;
uniform vec3 steel : source_color;
uniform bool plain = false;
uniform vec3 map_border : source_color;
uniform float map_river = 1.0;
uniform float map_lanes = 0.4;

varying flat int kind;
varying flat vec2 state;
varying float side;
varying float along;
varying float half_width;
varying float fade;
varying float unit;

void vertex() {
	float code = abs(CUSTOM0.w);
	kind = int(mod(code, 16.0)) - 1;
	int edge = int(code / 16.0) - 1;
	state = edge < 0 ? vec2(0.0) : texelFetch(edges, ivec2(edge % 128, edge / 128), 0).rg;
	side = sign(CUSTOM0.w);
	along = CUSTOM0.z;
	vec2 at = VERTEX.xz + vec2(MODEL_MATRIX[3].x, 0.0);
	float dist = distance(vec3(at.x, 0.0, at.y), eye);
	float px = pixel * dist / max(distance(vec3(focus.x, 0.0, focus.y), eye), 0.01);
	unit = px;
	float w = VERTEX.y;
	float least = 0.8;
	fade = 1.0;
	if (kind == 0) {
		least = 0.75;
		fade = smoothstep(0.045, 0.11, w / px);
	} else if (kind == 1) {
		fade = 1.0 - smoothstep(0.05, 0.11, px);
	} else if (kind == 2) {
		least = 1.15;
		fade = 1.0 - smoothstep(0.12, 0.24, px);
	} else if (kind == 3) {
		fade = 1.0 - smoothstep(0.035, 0.08, px);
	} else if (kind == 4) {
		least = 1.0;
		fade = 1.0 - smoothstep(0.08, 0.17, px);
	} else if (kind == 5 || kind == 6) {
		least = 0.7;
		fade = (1.0 - smoothstep(0.05, 0.11, px)) * 0.8;
	} else if (kind == 7) {
		least = 0.45;
		fade = 1.0 - smoothstep(0.018, 0.04, px);
	} else {
		least = 0.55;
		fade = smoothstep(0.15, 0.6, px) * (1.0 - smoothstep(2.4, 3.6, px)) * 0.5;
	}
	if (spotlight >= 0 && kind == spotlight) {
		fade = 1.0;
		least = 1.6;
	}
	half_width = max(w, least * px) + px * 0.8;
	fade *= step(0.02, fade);
	at += CUSTOM0.xy * half_width * step(0.001, fade);
	float y = relief(elevation(at, max(px, 0.3)));
	if (kind == 7) {
		float s = fract(along / 1.5) - 0.5;
		y += 0.108 - 0.04 * (1.0 - 4.0 * s * s);
	}
	vec3 world = vec3(at.x, y, at.y);
	world += normalize(eye - world) * (0.012 + dist * 0.006);
	VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
	if (fade < 0.002) {
		VERTEX = vec3(0.0, 0.0, 10.0);
	}
}

void fragment() {
	float d = abs(side) * half_width;
	float edge = half_width - unit * 0.8;
	float a = 1.0 - smoothstep(edge - unit * 0.6, edge + unit * 0.7, d);
	vec3 c = ink;
	float bold = smoothstep(1.4, 3.2, edge / unit);
	if (kind == 0) {
		c = mix(mix(sea, deep, 0.45), mix(deep, ink, 0.45), drawn);
		c = mix(c, c * 0.78, bold * smoothstep(edge * 0.55, edge, d) * (1.0 - drawn));
	} else if (kind == 1 || kind == 2) {
		vec3 inner = kind == 2 ? mix(vec3(0.62, 0.42, 0.17), paper, 0.35) : paper * 0.82;
		vec3 outer = mix(ink, vec3(0.2, 0.17, 0.13), 0.5);
		c = mix(mix(outer, inner, kind == 2 ? 0.5 : 0.35), mix(inner, outer, smoothstep(edge * 0.62, edge * 0.72, d)), bold);
		c = mix(c, ink, drawn * 0.6);
		a *= kind == 2 ? 0.92 : 0.7;
	} else if (kind == 3 || kind == 4) {
		float period = max(0.11, exp2(ceil(log2(unit * 9.0))));
		float dash = smoothstep(0.42, 0.5, abs(fract(along / period) - 0.5) * 2.0 * 0.5 + 0.22);
		vec3 dark = mix(ink, vec3(0.05), 0.3);
		c = mix(dark, mix(dark, paper * 0.95, dash * step(d, edge * 0.5)), bold);
		a *= kind == 4 ? 0.9 : 0.62;
	} else if (kind == 5 || kind == 6) {
		vec3 tone = kind == 5 ? mix(mix(ink, alarm, 0.22), paper, 0.12) : mix(mark * 0.72, paper, 0.25);
		c = tone * mix(1.0, 0.75 + 0.6 * smoothstep(edge, 0.0, d + edge * 0.35), bold);
		if (spotlight == kind) {
			float flow = fract(along / max(1.2, unit * 26.0) - TIME * 0.5);
			c = mix(c, paper, smoothstep(0.75, 0.95, flow) * step(state.g, 0.4));
		}
	} else if (kind == 7) {
		c = ink * 0.7;
	} else {
		float period = exp2(ceil(log2(unit * 9.0)));
		a *= step(0.45, fract(along / period));
		c = mix(paper, ink, drawn);
	}
	if (state.g > 0.9 && kind >= 1) {
		float period = exp2(ceil(log2(unit * 8.0)));
		c = mix(alarm, c, step(0.5, fract(along / period)));
	}
	if (plain && spotlight < 0) {
		c = kind == 0 ? mix(sea, deep, 0.5) : kind == 7 ? map_border : kind > 7 ? ink : mix(ink, paper, kind == 2 ? 0.25 : 0.45);
		a *= kind == 0 ? map_river : kind > 7 ? map_lanes : 0.75;
	}
	ALBEDO = c;
	ALPHA = a * fade;
}
