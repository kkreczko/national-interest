extends Node

signal changed
const SETTINGS := "user://settings.cfg"
var lang := "pl"
var _texts := {}
var _errors := {"pl": [], "en": []}

func _ready() -> void:
	for l in ["pl", "en"]:
		_texts[l] = {}
		var files := Array(ResourceLoader.list_directory("res://i18n/" + l))
		files.sort()
		for f in files:
			if f.ends_with(".json"):
				_texts[l].merge(JSON.parse_string(FileAccess.get_file_as_string("res://i18n/%s/%s" % [l, f])))
	var tables := ["res://i18n/errors.json"]
	if DirAccess.dir_exists_absolute("res://i18n/errors"):
		var more := Array(ResourceLoader.list_directory("res://i18n/errors"))
		more.sort()
		for f in more:
			if f.ends_with(".json"):
				tables.append("res://i18n/errors/" + f)
	for table in tables:
		for pair in JSON.parse_string(FileAccess.get_file_as_string(table)):
			_errors["en"].append([_pattern(str(pair[0])), str(pair[1]), str(pair[0]).replace("{}", "").length(), _errors["en"].size()])
			_errors["pl"].append([_pattern(str(pair[1])), str(pair[0]), str(pair[1]).replace("{}", "").length(), _errors["pl"].size()])
	for l in _errors:
		_errors[l].sort_custom(func(x: Array, y: Array) -> bool: return x[2] > y[2] if x[2] != y[2] else x[3] < y[3])
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	lang = cfg.get_value("ui", "lang", "pl")

func add(texts: Dictionary) -> void:
	for l in texts:
		if _texts.has(l):
			_texts[l].merge(texts[l])

func has(key: String) -> bool:
	return _texts[lang].has(key)

func event_keys() -> Array:
	return _texts[lang].keys().filter(func(k: String) -> bool: return k.begins_with("event.") and k.ends_with(".title")).map(func(k: String) -> String: return k.trim_prefix("event.").trim_suffix(".title"))

func in_lang(l: String, key: String) -> String:
	return str(_texts[l].get(key, key))

func set_lang(l: String) -> void:
	lang = l
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("ui", "lang", l)
	cfg.save(SETTINGS)
	if not Game.status.is_empty():
		await Net.ask("game.settings", {"lang": l})
	changed.emit()

func count(key: String, n: int, args: Dictionary = {}) -> String:
	var a := absi(n)
	var form := "one" if a == 1 else "few" if lang == "pl" and a % 10 in [2, 3, 4] and not a % 100 in [12, 13, 14] else "many"
	return t(key + "." + form, args)

func t(key: String, args: Dictionary = {}) -> String:
	var s: String = _texts[lang].get(key, _texts["en"].get(key, key))
	if args.is_empty():
		return s
	var out := s.format(args)
	return out if s.contains("..") else out.replace("..", ".")

func _pattern(s: String) -> RegEx:
	var parts := Array(s.split("{}")).map(_escape)
	return RegEx.create_from_string("^" + "(.+?)".join(PackedStringArray(parts)) + "$")

func error(message: String) -> String:
	for e in _errors.get(lang, []):
		var m: RegExMatch = e[0].search(message)
		if m:
			var out: String = e[1]
			for i in range(1, m.get_group_count() + 1):
				var at := out.find("{}")
				if at >= 0:
					out = out.substr(0, at) + error(m.get_string(i)) + out.substr(at + 2)
			return out
	return message

func _escape(s: String) -> String:
	var out := ""
	for c in s:
		out += "\\" + c if c in "\\^$.|?*+()[]{}" else c
	return out

func pick(names: Dictionary) -> String:
	return names.get(lang, names.get("en", ""))

func blocs(ids: Array) -> String:
	return ", ".join(ids.map(func(id: String) -> String: return t("choice.bloc." + id) if has("choice.bloc." + id) else id))

func num(x: float, decimals := 0) -> String:
	var s := String.num(absf(x), decimals)
	if decimals > 0 and not s.contains("."):
		s += "."
	var parts := s.split(".")
	var whole := parts[0]
	var out := ""
	while whole.length() > 3:
		out = ("\u00a0" if lang == "pl" else ",") + whole.right(3) + out
		whole = whole.left(-3)
	out = whole + out
	if decimals > 0:
		out += ("," if lang == "pl" else ".") + parts[1].rpad(decimals, "0")
	return "−" + out if x < 0 and s.to_float() != 0.0 else out

func money(millions: float, unit := "") -> String:
	var a := absf(millions)
	var tail := (" " + unit) if unit != "" else ""
	if a == 0.0:
		return "0" + tail
	if a >= 1e6:
		return num(millions / 1e6, 2) + " " + t("unit.trillion") + tail
	if a >= 1e3:
		return num(millions / 1e3, 1) + " " + t("unit.billion") + tail
	if a > 0.0 and a < 1.0 and unit != "":
		var step := pow(10.0, maxf(0.0, floorf(log(a * 1e6) / log(10.0)) - 2.0))
		return num(roundf(millions * 1e6 / step) * step) + tail
	return num(millions, 0 if a >= 10 else 1) + " " + t("unit.million") + tail

func local(units: float, country := -1) -> String:
	var c := country if country >= 0 else Game.me()
	if c < 0 or not Game.defs.has("countries"):
		return money(units, "USD")
	var coin: Dictionary = Game.defs.countries[c].currency
	return money(units * float(coin.per_usd), coin.code)

func amounts(s: String) -> String:
	if not s.contains("¤"):
		return s
	var parts := s.split("¤")
	var me := Game.me() if Game.has_game() else -1
	var i := 1
	while i < parts.size():
		var money_here := i + 1 < parts.size() and parts[i].is_valid_float()
		if money_here:
			parts[i] = local(parts[i].to_float(), me)
		i += 2 if money_here else 1
	return "".join(parts)

func percent(x: float, decimals := 1) -> String:
	return num(x * 100.0, decimals) + "%"

func date(months: int) -> String:
	return t("month.%d" % (months % 12 + 1)) + " " + str(months / 12)
