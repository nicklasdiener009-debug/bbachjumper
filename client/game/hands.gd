extends Node3D
## The building tool on screen: the ghost, the ports, the sight and one line of help.
## What fits where is worked out behind `Core.look`; this only shows it.

## The hands took or dropped something: "" when empty.
signal held_changed(kind: String, id: String)
## The player presses the use key on something.
signal used(entity: int)
## A small sound in the hands: "turn" or "refuse".
signal ticked(name_of: String)
## The tool in my hand comes down: something is placed or started.
signal struck

const GOOD := Color(0.35, 0.75, 1.0, 0.42)
const BAD := Color(1.0, 0.3, 0.2, 0.42)
const GOING := Color(1.0, 0.45, 0.1, 0.35)
## How long the key must be held before something goes.
const REMOVE_AFTER := 0.45
const WHY := {
	"too_far": "Too far away", "blocked": "Something is in the way", "port_taken": "Already connected",
	"wrong_port": "These two don't fit together", "too_long": "Too long for one piece",
	"too_steep": "Too steep", "not_enough_items": "Not enough materials", "not_unlocked": "Not discovered yet",
	"turns_back": "It would run back over itself",
	"not_possible_here": "Needs something to stand on", "not_yours": "Belongs to another team",
	"too_many_sites": "Your team has all the sites it may have",
	"no_way_out": "You could not get out from under the hedge",
}

## Longer than this and letting go of the key ends taking away; a short press keeps it on.
const SHORT := 0.25

const CALM := 0.3

## What the number keys take in hand, until players can fill the bar themselves.
const BAR: Array[Array] = [
	["machine", "hearth"], ["machine", "shaping_bench"], ["line", "belt_1"], ["junction", "splitter"],
	["junction", "merger"], ["line", "lift_1"], ["structure", "plank_floor"], ["structure", "timber_stairs"],
	["structure", "timber_wall"], ["structure", "timber_door"],
]

var kind := ""
var id := ""

var _shown := ""
# How long the key has been held on `_marked`, the things that would go.
var _removing := 0.0
var _marked := PackedInt64Array()
var _pressed_for := 0.0
# The button is down on something that may become a row.
var _row := false
var _locked := false
# False after a screen closed, until the button has been let go: the click was for the screen.
var _armed := false
var _said_until := 0.0
# After building, the next ghost waits a moment, so that one sees the piece land.
var _calm := 0.0

@onready var _ghost: MeshInstance3D = $Ghost
@onready var _ports: Node3D = $Ports
@onready var _hint: Label = $Screen/Hint
@onready var _slots: HBoxContainer = $Screen/Slots
@onready var _bar: ProgressBar = $Screen/Bar


func _ready() -> void:
	Core.updated.connect(_on_frame)
	for i in BAR.size():
		var slot := Label.new()
		slot.text = "%d\n%s" % [(i + 1) % 10, (BAR[i][1] as String).trim_suffix("_1").replace("_", " ").capitalize()]
		slot.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		slot.custom_minimum_size.x = 104
		slot.add_theme_font_size_override("font_size", 14)
		slot.add_theme_constant_override("outline_size", 5)
		slot.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.7))
		_slots.add_child(slot)
	held_changed.connect(_light_slot)
	_light_slot("", "")


## Takes something in hand. Called by the build menu.
func hold(new_kind: String, new_id := "") -> void:
	if not Core.hold(new_kind, new_id):
		new_kind = ""
		new_id = ""
	kind = new_kind
	id = new_id
	_removing = 0.0
	_row = false
	_locked = false
	held_changed.emit(kind, id)


## The click that is down now was meant for something else.
func wait_for_release() -> void:
	_armed = false


## Events, because the mouse wheel can turn several notches in one frame.
func _unhandled_input(event: InputEvent) -> void:
	if $Screen.visible and event.is_action_pressed("build_raise", true):
		_raise(1)
	elif $Screen.visible and event.is_action_pressed("build_lower", true):
		_raise(-1)


func _raise(steps: int) -> void:
	if kind != "":
		ticked.emit("turn")
	if _locked:
		Core.nudge(0, steps, 0, 0.0)
	else:
		Core.raise_held(steps)


## True while something is being taken apart.
func working() -> bool:
	return _removing > 0.0


