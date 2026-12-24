shader_type canvas_item;

uniform sampler2D cover : filter_linear, repeat_disable;
uniform sampler2D rough : filter_linear, repeat_disable;
uniform vec2 area = vec2(800.0, 600.0);
uniform vec2 focus = vec2(28.0, 20.0);
uniform float zoom = 14.0;
uniform vec2 field = vec2(56.0, 40.0);
uniform float turned = 0.0;
uniform float blank = 0.0;
uniform float night = 0.0;
uniform float snow = 0.0;
uniform float mud = 0.0;
uniform vec3 paper : source_color;
uniform vec3 ink : source_color;
uniform vec3 desk : source_color;

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float value(vec2 p) {
	vec2 i = floor(p);
	vec2 f = p - i;
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

float line(float d, float w) {
	return 1.0 - smoothstep(w - 0.6, w + 0.6, d);
}

void fragment() {
	vec2 at = (UV - 0.5) * area / zoom + focus;
	float px = 1.0 / zoom;
	vec2 out_by = max(-at, at - field);
	float far = max(out_by.x, out_by.y);
	float margin = 1.7;
	float grain = value(at * 2.3) * 0.5 + value(at * 9.0) * 0.5;
	vec3 sheet = paper * (0.965 + 0.05 * grain);
	if (far > 0.0) {
		float shade = 1.0 - smoothstep(0.0, 1.5, length(max(max(-(at + margin), at - field - margin - 0.12), 0.0)));
		vec3 c = mix(desk, desk * 0.45, shade * step(margin, far));
		c = mix(sheet * 1.03, c, smoothstep(margin - px * 0.6, margin + px * 0.6, far));
		c = mix(c, ink, line(abs(far - 0.12) * zoom, 0.9) * 0.85);
		c = mix(c, ink, line(abs(far - 0.34) * zoom, 0.4) * 0.6);
		COLOR = vec4(mix(c, c * vec3(0.84, 0.86, 0.88), night * step(far, margin) * 0.8), 1.0);
	} else {
		vec2 q = turned > 0.5 ? field - at : at;
		vec2 t = vec2(q.y / field.y, q.x / field.x);
		float wave = value(at * 0.9) * 0.6 + value(at * 2.6) * 0.4 - 0.5;
		vec2 bend = vec2(value(at * 0.55 + 31.0) + 0.5 * value(at * 1.3), value(at * 0.55 + 77.0) + 0.5 * value(at * 1.3 + 13.0)) - 0.75;
		t = clamp(t + bend * 1.15 / vec2(field.y, field.x), 0.001, 0.999);
		vec4 k = texture(cover, t) * (1.0 - blank);
		float marsh = texture(rough, t).r * (1.0 - blank);
		float hill = smoothstep(0.02, 1.0, k.b);
		vec3 c = mix(sheet * vec3(0.955, 0.955, 0.915), sheet, value(at * 0.28));
		c = mix(c, c * vec3(0.9, 0.83, 0.73), mud * 0.55);
		float h = hill * 1.05 + (value(at * 0.17 + 7.0) * 0.55 + value(at * 0.45) * 0.2) * (0.42 + 0.58 * hill);
		vec2 e = vec2(0.22, 0.0);
		float hx = smoothstep(0.02, 1.0, texture(cover, t + (turned > 0.5 ? -1.0 : 1.0) * vec2(0.0, e.x / field.x)).b) - hill;
		float hy = smoothstep(0.02, 1.0, texture(cover, t + (turned > 0.5 ? -1.0 : 1.0) * vec2(e.x / field.y, 0.0)).b) - hill;
		c = mix(c, vec3(0.78, 0.70, 0.55), hill * 0.38);
		c *= 1.0 + clamp((hx + hy) * 0.9, -0.16, 0.13) * (1.0 - blank);
		float wet = smoothstep(0.42, 0.52, marsh + wave * 0.3);
		c = mix(c, vec3(0.70, 0.75, 0.70), wet * 0.55);
		vec2 reed = vec2(at.x * 1.1 + floor(at.y * 2.6) * 0.37, at.y * 2.6);
		float dash = line(abs(fract(reed.y) - 0.5) / 2.6 * zoom, 0.55) * step(0.42, fract(reed.x)) * step(0.3, hash(floor(reed)));
		c = mix(c, vec3(0.28, 0.42, 0.47), dash * wet * 0.75);
		float wood = k.r + wave * 0.34;
		float trees = smoothstep(0.5 - px * 0.5, 0.5 + px * 0.5, wood);
		c = mix(c, vec3(0.63, 0.69, 0.50), trees * 0.8);
		c = mix(c, vec3(0.29, 0.38, 0.24), line(abs(wood - 0.5) / max(fwidth(wood), 0.0001), 0.7) * 0.75);
		vec2 g = at * 1.45;
		g.x += mod(floor(g.y), 2.0) * 0.5;
		vec2 id = floor(g);
		vec2 dot_at = fract(g) - 0.5 - (vec2(hash(id), hash(id + 9.0)) - 0.5) * 0.42;
		float crown = 0.17 + 0.08 * hash(id + 3.0);
		float ring = length(dot_at) / 1.45 * zoom;
		float close = smoothstep(9.0, 15.0, zoom);
		c = mix(c, vec3(0.42, 0.51, 0.33), trees * (1.0 - smoothstep(crown / 1.45 * zoom - 0.7, crown / 1.45 * zoom + 0.7, ring)) * mix(0.3, 0.75, close));
		c = mix(c, vec3(0.25, 0.33, 0.21), trees * line(abs(ring - crown / 1.45 * zoom), 0.45) * 0.55 * close);
		float level = h * 9.0;
		float slope = max(fwidth(level), 0.0001);
		float ridge = abs(fract(level) - 0.5) / slope;
		float thick = step(3.5, mod(floor(level), 4.0) + 0.5);
		c = mix(c, vec3(0.56, 0.37, 0.20), line(ridge, 0.35 + 0.45 * thick) * (0.24 + 0.46 * hill) * (1.0 - smoothstep(0.35, 0.8, slope)) * (1.0 - blank));
		float built = k.g + wave * 0.26;
		float town = smoothstep(0.5 - px * 0.5, 0.5 + px * 0.5, built);
		vec2 s = mat2(vec2(0.94, 0.342), vec2(-0.342, 0.94)) * at * 1.35;
		vec2 lot = floor(s);
		vec2 in_lot = abs(fract(s) - 0.5);
		vec2 half_lot = vec2(0.26 + 0.14 * hash(lot), 0.26 + 0.14 * hash(lot + 4.0));
		vec2 gap = (half_lot - in_lot) / 1.35 * zoom;
		float house = smoothstep(-0.6, 0.6, min(gap.x, gap.y)) * step(0.14, hash(lot + 17.0));
		c = mix(c, vec3(0.86, 0.76, 0.64), town * 0.9);
		c = mix(c, mix(vec3(0.67, 0.42, 0.34), vec3(0.56, 0.36, 0.30), hash(lot + 2.0)), town * house * 0.85);
		c = mix(c, vec3(0.42, 0.22, 0.17), line(abs(built - 0.5) / max(fwidth(built), 0.0001), 0.7) * 0.7);
		c = mix(c, vec3(0.955, 0.945, 0.905) * (0.97 + 0.03 * grain), snow * (0.45 - 0.2 * trees - 0.25 * town));
		vec2 m5 = abs(fract(at / 5.0 + 0.5) - 0.5) * 5.0 * zoom;
		c = mix(c, ink, max(line(m5.x, 0.35), line(m5.y, 0.35)) * 0.26);
		COLOR = vec4(mix(c, c * vec3(0.83, 0.85, 0.87), night * 0.85), 1.0);
	}
}
