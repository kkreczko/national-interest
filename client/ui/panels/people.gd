extends PanelBase

var _role := ""
var _search := ""
var _sort := "influence"

func title() -> String:
	return Kit.t("panel.people")

func tabs() -> Array:
	return ["list", "card", "network"] if args.has("person") else ["list", "conversations", "media"]
