shader_type spatial;
render_mode skip_vertex_transform, cull_back, diffuse_lambert_wrap, specular_disabled;
#include "common.gdshaderinc"

uniform sampler2D field_world : filter_linear, repeat_enable;
uniform sampler2D field_europe : filter_linear, repeat_disable;
uniform sampler2D biome_world : filter_linear, repeat_enable;
uniform sampler2D biome_europe : filter_linear, repeat_disable;
uniform float spacing = 0.5;
uniform int side = 160;
uniform int across = 160;
uniform float broad = 1.0;
uniform float needle = 0.0;
uniform float strength = 1.0;
uniform float tall = 0.3;

varying vec3 paint;

float latitude(float y) {
	float m = 2.0016179 - y / WORLD.y * 3.1219448;
	return 143.2394 * (atan(exp(0.8 * m)) - 0.7853982);
}

void vertex() {
	vec2 cell = floor(focus / spacing) + vec2(float(INSTANCE_ID % across - across / 2), float(INSTANCE_ID / across - side / 2));
	vec2 id = vec2(mod(cell.x, floor(WORLD.x / spacing)), cell.y);
	float a = hash(id);
	float b = hash(id + 71.3);
	float c = hash(id + 193.7);
	vec2 at = (cell + 0.5 + (vec2(a, b) - 0.5) * 0.85) * spacing;
	vec2 p = folded(at);
	float e = inside(p);
	vec2 uv = (p - rect.xy) / (rect.zw - rect.xy);
	float coast = e > 0.5 ? textureLod(field_europe, uv, 0.0).r : textureLod(field_world, p / WORLD, 0.0).r;
	vec4 bio = mix(textureLod(biome_world, vec2(at.x, p.y) / WORLD, 0.0), textureLod(biome_europe, uv, 0.0), e);
	float km = elevation(at, 0.35);
	float lat = abs(latitude(p.y));
	float north = smoothstep(44.0, 57.0, lat + km * 9.0 + (hash(floor(id / 7.0)) - 0.5) * 9.0);
	bool conifer = north > c;
	float patchy = bio.g + (hash(floor(id / 5.0)) - 0.5) * 0.3;
	float wild = smoothstep(0.26, 0.5, patchy);
	float ridge = 1.0 - smoothstep(mix(3.4, 0.55, smoothstep(20.0, 70.0, lat)), mix(4.2, 1.0, smoothstep(20.0, 70.0, lat)), km);
	bool alive = wild > b && ridge > c * 0.9 && coast > 0.512 && bio.b < 0.3 && at.y > 0.0 && at.y < WORLD.y && (conifer == (needle > 0.5));
	float half_side = float(side) * spacing * 0.5;
	float border = 1.0 - smoothstep(half_side * 0.72, half_side * 0.98, length((at - focus) / vec2(broad, 1.0)));
	float k = tall * (0.7 + 0.6 * a) * border * strength;
	float t = a * 6.283;
	mat2 m = mat2(vec2(cos(t), sin(t)), vec2(-sin(t), cos(t)));
	vec3 v = VERTEX;
	vec3 n = NORMAL;
	v.xz = m * v.xz;
	n.xz = m * n.xz;
	float sway = sin(TIME * 1.3 + at.x * 3.0 + at.y * 2.0) * 0.02 * v.y;
	vec3 world = vec3(at.x + sway * k, relief(km), at.y) + v * k;
	bool gone = !alive || k < 0.012;
	VERTEX = gone ? vec3(0.0, 0.0, 10.0) : (VIEW_MATRIX * vec4(world, 1.0)).xyz;
	NORMAL = normalize(mat3(VIEW_MATRIX) * n);
	vec3 leaf = conifer ? mix(vec3(0.290, 0.416, 0.322), vec3(0.373, 0.494, 0.357), c) : mix(vec3(0.420, 0.545, 0.325), vec3(0.537, 0.620, 0.365), c);
	leaf = mix(leaf, vec3(0.353, 0.494, 0.325), 1.0 - smoothstep(12.0, 25.0, lat));
	paint = COLOR.a < 0.5 ? lin(vec3(0.365, 0.294, 0.235)) : lin(leaf) * (0.7 + 0.6 * v.y);
}

void fragment() {
	ALBEDO = paint;
	ROUGHNESS = 1.0;
}
