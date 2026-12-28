shader_type spatial;
render_mode skip_vertex_transform, cull_disabled, specular_disabled;
#include "common.gdshaderinc"

uniform sampler2D index_world : filter_nearest, repeat_disable;
uniform sampler2D index_europe : filter_nearest, repeat_disable;
uniform sampler2D field_world : filter_linear_mipmap, repeat_enable;
uniform sampler2D field_europe : filter_linear_mipmap, repeat_disable;
uniform sampler2D glow_world : filter_linear_mipmap, repeat_enable;
uniform sampler2D glow_europe : filter_linear_mipmap, repeat_disable;
uniform sampler2D biome_world : filter_linear_mipmap, repeat_enable;
uniform sampler2D biome_europe : filter_linear_mipmap, repeat_disable;
uniform sampler2D reach_tex : filter_linear, repeat_enable;
uniform sampler2D noise_tex : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D fields_tex : filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D regions_old : filter_nearest, repeat_disable;
uniform float swap = 1.0;
uniform float thematic = 0.0;
uniform float cells = 64.0;
uniform float steps = 2.2;
uniform int detail = 2;
uniform int hovered = -1;
uniform int chosen = -1;
uniform int realm = -1;
uniform vec3 ink : source_color;
uniform vec3 paper : source_color;
uniform vec3 desk : source_color;
uniform vec3 sea : source_color;
uniform vec3 deep : source_color;
uniform vec3 alarm : source_color;
uniform vec3 mark : source_color;
uniform bool plain = false;
uniform vec3 map_land : source_color;
uniform vec3 map_border : source_color;
uniform vec3 map_within : source_color;
uniform vec3 map_coast : source_color;
uniform float map_fill = 1.0;
uniform float map_band = 0.0;
uniform float map_hills = 0.0;
uniform float map_border_width = 1.0;
uniform float map_within_width = 0.5;
uniform float map_coast_width = 0.5;
uniform float map_shelf = 0.0;
uniform float map_lakes = 1.0;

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
	NORMAL = normalize((VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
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

float latitude(float y) {
	float m = 2.0016179 - y / WORLD.y * 3.1219448;
	return 143.2394 * (atan(exp(0.8 * m)) - 0.7853982);
}

vec3 land_tone(vec2 q, vec2 p, float km, vec4 bio, float slope, float lat, float px, vec3 n1) {
	float cold = clamp((abs(lat) + km * 7.0 + (n1.x - 0.5) * 7.0 - 58.0) / 12.0, 0.0, 1.0);
	float dry = clamp(bio.r + (n1.z - 0.5) * 0.25, 0.0, 1.0);
	vec3 base = mix(lin(vec3(0.529, 0.620, 0.427)), lin(vec3(0.690, 0.667, 0.494)), smoothstep(0.02, 0.35, dry));
	base = mix(base, lin(vec3(0.827, 0.741, 0.573)), smoothstep(0.35, 0.85, dry));
	base = mix(base, lin(vec3(0.612, 0.620, 0.529)), cold * (1.0 - dry));
	if (detail > 0 && px < 0.16) {
		float farm = (1.0 - smoothstep(0.35, 0.7, dry)) * (1.0 - cold) * (1.0 - smoothstep(0.25, 0.6, bio.g)) * (1.0 - smoothstep(0.1, 0.35, slope)) * (1.0 - smoothstep(0.07, 0.16, px));
		vec3 f = texture(fields_tex, q / 15.0).rgb;
		vec3 crop = f.r < 0.3 ? lin(vec3(0.745, 0.706, 0.490)) : f.r < 0.6 ? lin(vec3(0.502, 0.604, 0.392)) : f.r < 0.86 ? lin(vec3(0.600, 0.651, 0.435)) : lin(vec3(0.612, 0.573, 0.443));
		crop *= 0.94 + 0.12 * f.b * (1.0 - smoothstep(0.004, 0.02, px));
		crop = mix(lin(vec3(0.357, 0.431, 0.302)), crop, mix(1.0, f.g, 0.75));
		base = mix(base, crop, farm * 0.55);
	}
	vec3 wood = mix(lin(vec3(0.357, 0.486, 0.325)), lin(vec3(0.310, 0.427, 0.333)), smoothstep(45.0, 60.0, abs(lat)));
	float speck = texture(noise_tex, q / (px * 90.0 + 4.0)).b - 0.5;
	base = mix(base, wood, smoothstep(0.22, 0.85, bio.g + (n1.x - 0.5) * 0.12 + speck * 0.14) * 0.85);
	vec3 rock = mix(lin(vec3(0.561, 0.518, 0.463)), lin(vec3(0.690, 0.604, 0.494)), dry);
	base = mix(base, rock, clamp(smoothstep(0.28, 0.75, slope + (n1.z - 0.5) * 0.3) * smoothstep(0.35, 1.1, km) + smoothstep(1.7, 3.2, km + (n1.x - 0.5)) * 0.7, 0.0, 1.0));
	float line_km = mix(5.4, 0.6, smoothstep(18.0, 70.0, abs(lat))) + dry * 1.3 - 0.4;
	float snow = smoothstep(line_km + 0.15, line_km + 1.05, km + (n1.x - 0.5) * 0.3 + speck * 0.35 - slope * 0.5);
	base = mix(base, lin(vec3(0.918, 0.929, 0.922)), max(snow, smoothstep(0.35, 0.75, bio.b + (n1.z - 0.5) * 0.5 - slope * 0.25)));
	float town = smoothstep(0.1, 0.7, bio.a + (n1.z - 0.5) * 0.35);
	vec3 lots = texture(fields_tex, q / 5.0).rgb;
	vec3 paved = mix(lin(vec3(0.690, 0.663, 0.612)), lots.r < 0.35 ? lin(vec3(0.557, 0.612, 0.463)) : lots.r < 0.7 ? lin(vec3(0.722, 0.690, 0.635)) : lin(vec3(0.647, 0.616, 0.569)), 0.75 * (1.0 - smoothstep(0.02, 0.07, px)));
	base = mix(base, paved, town * 0.6);
	return base * (0.93 + 0.14 * n1.x);
}

vec3 sea_tone(vec2 q, float km, float c, float px, out float shine) {
	float t = TIME;
	vec3 col = mix(sea * 1.12, deep, smoothstep(0.02, 1.4, -km));
	col = mix(col, deep * 0.72, smoothstep(1.6, 5.5, -km));
	col = mix(col, sea * 1.5, exp(c / 0.9) * 0.5);
	float w = 0.0;
	if (detail > 0) {
		vec2 a = texture(noise_tex, q / 9.0 + vec2(t * 0.006, t * 0.004)).bg;
		vec2 b = texture(noise_tex, q.yx / 6.1 - vec2(t * 0.007, -t * 0.003)).bg;
		w = (a.x + b.x - 1.0) * (1.0 - smoothstep(0.05, 0.35, px));
		float broad = texture(noise_tex, q / 240.0 + t * 0.0004).r - 0.5;
		col *= 1.0 + w * 0.22 + broad * 0.14;
	}
	shine = smoothstep(0.36, 0.6, w) * 0.1;
	float beat = sin(-c * 26.0 - t * 1.1 + texture(noise_tex, q / 5.0).r * 7.0);
	float foam = smoothstep(0.55, 1.0, beat) * smoothstep(-0.42, -0.02, c) * (1.0 - smoothstep(0.008, 0.045, px));
	return mix(col, lin(vec3(0.87, 0.905, 0.9)), foam * 0.5);
}

vec3 plain_map(vec2 q, vec4 col, vec3 flag, vec2 grad, float km, float c, float px, float shore, float edge, float nation, bool frontier, bool owned, float political) {
	vec3 water = mix(sea, deep, map_shelf * smoothstep(0.19, 0.21, -km));
	vec3 body = mix(map_land, col.rgb, mix(1.0, map_fill, political) * col.a);
	float w = clamp(px * 7.0, 0.02, 9.0);
	body = mix(body, flag, map_band * political * (1.0 - smoothstep(w - px, w + px, nation)) * (owned ? 1.0 : 0.0));
	vec3 nn = normalize(vec3(-grad.x * 1.5, 1.0, -grad.y * 1.5));
	float lit = dot(nn, normalize(vec3(-0.6, 0.75, -0.55))) / 0.6778;
	body *= mix(1.0, clamp(lit, 0.45, 1.3), map_hills);
	if (owned && shore > 0.5) {
		if (frontier) {
			body = mix(body, map_border, line(edge, max(px * map_border_width, 0.011 * map_border_width), px));
		} else {
			body = mix(body, map_within, line(edge, max(px * map_within_width, 0.004), px) * 0.55 * (1.0 - smoothstep(500.0, 1500.0, span)));
		}
	}
	vec3 all = mix(water, body, shore);
	return map_coast_width > 0.0 ? mix(all, map_coast, line(abs(c), px * map_coast_width, px) * mix(map_lakes, 1.0, 1.0 - smoothstep(0.05, 0.1, km))) : all;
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
	vec4 bio = vec4(0.0);
	if (e < 1.0) {
		field = textureGrad(field_world, wuv, gx / WORLD, gy / WORLD).rg;
		gl = textureGrad(glow_world, wuv, gx / WORLD, gy / WORLD).r;
		bio = textureGrad(biome_world, wuv, gx / WORLD, gy / WORLD);
	}
	if (e > 0.0) {
		vec2 s = rect.zw - rect.xy;
		field = mix(field, textureGrad(field_europe, euv, gx / s, gy / s).rg, e);
		gl = mix(gl, textureGrad(glow_europe, euv, gx / s, gy / s).r, e);
		bio = mix(bio, textureGrad(biome_europe, euv, gx / s, gy / s), e);
	}
	float cv = (field.r * 255.0 - 127.5) / 127.5;
	float c = cv * 5.0 / (1.0001 - abs(cv));
	float r = field.g * 4.0 / (1.0001 - field.g);
	float nation = gl * 10.0 / (1.0001 - gl);
	vec3 n1 = texture(noise_tex, q / 37.0).rgb;
	vec3 n2 = texture(noise_tex, q / 290.0).rgb;
	float shore = smoothstep(-0.5 * px, 0.5 * px, c);
	float eps = max(px, fine ? 0.3 : 0.9);
	float km = elevation(q, eps);
	float hx = relief(elevation(q + vec2(eps, 0.0), eps)) - relief(elevation(q - vec2(eps, 0.0), eps));
	float hz = relief(elevation(q + vec2(0.0, eps), eps)) - relief(elevation(q - vec2(0.0, eps), eps));
	vec2 grad = vec2(hx, hz) / (2.0 * eps);
	float lat = latitude(p.y);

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
			vec4 A = info(own, 3);
			vec4 B = info(other, 3);
			frontier = A.x != B.x;
			front = !frontier && A.y != B.y;
		}
	}
	vec4 state = own > 0 ? info(own, 3) : vec4(-1.0);
	vec4 held = own > 0 ? info(own, 2) : vec4(0.0);
	vec3 flag = own > 0 ? info(own, 1).rgb : vec3(0.0);
	float political = 1.0 - thematic;
	float far = smoothstep(110.0, 620.0, span);

	vec3 real = vec3(0.0);
	float shine = 0.0;
	if (drawn < 1.0 && !plain) {
		if (shore > 0.0) {
			float slope = length(grad);
			vec3 g = land_tone(q, p, km, bio, slope, lat, px, n1);
			g = mix(g, lin(vec3(0.847, 0.796, 0.659)), (1.0 - smoothstep(0.02, 0.12, c)) * (1.0 - smoothstep(0.01, 0.06, px)) * 0.8);
			float lum = dot(g, vec3(0.3, 0.59, 0.11));
			float wash = mix(mix(0.04, 0.5, far), mix(0.62, 0.8, far), thematic) * col.a;
			g = mix(g, col.rgb * mix(0.62 + lum * 1.35, 1.0, thematic * 0.55), wash);
			float w = clamp(px * 13.0, 0.35, 12.0);
			float aura = exp(-nation / w) * political;
			g = mix(g, flag * (0.55 + lum * 0.7), aura * mix(0.55, 0.78, far));
			real = g;
		}
		if (shore < 1.0) {
			vec3 s = sea_tone(q, min(km, -0.004), min(c, 0.0), px, shine);
			real = mix(s, real, shore);
			shine *= 1.0 - shore;
		}
		float thin = max(px * 0.55, 0.0045);
		float border = own > 0 && shore > 0.5 ? line(edge, thin, px) * (1.0 - smoothstep(500.0, 1500.0, span)) : 0.0;
		real = mix(real, ink, border * mix(0.34, 0.2, far));
		if (frontier) {
			real = mix(real, ink, line(edge, max(px * 1.5, 0.011), px) * 0.86);
		}
		real = mix(real, ink * 1.3, line(abs(c), max(px * 0.55, 0.004), px) * mix(0.25, 0.6, far));
	}

	vec3 art = vec3(0.0);
	if (drawn > 0.0 && !plain) {
		float rag = (n1.b - 0.5) * 1.6;
		vec3 sheet = paper * (0.93 + 0.1 * texture(noise_tex, q / (170.0 * max(1.0, px))).g * 1.0 + 0.09 * (n2.r - 0.5));
		sheet = mix(sheet, sheet * vec3(0.95, 0.87, 0.72), smoothstep(0.45, 0.85, n2.b) * 0.5);
		if (shore > 0.0) {
			float grit = 0.85 + 0.3 * n1.b;
			float w = clamp(px * 6.0, 2.0, 22.0);
			float rim = exp(-nation / w);
			float body = mix(0.42, 0.74, thematic) * col.a;
			vec3 a = mix(sheet, sheet * mix(vec3(1.0), col.rgb * 1.75, 0.92), clamp(body * grit, 0.0, 1.0));
			a = mix(a, a * mix(vec3(1.0), flag * 1.5, 0.75), rim * 0.95 * political * grit);
			vec3 nn = normalize(vec3(-grad.x * 2.4 / max(rise, 0.2), 1.0, -grad.y * 2.4 / max(rise, 0.2)));
			float shade = clamp(dot(nn, normalize(vec3(-0.6, 0.75, -0.55))) / 0.68, 0.4, 1.25);
			a *= mix(1.0, shade, 0.34);
			a = mix(a, ink, stripes(q * vec2(1.0, 0.6), px, 5.0, 0.24) * smoothstep(0.95, 0.6, shade) * 0.26);
			if (frontier) {
				a = mix(a, ink, line(edge, px * 1.05, px) * 0.85);
			} else {
				float dots = step(0.45, fract((q.x - q.y) / exp2(ceil(log2(px * 7.0)))));
				a = mix(a, ink, line(edge, px * 0.4, px) * 0.42 * dots * (1.0 - smoothstep(1300.0, 2600.0, span)));
			}
			art = a;
		}
		if (shore < 1.0) {
			float d = -c;
			float wide = texture(reach_tex, wuv).r * 255.0;
			d = mix(d, wide, smoothstep(6.0, 20.0, wide) * smoothstep(0.35, 1.2, px));
			vec3 s = mix(sheet, sheet * sea * 1.9, 0.7);
			s = mix(s, s * vec3(0.8, 0.9, 0.95), smoothstep(0.0, 1.0, exp(-d / (px * 16.0))) * 0.62);
			float k = d / px + rag * 1.6;
			float rings = 0.0;
			float at = 4.5;
			for (int i = 0; i < 5; i++) {
				rings = max(rings, (1.0 - smoothstep(0.25, 1.05, abs(k - at))) * (0.62 - 0.11 * float(i)));
				at += 4.5 + 1.6 * float(i);
			}
			s = mix(s, ink, rings * step(0.0, d) * 0.72);
			float lo = abs(fract(q.x / 341.333 - 0.2667) - 0.5);
			lo = (0.5 - lo) * 341.333 / px;
			float la = abs(fract(lat / 15.0 + 0.5) - 0.5) * 15.0 / max(fwidth(lat), 1e-6);
			float graticule = max(1.0 - smoothstep(0.0, 1.1, lo), 1.0 - smoothstep(0.0, 1.1, la));
			s = mix(s, ink, graticule * 0.13);
			for (int i = 0; i < 2; i++) {
				vec2 rose = i == 0 ? vec2(2992.0, 1493.0) : vec2(5996.0, 3630.0);
				vec2 v = vec2(q.x - rose.x - WORLD.x * round((q.x - rose.x) / WORLD.x), q.y - rose.y);
				float a = atan(v.y, v.x) / 6.2831853 * 32.0;
				float off = abs(fract(a + 0.5) - 0.5) / 32.0 * 6.2831853 * length(v);
				float ray = (1.0 - smoothstep(0.2, 0.95, off / px)) * smoothstep(150.0, 200.0, length(v)) * (1.0 - smoothstep(900.0, 1500.0, length(v)));
				s = mix(s, i == 0 ? alarm : ink, ray * 0.24);
			}
			art = mix(s, art, shore);
		}
		art = mix(art, ink, line(abs(c + rag * px * 0.35), px * mix(0.8, 0.45, smoothstep(1.2, 3.5, px)), px) * mix(0.95, 0.7, smoothstep(1.2, 3.5, px)));
	}

	vec3 final = mix(real, art, drawn);
	if (plain) {
		final = plain_map(q, col, flag, grad, km, c, px, shore, edge, nation, frontier, own > 0, political);
	}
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
	if (beyond > -px && plain) {
		final = mix(final, desk, smoothstep(-px, px, beyond));
	} else if (beyond > -px) {
		vec3 f = paper * (0.93 + 0.1 * texture(noise_tex, q / 170.0).g);
		float bar = step(0.5, fract(q.x / (WORLD.x / 36.0)));
		f = mix(f, ink, max(line(abs(beyond - 3.0), 1.2, px), line(abs(beyond - 40.0), 3.0, px)));
		f = mix(f, ink, line(abs(beyond - 18.0), 7.0, px) * bar + line(abs(abs(beyond - 18.0) - 7.0), 0.8, px));
		f = mix(f, desk * (0.55 + 0.45 * smoothstep(60.0, 260.0, beyond)), smoothstep(62.0 - px, 62.0 + px, beyond));
		final = mix(final, f, smoothstep(-px, px, beyond));
	}
	float flat_look = plain ? 1.0 : max(drawn, smoothstep(-px, px, beyond));
	float bump = detail > 1 && shore > 0.5 ? (1.0 - smoothstep(0.02, 0.2, px)) * smoothstep(0.08, 0.5, length(grad)) : 0.0;
	vec2 jitter = bump > 0.0 ? (texture(noise_tex, q / 2.3).rb - 0.5) * bump * 1.4 : vec2(0.0);
	vec3 normal = normalize(vec3(-(grad.x * shore + jitter.x), 1.0, -(grad.y * shore + jitter.y)));
	NORMAL = normalize((VIEW_MATRIX * vec4(normal, 0.0)).xyz);
	ALBEDO = final * (1.0 - flat_look);
	EMISSION = final * flat_look + vec3(shine) * (1.0 - flat_look);
	ROUGHNESS = 1.0;
}