func follow(camera: Camera3D, in_control: bool) -> void:
	$Screen.visible = in_control
	if in_control:
		_keys()
	var seen := Core.look(camera.global_position, -camera.global_basis.z)
	var ghost: Dictionary = seen.get("ghost", {})
	var entity: int = seen.get("entity", 0)
	if in_control:
		_mouse(ghost, entity, camera.global_rotation.y)
	else:
		_armed = false
		_removing = 0.0
	_draw_ghost(ghost)
	_help(ghost)


func _keys() -> void:
	for i in BAR.size():
		if Input.is_action_just_pressed("slot_%d" % (i + 1)):
			if kind == BAR[i][0] and id == BAR[i][1]:
				hold("")
			else:
				hold(BAR[i][0], BAR[i][1])
	if Input.is_action_just_pressed("build_rotate"):
		Core.rotate_held(-1 if Input.is_action_pressed("sprint") else 1)
		if kind != "":
			ticked.emit("turn")
	if Input.is_action_just_pressed("build_grid"):
		say("Fine grid" if Core.toggle_fine() else "Normal grid")
	if Input.is_action_just_pressed("build_cancel") and kind != "":
		if not Core.back():
			hold("")
		_row = false
		_locked = false
	if Input.is_action_just_pressed("build_lock") and kind not in ["", "line", "remove"]:
		_locked = Core.lock()
		ticked.emit("turn")


func _mouse(ghost: Dictionary, entity: int, looking: float) -> void:
	var pressed := Input.is_action_just_pressed("build_place")
	if not Input.is_action_pressed("build_place"):
		_armed = true
	if _row and not Input.is_action_pressed("build_place"):
		_row = false
		_place(ghost)
	elif _armed and pressed and kind != "remove" and not ghost.is_empty():
		_row = Core.press()
		if not _row:
			_place(ghost)
	if Input.is_action_just_pressed("interact") and entity != 0 and kind == "":
		used.emit(entity)
	if Input.is_action_just_pressed("build_pick") and entity != 0:
		if kind == "remove":
			say("Only the same kind" if Core.only_same() else "Everything")
		else:
			var same := Core.thing(entity)
			hold(same.get("kind", ""), same.get("id", ""))
	if _locked:
		for step: Array in [["nudge_right", 1, 0], ["nudge_left", -1, 0], ["nudge_away", 0, 1], ["nudge_near", 0, -1]]:
			if Input.is_action_just_pressed(step[0]):
				Core.nudge(step[1], 0, step[2], looking)
				ticked.emit("turn")
	_take_away(ghost)


func _place(ghost: Dictionary) -> void:
	if ghost.get("ok", false):
		Core.click()
		struck.emit()
		_locked = false
		_calm = CALM if kind not in ["line", "remove"] else 0.0
	else:
		ticked.emit("refuse")
		say(WHY.get(ghost.get("why", ""), "Not possible here"))


## Two ways: hold the key on something, or press it shortly to keep taking away with the
## mouse button. The other key picks many to go together.
func _take_away(ghost: Dictionary) -> void:
	var key := Input.is_action_pressed("build_remove")
	if Input.is_action_just_pressed("build_remove"):
		if kind == "remove":
			hold("")
			return
		hold("remove")
		_pressed_for = 0.0
	elif kind == "remove":
		if key:
			_pressed_for += get_process_delta_time()
		elif Input.is_action_just_released("build_remove") and _pressed_for > SHORT:
			hold("")
			_bar.hide()
			return
		if Input.is_action_pressed("build_many"):
			Core.pick()
		var marked: PackedInt64Array = ghost.get("entities", PackedInt64Array())
		var going := key or (_armed and Input.is_action_pressed("build_place"))
		if not going or marked.is_empty() or marked != _marked:
			_removing = 0.0
		else:
			_removing += get_process_delta_time()
			if _removing >= REMOVE_AFTER:
				_removing = 0.0
				_place(ghost)
		_marked = marked
	_bar.visible = _removing > 0.0
	_bar.value = _removing / REMOVE_AFTER


