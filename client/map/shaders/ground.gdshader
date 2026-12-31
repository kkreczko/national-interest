shader_type spatial;
render_mode unshaded, skip_vertex_transform, cull_disabled;
#include "common.gdshaderinc"

uniform sampler2D index_world : filter_nearest, repeat_disable;
uniform sampler2D index_europe : filter_nearest, repeat_disable;
uniform sampler2D field_world : filter_linear_mipmap, repeat_enable;
uniform sampler2D field_europe : filter_linear_mipmap, repeat_disable;
uniform sampler2D glow_world : filter_linear_mipmap, repeat_enable;
uniform sampler2D glow_europe : filter_linear_mipmap, repeat_disable;
uniform sampler2D noise_tex : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D regions_old : filter_nearest, repeat_disable;
uniform float swap = 1.0;
uniform float cells = 64.0;
uniform float steps = 2.2;
uniform int detail = 2;
uniform int hovered = -1;
uniform int chosen = -1;
uniform int realm = -1;
uniform vec3 desk : source_color;
uniform vec3 sea : source_color;
uniform vec3 alarm : source_color;
uniform vec3 mark : source_color;
uniform vec3 map_land : source_color;
uniform vec3 map_border : source_color;
uniform vec3 map_within : source_color;
uniform vec3 map_coast : source_color;
uniform float map_border_width = 1.0;
uniform float map_within_width = 0.8;
uniform float map_within_ink = 0.5;
uniform float map_within_band = 3.0;
uniform float map_within_wash = 0.2;
uniform float map_regions = 0.0;
uniform float map_coast_width = 0.5;

varying vec2 spot;

void vertex() {
	float size = length(MODEL_MATRIX[0].xyz);
	vec2 base = MODEL_MATRIX[3].xz;
	vec2 g = VERTEX.xz;
	vec2 at = base + g * size;
	float far = distance(vec3(at.x, 0.0, at.y), eye);
	float range = size * steps;
	float morph = clamp((far - range * 0.68) / (range * 0.28), 0.0, 1.0);
	g -= fract(g * cells * 0.5) * 2.0 / cells * morph;
	at = base + g * size;
	float unit = size / cells * (1.0 + morph);
	float inner = step(0.0, at.y) * step(at.y, WORLD.y);
	float y = relief(elevation(at, unit)) * inner;
	spot = at;
	VERTEX = (VIEW_MATRIX * vec4(at.x, y, at.y, 1.0)).xyz;
}

int region_at(vec2 p, bool fine) {
	vec2 v;
	if (fine) {
		v = texelFetch(index_europe, clamp(ivec2((p - rect.xy) / (rect.zw - rect.xy) * vec2(textureSize(index_europe, 0))), ivec2(0), textureSize(index_europe, 0) - 1), 0).rg;
	} else {
		ivec2 s = textureSize(index_world, 0);
		ivec2 t = ivec2(floor(p / WORLD * vec2(s)));
		v = texelFetch(index_world, ivec2((t.x + s.x) % s.x, clamp(t.y, 0, s.y - 1)), 0).rg;
	}
	return int(v.r * 255.0 + 0.5) + int(v.g * 255.0 + 0.5) * 256;
}

void vote(vec2 p, bool fine, float texel, out int own, out int other, out float gap) {
	vec2 origin = fine ? rect.xy : vec2(0.0);
	vec2 t = (p - origin) / texel;
	vec2 c = floor(t);
	vec2 f = t - c;
	vec3 wx = vec3(0.5 * (1.0 - f.x) * (1.0 - f.x), 0.0, 0.5 * f.x * f.x);
	vec3 wy = vec3(0.5 * (1.0 - f.y) * (1.0 - f.y), 0.0, 0.5 * f.y * f.y);
	wx.y = 1.0 - wx.x - wx.z;
	wy.y = 1.0 - wy.x - wy.z;
	int ids[9];
	float ws[9];
	for (int i = 0; i < 9; i++) {
		int x = i % 3;
		int y = i / 3;
		ids[i] = region_at(origin + (c + vec2(float(x), float(y)) - 0.5) * texel, fine);
		ws[i] = ids[i] == 0 ? 0.0 : wx[x] * wy[y];
	}
	own = 0;
	other = 0;
	float a = 0.0;
	float b = 0.0;
	for (int i = 0; i < 9; i++) {
		if (ids[i] == 0 || ids[i] == own || ids[i] == other) {
			continue;
		}
		float s = 0.0;
		for (int j = i; j < 9; j++) {
			s += ids[j] == ids[i] ? ws[j] : 0.0;
		}
		if (s > a) {
			b = a;
			other = own;
			a = s;
			own = ids[i];
		} else if (s > b) {
			b = s;
			other = ids[i];
		}
	}
	gap = (a - b) * texel * 0.667;
}

