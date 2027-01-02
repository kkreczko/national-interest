extends PanelBase

var _office := ""

func title() -> String:
	return Kit.t("panel.cabinet")

func tabs() -> Array:
	return ["government", "mandate", "majority", "talks", "ask", "speech", "reins", "matters", "report", "delivery", "offices", "succession", "pillars", "pledges", "assessment"].filter(func(t: String) -> bool: return t != "speech" or Game.can_act()) if Game.sees(Game.me()) else ["government", "majority", "talks", "succession", "assessment"]

func fill(t: String) -> void:
	match t:
		"ask": add(AskBox.new())
		"speech":
			var x := SpeechBox.new()
			x.panel = self
			add(x)

func _moved(why: Array) -> Label:
	return Kit.para("\n".join(why) if not why.is_empty() else Kit.t("ui.offices.same"), 14, Look.TEXT_DIM)
