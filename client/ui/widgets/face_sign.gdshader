shader_type canvas_item;

uniform vec3 inks[5];
uniform vec4 ring = vec4(0.0);
uniform float ring_width = 1.0;
varying vec4 veil;

vec3 coloured(float tone) {
	if (tone < 0.45) {
		return mix(inks[0], inks[1], tone / 0.45);
	}
	if (tone < 0.55) {
		return mix(inks[1], inks[2], (tone - 0.45) / 0.10);
	}
	if (tone < 0.72) {
		return mix(inks[2], inks[3], (tone - 0.55) / 0.17);
	}
	return mix(inks[3], inks[4], (tone - 0.72) / 0.28);
}

void vertex() {
	veil = COLOR;
}

void fragment() {
	vec2 pixel = max(abs(dFdx(UV)), abs(dFdy(UV)));
	vec2 texels = pixel / TEXTURE_PIXEL_SIZE;
	int n = clamp(int(ceil(max(texels.x, texels.y))), 1, 8);
	vec4 sum = vec4(0.0);
	for (int i = 0; i < n; i++) {
		for (int j = 0; j < n; j++) {
			vec2 uv = UV + ((vec2(float(i), float(j)) + 0.5) / float(n) - 0.5) * pixel;
			vec2 at = textureLod(TEXTURE, uv, 0.0).ra;
			float away = 0.5 - length(uv - 0.5);
			float edge = step(away, ring_width * pixel.x) * ring.a;
			sum += vec4(mix(coloured(at.x), ring.rgb, edge) * at.y, at.y);
		}
	}
	COLOR = vec4(sum.rgb / max(sum.a, 0.0001), sum.a / float(n * n)) * veil;
}
