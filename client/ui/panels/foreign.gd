extends PanelBase

func title() -> String:
	return Kit.t("panel.foreign")

func tabs() -> Array:
	return ["relations", "offers", "deals", "treaties", "blocs", "borders", "crossings", "orgs"]

func _what(w: Dictionary) -> String:
	match str(w.kind):
		"treaty": return I18n.t("treaty." + str(w.treaty).to_snake_case()) + (" · " + Kit.t("ui.secret") if w.secret else "")
		"contract": return Kit.t("ui.contract." + ("sell" if w.sell else "buy"), {"good": I18n.pick(Game.defs.goods[int(w.good)].name), "weekly": I18n.num(w.weekly, 1), "months": int(w.months), "price": I18n.percent(w.price, 0)})
		"peace": return I18n.t("peace." + str(w.terms))
		"land":
			var list := func(a: Array) -> String: return ", ".join(a.map(func(r: Variant) -> String: return Game.region_name(int(r))))
			var key := "land_swap" if not w.swap.is_empty() else "land_ask" if w.ask else "land"
			return Kit.t("offerkind." + key, {"regions": list.call(w.regions), "swap": list.call(w.swap)}) + (". " + Kit.t("offerkind.price", {"price": I18n.money(w.price, "USD")}) if w.price > 0.0 else "")
		"union": return Kit.t("offerkind.union", {"into": Game.country_name(int(w.into))})
	return Kit.t("offerkind." + str(w.kind))
