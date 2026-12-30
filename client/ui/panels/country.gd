extends PanelBase

func title() -> String:
	return Game.country_name(_id())

func _id() -> int:
	return int(args.get("country", Game.me()))

func tabs() -> Array:
	var t := ["overview", "diplomacy", "events_here"]
	if Game.sees(_id()):
		t.append("ai")
	return t
