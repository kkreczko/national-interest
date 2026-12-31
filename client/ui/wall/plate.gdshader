shader_type canvas_item;

const vec2 WORLD = vec2(8192.0, 4070.0);
uniform sampler2D index_world : filter_nearest, repeat_disable;
uniform sampler2D index_europe : filter_nearest, repeat_disable;
uniform sampler2D field_world : filter_linear_mipmap, repeat_enable;
uniform sampler2D field_europe : filter_linear_mipmap, repeat_disable;
uniform sampler2D regions : filter_nearest, repeat_disable;
uniform vec4 rect = vec4(3265.422, 595.185, 4858.311, 1817.8);
uniform vec4 frame = vec4(0.0, 0.0, 8192.0, 4070.0);
uniform vec3 sea : source_color;
uniform vec3 land : source_color;
uniform vec3 ink : source_color;
uniform float within = 1.0;

float inside(vec2 p) {
	vec2 q = min(p - rect.xy, rect.zw - p);
	return smoothstep(3.0, 40.0, min(q.x, q.y));
}

int region_at(vec2 q) {
	vec2 p = vec2(mod(q.x, WORLD.x), clamp(q.y, 0.5, WORLD.y - 0.5));
	vec2 v;
	if (inside(p) > 0.5) {
		v = texelFetch(index_europe, clamp(ivec2((p - rect.xy) / (rect.zw - rect.xy) * vec2(textureSize(index_europe, 0))), ivec2(0), textureSize(index_europe, 0) - 1), 0).rg;
	} else {
		ivec2 s = textureSize(index_world, 0);
		ivec2 t = ivec2(floor(p / WORLD * vec2(s)));
		v = texelFetch(index_world, ivec2((t.x + s.x) % s.x, clamp(t.y, 0, s.y - 1)), 0).rg;
	}
	return int(v.r * 255.0 + 0.5) + int(v.g * 255.0 + 0.5) * 256;
}

vec4 info(int id, int row) {
	return texelFetch(regions, ivec2(max(id - 1, 0), row), 0);
}

vec3 srgb(vec3 c) {
	return mix(c * 12.92, 1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
}

void fragment() {
	vec2 q = frame.xy + UV * frame.zw;
	vec2 gx = dFdx(q);
	vec2 gy = dFdy(q);
	float px = max(length(gx), 1e-6);
	vec2 p = vec2(mod(q.x, WORLD.x), clamp(q.y, 0.5, WORLD.y - 0.5));
	float e = inside(p);
	vec2 span = rect.zw - rect.xy;
	float field = mix(textureGrad(field_world, vec2(q.x, p.y) / WORLD, gx / WORLD, gy / WORLD).r, textureGrad(field_europe, (p - rect.xy) / span, gx / span, gy / span).r, e);
	float cv = (field * 255.0 - 127.5) / 127.5;
	float c = cv * 5.0 / (1.0001 - abs(cv));
	float shore = smoothstep(-0.5 * px, 0.5 * px, c);
	vec3 body = vec3(0.0);
	float n = 0.0;
	float border = 0.0;
	float line = 0.0;
	for (int i = 0; i < 4; i++) {
		vec2 at = q + gx * (float(i % 2) - 0.5) * 0.5 + gy * (float(i / 2) - 0.5) * 0.5;
		int own = region_at(at);
		if (own == 0) {
			continue;
		}
		vec4 state = info(own, 2);
		vec4 held = info(own, 1);
		vec4 a = info(own, 0);
		vec3 tone = mix(land, srgb(a.rgb), a.a);
		if (held.a > 0.5 && fract((FRAGCOORD.x + FRAGCOORD.y + float(i % 2 + i / 2) * 0.5) / 9.0) < 0.42) {
			tone = mix(tone, srgb(held.rgb), 0.8);
		}
		body += tone;
		n += 1.0;
		for (int k = 0; k < 2; k++) {
			int other = region_at(at + (k == 0 ? gx : gy) * 1.2);
			if (other > 0 && other != own) {
				vec4 s = info(other, 2);
				if (s.x != state.x) {
					border += 0.25;
				} else {
					line += 0.25;
				}
			}
		}
	}
	vec3 out_tone = n > 0.0 ? body / n : land;
	out_tone = mix(out_tone, ink, min(line, 1.0) * 0.28 * within);
	out_tone = mix(out_tone, ink, min(border, 1.0) * 0.92);
	out_tone = mix(sea, out_tone, shore);
	out_tone = mix(out_tone, ink, (1.0 - smoothstep(0.35 * px, 0.95 * px, abs(c))) * mix(0.75, 0.22, smoothstep(0.4, 3.0, px)));
	COLOR = vec4(out_tone, 1.0);
}
