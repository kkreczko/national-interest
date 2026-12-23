extends Node
## Teksty interfejsu: res://i18n/{pl,en}/*.json. `I18n.t("menu.new_game")`, `I18n.t("turn.months", {"n": 3})`.
## Teksty zdarzeń i raportów przychodzą z serwera już gotowe.

signal changed
const SETTINGS := "user://settings.cfg"
var lang := "pl"
var _texts := {}

func _ready() -> void:
	for l in ["pl", "en"]:
		_texts[l] = {}
		var files := Array(ResourceLoader.list_directory("res://i18n/" + l))
		files.sort()
		for f in files:
			if f.ends_with(".json"):
				_texts[l].merge(JSON.parse_string(FileAccess.get_file_as_string("res://i18n/%s/%s" % [l, f])))
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	lang = cfg.get_value("ui", "lang", "pl")

func set_lang(l: String) -> void:
	lang = l
	var cfg := ConfigFile.new()
	cfg.load(SETTINGS)
	cfg.set_value("ui", "lang", l)
	cfg.save(SETTINGS)
	changed.emit()

func t(key: String, args: Dictionary = {}) -> String:
	var s: String = _texts[lang].get(key, _texts["en"].get(key, key))
	return s.format(args) if not args.is_empty() else s

## Wybiera język z obiektu {"pl": …, "en": …}.
func pick(names: Dictionary) -> String:
	return names.get(lang, names.get("en", ""))

## Liczby: 1 234,5 po polsku, 1,234.5 po angielsku.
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
	# Zaokrąglone do zera nie dostaje minusa.
	return "−" + out if x < 0 and s.to_float() != 0.0 else out

## Duże kwoty: wejście w milionach.
func money(millions: float, unit := "") -> String:
	var a := absf(millions)
	var tail := (" " + unit) if unit != "" else ""
	if a >= 1e6:
		return num(millions / 1e6, 2) + " " + t("unit.trillion") + tail
	if a >= 1e3:
		return num(millions / 1e3, 1) + " " + t("unit.billion") + tail
	return num(millions, 0 if a >= 10 else 1) + " " + t("unit.million") + tail

func percent(x: float, decimals := 1) -> String:
	return num(x * 100.0, decimals) + "%"

func date(months: int) -> String:
	return t("month.%d" % (months % 12 + 1)) + " " + str(months / 12)