vec4 info(int id, int row) {
	return texelFetch(regions, ivec2(max(id - 1, 0), row), 0);
}

vec4 tone(int id) {
	vec4 a = info(id, 0);
	return swap >= 1.0 ? a : mix(texelFetch(regions_old, ivec2(max(id - 1, 0), 0), 0), a, swap);
}

float line(float d, float w, float px) {
	return 1.0 - smoothstep(w - px * 0.6, w + px * 0.6, d);
}

float stripes(vec2 p, float px, float period, float fill) {
	float o = log2(px * period);
	float k = floor(o);
	float f = smoothstep(0.7, 1.0, o - k);
	vec2 s;
	for (int i = 0; i < 2; i++) {
		float w = exp2(k + float(i) + 1.0);
		float t = abs(fract((p.x + p.y) / w) - 0.5) * w;
		s[i] = 1.0 - smoothstep(w * fill * 0.5 - px * 0.7, w * fill * 0.5 + px * 0.7, t);
	}
	return mix(s.x, s.y, f);
}

vec3 paint(vec4 col, float km, float c, float px, float shore, float edge, bool frontier, bool owned) {
	vec3 body = mix(map_land, col.rgb, col.a);
	if (owned && shore > 0.5) {
		if (frontier) {
			body = mix(body, map_border, line(edge, max(px * map_border_width, 0.011 * map_border_width), px));
		} else {
			float near = 1.0 - smoothstep(map_regions * 0.88, map_regions, span);
			body = mix(body, map_within, line(edge, px * map_within_band, px) * map_within_wash * near);
			body = mix(body, map_within, line(edge, max(px * map_within_width, 0.004), px) * map_within_ink * (1.0 - smoothstep(500.0, 1500.0, span)));
		}
	}
	return mix(mix(sea, body, shore), map_coast, line(abs(c), px * map_coast_width, px) * (1.0 - smoothstep(0.05, 0.1, km)));
}

