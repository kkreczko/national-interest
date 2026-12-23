const vec2 WORLD = vec2(8192.0, 4070.0);

uniform sampler2D height_world : filter_linear_mipmap, repeat_enable, hint_default_black;
uniform sampler2D height_europe : filter_linear_mipmap, repeat_disable, hint_default_black;
uniform sampler2D regions : filter_nearest, repeat_disable, hint_default_black;
uniform vec4 rect = vec4(3265.422, 595.185, 4858.311, 1817.8);
uniform vec3 eye = vec3(4096.0, 1000.0, 2000.0);
uniform vec2 focus = vec2(4096.0, 2000.0);
uniform float drawn = 0.0;
uniform float rise = 1.0;
uniform float span = 1000.0;
uniform float grain = 1.0;

vec3 lin(vec3 c) {
	return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float inside(vec2 p) {
	vec2 q = min(p - rect.xy, rect.zw - p);
	return smoothstep(3.0, 40.0, min(q.x, q.y));
}

vec2 folded(vec2 p) {
	return vec2(mod(p.x, WORLD.x), clamp(p.y, 0.5, WORLD.y - 0.5));
}

float elevation(vec2 q, float size) {
	vec2 p = folded(q);
	float e = inside(p);
	float h = 0.0;
	if (e < 1.0) {
		h = textureLod(height_world, vec2(q.x, p.y) / WORLD, max(0.0, log2(size / 1.333))).r;
	}
	if (e > 0.0) {
		h = mix(h, textureLod(height_europe, (p - rect.xy) / (rect.zw - rect.xy), max(0.0, log2(size / 0.389))).r, e);
	}
	return h;
}

float relief(float km) {
	float h = max(km, 0.0);
	return h * 1.75 / (1.0 + h * 0.07) * rise;
}

float nearest(float x) {
	return x + WORLD.x * round((focus.x - x) / WORLD.x);
}
