shader_type spatial;
render_mode skip_vertex_transform, cull_back, diffuse_lambert_wrap, specular_disabled;
#include "common.gdshaderinc"

uniform float reach = 90.0;
uniform float broad = 1.0;
uniform float swell = 0.0;
uniform float spin = 0.0;
uniform float hub = 0.8;
uniform bool raw_place = false;

varying vec3 paint;
varying float glow;

vec3 roof(float style, float t) {
	vec3 a = style < 0.5 ? mix(vec3(0.690, 0.376, 0.286), vec3(0.557, 0.318, 0.263), t) : style < 1.5 ? mix(vec3(0.396, 0.416, 0.435), vec3(0.569, 0.357, 0.302), step(0.6, t)) : style < 2.5 ? mix(vec3(0.839, 0.769, 0.643), vec3(0.769, 0.667, 0.529), t) : mix(vec3(0.647, 0.604, 0.561), vec3(0.694, 0.439, 0.349), step(0.5, t));
	return lin(a);
}

vec3 wall(float style, float t) {
	vec3 a = style < 0.5 ? mix(vec3(0.910, 0.878, 0.804), vec3(0.859, 0.788, 0.663), t) : style < 1.5 ? mix(vec3(0.733, 0.557, 0.467), vec3(0.878, 0.867, 0.827), step(0.4, t)) : style < 2.5 ? mix(vec3(0.922, 0.875, 0.776), vec3(0.831, 0.745, 0.616), t) : mix(vec3(0.902, 0.890, 0.855), vec3(0.784, 0.753, 0.694), t);
	return lin(a);
}

void vertex() {
	vec2 place = vec2(nearest(MODEL_MATRIX[3].x), MODEL_MATRIX[3].z);
	float ground = relief(elevation(place, 0.35));
	vec4 data = INSTANCE_CUSTOM;
	vec3 root = vec3(place.x, ground, place.y);
	float dist = length((root - eye) / vec3(broad, 1.0, 1.0));
	float k = 1.0 - smoothstep(reach * 0.72, reach, dist);
	k *= 1.0 + swell * clamp(dist / reach, 0.0, 1.0);
	float broken = 0.0;
	if (!raw_place) {
		float harm = texelFetch(regions, ivec2(int(data.x + 0.5), 2), 0).z;
		broken = step(data.w, harm * 0.8);
	}
	vec3 v = VERTEX;
	vec3 n = NORMAL;
	if (spin > 0.0 && UV.x > 0.5) {
		float a = TIME * spin + data.w * 6.283;
		mat2 m = mat2(vec2(cos(a), sin(a)), vec2(-sin(a), cos(a)));
		v.xy = m * (v.xy - vec2(0.0, hub)) + vec2(0.0, hub);
		n.xy = m * n.xy;
	}
	v.y *= 1.0 - broken * 0.55 * smoothstep(0.1, 1.0, v.y);
	vec3 local = (mat3(MODEL_MATRIX) * v) * k;
	vec3 world = root + local + vec3(0.0, MODEL_MATRIX[3].y * k, 0.0);
	vec3 scale = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
	NORMAL = normalize(mat3(VIEW_MATRIX) * (mat3(MODEL_MATRIX) * (n / max(scale * scale, vec3(1e-8)))));
	VERTEX = k < 0.01 ? vec3(0.0, 0.0, 10.0) : (VIEW_MATRIX * vec4(world, 1.0)).xyz;
	vec3 c = lin(COLOR.rgb);
	if (COLOR.a < 0.3) {
		c = roof(data.z, data.y);
	} else if (COLOR.a < 0.6) {
		c = wall(data.z, data.y);
	}
	c *= 0.72 + 0.28 * smoothstep(0.0, 0.35, VERTEX.y * 0.0 + v.y);
	paint = mix(c, vec3(0.055, 0.05, 0.05), broken * 0.75);
	glow = UV.y;
}

void fragment() {
	ALBEDO = paint;
	EMISSION = paint * glow;
	ROUGHNESS = 1.0;
}