void fragment() {
	vec2 q = spot;
	vec2 gx = dFdx(q);
	vec2 gy = dFdy(q);
	float px = sqrt(max(length(gx) * length(gy), 1e-9));
	vec2 p = folded(q);
	vec2 wuv = vec2(q.x, p.y) / WORLD;
	vec2 euv = (p - rect.xy) / (rect.zw - rect.xy);
	float e = inside(p);
	bool fine = e > 0.5;
	vec2 field = vec2(0.0);
	float gl = 0.0;
	if (e < 1.0) {
		field = textureGrad(field_world, wuv, gx / WORLD, gy / WORLD).rg;
		gl = textureGrad(glow_world, wuv, gx / WORLD, gy / WORLD).r;
	}
	if (e > 0.0) {
		vec2 s = rect.zw - rect.xy;
		field = mix(field, textureGrad(field_europe, euv, gx / s, gy / s).rg, e);
		gl = mix(gl, textureGrad(glow_europe, euv, gx / s, gy / s).r, e);
	}
	float cv = (field.r * 255.0 - 127.5) / 127.5;
	float c = cv * 5.0 / (1.0001 - abs(cv));
	float r = field.g * 4.0 / (1.0001 - field.g);
	float nation = gl * 10.0 / (1.0001 - gl);
	vec3 n1 = texture(noise_tex, q / 37.0).rgb;
	float shore = smoothstep(-0.5 * px, 0.5 * px, c);
	float eps = max(px, fine ? 0.3 : 0.9);
	float km = elevation(q, eps);

	float texel = fine ? (rect.z - rect.x) / float(textureSize(index_europe, 0).x) : WORLD.x / float(textureSize(index_world, 0).x);
	int own = 0;
	int other = 0;
	float edge = r;
	vec4 col = vec4(0.0);
	if (c > -px * 1.5) {
		if (detail > 0 && px < texel * 0.75) {
			float gap;
			vote(p, fine, texel, own, other, gap);
			edge = mix(gap, r, smoothstep(0.1, 0.22, px / texel));
			if (own > 0) {
				col = tone(own);
			}
		} else {
			own = region_at(p, fine);
			float n = 0.0;
			for (int i = 0; i < 4; i++) {
				vec2 o = vec2(float(i % 2) - 0.5, float(i / 2) - 0.5) * 0.66;
				int k = region_at(p + (gx * o.x + gy * o.y), fine);
				if (k > 0) {
					col += tone(k);
					n += 1.0;
					own = own == 0 ? k : own;
				}
			}
			col = n > 0.0 ? col / n : col;
		}
	}
	bool frontier = false;
	bool front = false;
	float reach = max(texel * 1.5, px * 3.5);
	if (own > 0 && r < reach + px) {
		if (other == 0) {
			float h = max(texel, px);
			vec2 g;
			if (fine) {
				vec2 s = 1.0 / (rect.zw - rect.xy);
				g = vec2(textureLod(field_europe, euv + vec2(h, 0.0) * s, 0.0).g - textureLod(field_europe, euv - vec2(h, 0.0) * s, 0.0).g, textureLod(field_europe, euv + vec2(0.0, h) * s, 0.0).g - textureLod(field_europe, euv - vec2(0.0, h) * s, 0.0).g);
			} else {
				g = vec2(textureLod(field_world, wuv + vec2(h, 0.0) / WORLD, 0.0).g - textureLod(field_world, wuv - vec2(h, 0.0) / WORLD, 0.0).g, textureLod(field_world, wuv + vec2(0.0, h) / WORLD, 0.0).g - textureLod(field_world, wuv - vec2(0.0, h) / WORLD, 0.0).g);
			}
			g = normalize(g + 1e-6);
			int a = region_at(p - g * (r + max(texel, px)), fine);
			int b = region_at(p + g * max(texel, px), fine);
			other = a != own && a > 0 ? a : (b != own && b > 0 ? b : 0);
		}
		if (other > 0) {
			vec4 A = info(own, 2);
			vec4 B = info(other, 2);
			frontier = A.x != B.x;
			front = !frontier && A.y != B.y;
		}
	}
	vec4 state = own > 0 ? info(own, 2) : vec4(-1.0);
	vec4 held = own > 0 ? info(own, 1) : vec4(0.0);

	vec3 final = paint(col, km, c, px, shore, edge, frontier, own > 0);
	if (own > 0 && shore > 0.0) {
		if (held.a > 0.5) {
			final = mix(final, held.rgb, stripes(q, px, 9.0, 0.42) * 0.78 * shore);
		}
		if (front) {
			final = mix(final, alarm, line(edge, max(px * 1.9, 0.014), px) * 0.95);
		}
		if (state.z > 0.02) {
			float burn = smoothstep(1.0 - state.z * 0.85, 1.12 - state.z * 0.6, n1.x * 0.55 + n1.z * 0.55);
			float pits = smoothstep(0.66, 0.74, texture(noise_tex, q / 5.3).b) * state.z;
			final = mix(final, final * vec3(0.3, 0.27, 0.26), clamp(burn * 0.75 + pits * 0.6 * (1.0 - drawn), 0.0, 0.9) * shore);
		}
		if (state.w > 0.3) {
			float w = exp2(ceil(log2(px * 9.0)));
			vec2 g = vec2(q.x + (mod(floor(q.y / w), 2.0) * 0.5) * w, q.y) / w;
			float dot_d = length(fract(g) - 0.5) * w;
			final = mix(final, alarm, line(dot_d, w * 0.2 * clamp(state.w, 0.0, 1.0), px) * 0.62 * smoothstep(0.3, 0.6, state.w) * shore);
		}
		if (own - 1 == hovered) {
			final = mix(final, vec3(1.0), 0.09 + 0.3 * exp(-r / (px * 5.0)));
		}
		if (realm >= 0 && int(state.x + 0.5) == realm) {
			final = mix(final, mark * 1.25, max(line(nation, px * 2.4, px), exp(-nation / (px * 9.0)) * 0.5));
		}
		if (own - 1 == chosen) {
			float beat = 0.85 + 0.15 * sin(TIME * 2.6);
			final = mix(final, mark * 1.3, max(line(min(r, max(c, 0.0)), px * 2.2, px), exp(-min(r, max(c, 0.0)) / (px * 8.0)) * 0.55 * beat));
		}
	}

	float beyond = max(-q.y, q.y - WORLD.y);
	if (beyond > -px) {
		final = mix(final, desk, smoothstep(-px, px, beyond));
	}
	ALBEDO = final;
}