func _draw_ghost(ghost: Dictionary) -> void:
	_calm = maxf(0.0, _calm - get_process_delta_time())
	_ghost.visible = not ghost.is_empty() and _calm == 0.0
	_ports.visible = _ghost.visible
	if ghost.is_empty():
		_shown = ""
		return
	var color := GOOD if ghost.ok else BAD
	var shown: Array[Dictionary] = []
	if ghost.kind == "mark":
		color = GOING
		for entity: int in ghost.entities:
			if Core.things.has(entity):
				shown.append(Core.things[entity])
	else:
		shown.append(ghost)
	(_ghost.material_override as ShaderMaterial).set_shader_parameter("tint", color)
	# The shape is made again only when it changes, not each time it moves.
	var shape := str(ghost.get("entities", ""), ghost.get("id", ""), ghost.get("points", ""), _row_of(ghost))
	if shape != _shown:
		_shown = shape
		_ghost.mesh = Shapes.of_many(shown, ghost, 0.02)
		for old in _ports.get_children():
			old.queue_free()
		if ghost.kind != "mark":
			_arrows(ghost)
	if ghost.kind in ["line", "mark"]:
		_ghost.transform = Transform3D.IDENTITY
	else:
		_ghost.transform = Transform3D(Basis(Vector3.UP, ghost.turn), ghost.pos)
	_ports.transform = _ghost.transform


## Where the pieces of a row lie from the first one, as text.
func _row_of(ghost: Dictionary) -> String:
	var text := ""
	for place: Vector3 in ghost.get("places", PackedVector3Array()):
		text += str((place - (ghost.pos as Vector3)).snappedf(0.01), ghost.turn)
	return text


## An arrow at every port: blue goes in, orange comes out. The direction says the same.
func _arrows(ghost: Dictionary) -> void:
	for port: Dictionary in ghost.get("ports", []):
		var arrow := MeshInstance3D.new()
		arrow.mesh = Shapes.arrow(port.kind)
		var out: Vector3 = port.out
		var into: bool = port.flow == "in"
		arrow.material_override = Shapes.paint(Color(0.2, 0.55, 1.0) if into else Color(1.0, 0.6, 0.1), true)
		_ports.add_child(arrow)
		var way := -out if into else out
		var up := Vector3.UP if absf(way.y) < 0.5 else Vector3.FORWARD
		arrow.transform = Transform3D(Basis.looking_at(way, up), (port.pos as Vector3) + out * 0.7)
	for end: String in ["from", "to"]:
		if ghost.kind == "line" and ghost.has(end):
			var ring := MeshInstance3D.new()
			ring.mesh = Shapes.ring()
			ring.material_override = Shapes.paint(Color(1.0, 0.95, 0.4), true)
			_ports.add_child(ring)
			ring.position = ghost[end]


func _help(ghost: Dictionary) -> void:
	if Time.get_ticks_msec() < _said_until:
		return
	var text := ""
	if kind == "" and Core.things.is_empty():
		text = "W A S D walk  ·  Space jump  ·  Shift run  ·  1 to 0 build  ·  X take away  ·  Esc mouse"
	elif kind == "remove":
		var many := (ghost.get("entities", PackedInt64Array()) as PackedInt64Array).size()
		text = "Hold the button to take away" + ("  ·  %d" % many if many > 1 else "") + "  ·  Ctrl picks more  ·  X done"
	elif kind != "":
		if not ghost.is_empty() and not ghost.ok:
			text = WHY.get(ghost.why, "Not possible here")
		elif kind == "line" and not ghost.is_empty():
			if not ghost.has("from"):
				text = "Click an opening to start"
			elif ghost.final:
				text = "Click to connect  ·  %.0f m" % ghost.length
			else:
				text = "Click an opening, or the ground for a corner  ·  %.0f m" % ghost.length
		elif _locked:
			text = "Arrows and Page up / down move it  ·  C lets go"
		elif not ghost.is_empty():
			var many := (ghost.places as PackedVector3Array).size()
			text = "%d in a row" % many if many > 1 else "R turn  ·  C keep in place  ·  Page up / down height  ·  G fine grid"
	_hint.text = text


func say(text: String) -> void:
	_hint.text = text
	_said_until = Time.get_ticks_msec() + 1200.0


func _on_frame(frame: CoreFrame) -> void:
	for event in frame.events:
		if event.what == "refused":
			say(WHY.get(event.why, "Not possible here"))


func _light_slot(new_kind: String, new_id: String) -> void:
	for i in BAR.size():
		var mine: bool = BAR[i][0] == new_kind and BAR[i][1] == new_id
		(_slots.get_child(i) as Label).modulate = Color(1.0, 0.85, 0.4) if mine else Color(1, 1, 1, 0.75)
