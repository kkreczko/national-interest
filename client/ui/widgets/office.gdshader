shader_type canvas_item;
render_mode blend_premul_alpha;

#include "res://ui/newsprint.gdshaderinc"

uniform sampler2D cut : filter_linear;
uniform sampler2D behind : filter_linear;
uniform sampler2D room : filter_linear_mipmap;
uniform vec4 part = vec4(0.0, 0.0, 1.0, 1.0);
uniform vec3 light = vec3(1.0);
uniform bool turned = false;
uniform bool filled = true;
uniform bool printed = false;

void fragment() {
	float a = texture(cut, UV).r;
	vec3 person = max(texture(TEXTURE, UV).rgb - (1.0 - a) * texture(behind, UV).rgb, vec3(0.0)) * light;
	if (filled) {
		vec2 at = vec2(turned ? 1.0 - UV.x : UV.x, UV.y);
		vec3 c = person + (1.0 - a) * texture(room, part.xy + at * part.zw).rgb;
		COLOR = vec4(printed ? newsprint(c, FRAGCOORD.xy) : c, 1.0);
	} else {
		float low = clamp((UV.y - 0.7) / 0.3, 0.0, 1.0);
		float away = min(UV.x, 1.0 - UV.x) - 0.004 - 0.085 * (1.0 - sqrt(1.0 - (1.0 - low) * (1.0 - low)));
		float arm = clamp(away / fwidth(UV.x) / 1.5, 0.0, 1.0);
		COLOR = vec4(person * arm * mix(0.72, 1.0, smoothstep(0.0, 0.05, away)), a * arm);
	}
}
