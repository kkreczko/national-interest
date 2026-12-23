shader_type canvas_item;

void fragment() {
	vec4 c = COLOR;
	float g = dot(c.rgb, vec3(0.3, 0.59, 0.11));
	vec2 q = mat2(vec2(0.7071, -0.7071), vec2(0.7071, 0.7071)) * FRAGCOORD.xy / 3.4;
	float d = length(fract(q) - 0.5);
	float dots = smoothstep(-0.12, 0.12, g * 0.95 + 0.08 - d * 0.0 - (0.62 - d) * 0.9);
	vec3 ink = vec3(0.13, 0.12, 0.12);
	vec3 paper = vec3(0.89, 0.88, 0.83);
	COLOR = vec4(mix(ink, paper, clamp(mix(dots, g * 1.15, 0.5), 0.0, 1.0)), c.a);
}
