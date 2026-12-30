shader_type canvas_item;

#include "res://ui/newsprint.gdshaderinc"

void fragment() {
	COLOR = vec4(newsprint(COLOR.rgb, FRAGCOORD.xy), COLOR.a);
}
