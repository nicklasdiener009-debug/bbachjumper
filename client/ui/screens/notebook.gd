extends UiWindow
## The notebook: one page with the lesson of each step taken, and what each stage is for.

var _pages: Array = []
var _chosen := ""
var _list := VBoxContainer.new()
var _page := VBoxContainer.new()


## `about` may be the unlock whose page to open; otherwise the newest.
func show_about(about: Variant) -> void:
	setup(Words.say("notebook.title"), "ui.planner", Vector2(1040, 640))
	var answer := door.ask({"ask": "notebook"})
	_pages = answer.get("pages", [])
	_chosen = str(door.ask({"ask": "lesson"}).get("unlock", ""))
	if about is String:
		_chosen = about
	if _chosen.is_empty() and not _pages.is_empty():
		_chosen = str(_pages[-1]["unlock"])
	_list.add_theme_constant_override("separation", 1)
	var left := Kit.scroll(_list)
	left.custom_minimum_size.x = 270
	left.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var room := MarginContainer.new()
	room.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side: String in ["left", "right"]:
		room.add_theme_constant_override("margin_" + side, 36)
	_page.add_theme_constant_override("separation", 12)
	room.add_child(Kit.scroll(_page))
	var fold := ColorRect.new()
	fold.color = Color(Look.INK_SOFT, 0.35)
	fold.custom_minimum_size.x = 1
	sheet.add_child(Kit.row([left, fold, room], 12))
	refresh()


func refresh() -> void:
	Kit.clear(_list)
	var stage := ""
	var shown: Button
	for p: Dictionary in _pages:
		if p["stage"] != stage:
			stage = p["stage"]
			_list.add_child(Kit.heading(Words.name_of("stage", stage)))
			_list.add_child(_row("stage:" + stage, Words.say("notebook.beginning")))
		var row := _row(p["unlock"], Words.name_of("unlock", p["unlock"]))
		_list.add_child(row)
		if p["unlock"] == _chosen:
			shown = row
	if shown:
		shown.grab_focus.call_deferred(true)
	_write()


func _row(id: String, words: String) -> Button:
	var b := Kit.button(words, func() -> void:
		_chosen = id
		refresh.call_deferred(), "Row")
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.toggle_mode = true
	b.set_pressed_no_signal(id == _chosen)
	b.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	return b


func _write() -> void:
	Kit.clear(_page)
	if _chosen.begins_with("stage:"):
		var stage := _chosen.trim_prefix("stage:")
		_page.add_child(_headline(Words.name_of("stage", stage)))
		_page.add_child(Kit.text(Words.text_of("stage", stage, "goal"), 19))
		return
	if _chosen.is_empty():
		_page.add_child(Kit.text(Words.say("notebook.empty"), Look.BODY, Look.INK_SOFT))
		return
	_page.add_child(_headline(Words.name_of("unlock", _chosen)))
	var lesson := PanelContainer.new()
	lesson.theme_type_variation = "Inset"
	lesson.add_child(Kit.text(Words.text_of("unlock", _chosen, "lesson"), 19))
	_page.add_child(lesson)


func _headline(words: String) -> Control:
	return Kit.label(words, 40, Look.RUBRIC, "title")
