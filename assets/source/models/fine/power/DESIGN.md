# Power and liquid machines: how they work and how they are built

x east, y north, z up, metres from the middle of the footprint at the floor. Openings lie on the edge of the footprint: shafts at z 1.5, pipes at 2.5, belts at 1.0. Sizes and openings come from `content/data/machines`. One turn of the drive shaft takes about two seconds; T counts its turns, and every movement comes round after a whole number that divides 24. A shaft along x is `spin="x", ratio=-1.0`, whether it takes or gives.

**The family.** Old guild engineering: carved stone below, oak or brick above, forged iron and bronze where force runs, pointed arches and gears as the two shapes that come back. Each machine is a small building with an outline of its own, open enough to follow the force from its source to the shaft with the eye. Precise and slender: true joints, small even edges, fine parts beside large ones. Every machine has three sizes of detail: large masses, then frames, hoops and straps, then nails, wedges, cups and marks.

**No key part cage** on machines without tiers or slots; where `slots` names one, leave a visible place: `works` a hatch of about 0.4 x 0.4 m near the shaft, `tool` at the work, `drive` beside the shaft, `mount` outside.

## Horse Mill, 10 x 10 x 5, stage 1
Source: a horse that walks a ring. Out: shaft west. In: fodder by belt from the south.
Redesigned 2026-12-26: no wide roof any more. Four traceried oak ribs with pinnacles cross over the open walk and great wheel, with a small thatch cap, a thatched west gable and a pointed fodder gate. Where the text below differs, `horse_mill/` holds.
- Open pavilion with eight sides: eight oak posts on carved foot stones just outside the walking ring, half pointed braces, a ring beam, a low cone of shingles with a lantern on top. All below z 5.0.
- In the middle an upright oak post (0.34) in a stone footstep and a bearing in the tie beams. Under the ties sits the great crown wheel: oak felloes with wooden cogs, radius about 1.9, z about 3.3. The sweep, a long oak beam, leaves the post at z 1.9 to the horse, braced by a rod; swingletree and collar at its end.
- The crown wheel turns a lantern pinion on a lying shaft at z about 3.5 that runs west above the horse's head, to an upright shaft outside the ring (x about -4.55), and that turns the drive shaft at z 1.5 with a bevel pair of 1 : 1. The horse goes round once in 8 turns.
- Walking ring: middle radius 3.0, 1.3 wide, trodden earth or cobble between two kerbs. Nothing may stand in it below z 2.6.
- The belt ends at y about -4.2 over a hopper; a chute leads into a round-fronted manger outside the kerb, with a flap that nods. The horse eats in passing. The box shows how much is left (kind `level`).
- The horse itself is the game's horse. A moving node `horse_1` turns with the post and marks where it stands; here a plain stand-in is drawn only in `horse_mill/stand_in`, never handed over.

## Windmill, 12 x 12 x 26, stage 2
Source: wind. Out: shaft west.
- A tower mill that is slim, not fat: a round foot of carved stone with four deep pointed arches (z 0 to 5) through which one sees the great spur gear and the upright shaft; above it a tapering tower of eight sides in oak frame and shingles; a gallery with a forged railing at z 8 on curved braces; a cap like a pointed hood with a wind rose gear and a tail wheel that turns it.
- Four sails facing south, tips inside the 26 m and the 12 m of width: axle at z about 19.6, length 5.9. Slender lattice, linen on part of the bars, twisted like a real sail (weather 20 degrees at the root, 5 at the tip). Axle tilted 8 degrees. One round of the sails in 3 turns.
- Force: iron windshaft, brake wheel with cogs, wallower on the upright shaft, down the whole tower (seen through long pointed openings), a great spur gear in the foot to the lying shaft west.
- A governor with two bronze balls on the upright shaft in the foot.

## Water Intake, 10 x 10 x 8, stage 2
Source: drive shaft west, handed on east. Out: pipe at (-2.5, 5, 2.5) to the north. Stands over a spring in the middle.
- A round stone well head (inner radius about 1.9), rim at z 0.9, water in it. Over it a chain of copper buckets that runs over a large upper drum at z about 5.8 and dips below the water: a bucket chain, or a noria, of our own drawing. The line of the game: "A wheel of buckets dips in the water, lifts it and pours it in the pipe."
- Chosen: a slender double-rimmed bucket wheel of bronze and oak, diameter about 6.0, axle at z 4.1 along x, with 24 copper cups that swing on pins, stay upright on the way up and are tipped by a rail at the top into a copper launder. From there the water runs by an open pointed channel to a standpipe with a strainer and down to the pipe opening.
- The wheel hangs between two high pointed arches of oak on stone feet. Force: a pinion on the drive shaft works on a toothed ring at the wheel's rim, beside the cups. The shaft runs through from west to east below the axle, past the well's middle, so the wheel hangs with a gap for it: shaft through between the spokes is impossible, so lead the drive through on the south side with a lay shaft, or split the well. Solve this honestly.
- A small lead roof over the pouring place, a brass scale for the height of the water.

## Cistern, 6 x 6 x 6, stage 2, 5,000 l
In: pipe (-1.5, -3, 2.5) south. Out: pipe (-1.5, 3, 2.5) north.
- A tall round copper vessel, bound with forged hoops, in a crown of six pointed arches on a stone base; domed lid with a small lantern vent. A long lancet window of glass from top to bottom shows how full it is, facing south-west, with a brass scale beside it. The liquid in it is a node of its own that rises (`level`, `rise`).
- A float on a chain over a wheel at the lid moves a pointer; a drain cock below with a stone bowl.

## Coal Fire Engine, 10 x 24 x 18, stage 2
Source: coal by belt (0, -12), water by pipe (-2.5, -12, 2.5). Out: shaft west at (-5, 0, 1.5).
- The outline: a rocking beam carried by a tall stone bridge of pointed arches in the middle, a brick stack with a slender pointed crown in the south, up to z 18.
- South: boiler house, open on its sides: a riveted copper and iron boiler, like a tall haycock, on a brick firebox with three pointed fire doors that glow; coal falls from the belt through a hopper onto a stepped grate. Water pipe to a feed cistern with a float.
- Middle: upright cylinder (bronze bands, oak lagging), piston rod with a parallel motion to the south end of the beam. Beam: two slender iron-bound oak or forged trusses, 8.5 m long, pivot at z about 9.5.
- North: connecting rod to a crank with a great flywheel (diameter 6) and gears to the shaft that leaves west at y 0. One stroke in 2 turns.
- Valve gear with a plug rod and tappets, a condenser with a small pump rod on the beam, a governor. Steam puffs at `smoke_2`, smoke at `smoke_1`.
- A walkway with railing and ladder at the beam's pivot.

## Weight Tower, 6 x 6 x 24, stage 3
Takes force east, gives it west. A huge stone rises and sinks.
- A slender open tower of four carved stone piers below (to z 5) and forged lattice above in pointed bays, twisting nothing, crowned with a clockmaker's gable: a great dial that shows how high the weight hangs.
- The weight: a cylinder or eight-sided drum of dressed stones, bound in iron, about 2.6 wide and 3 high, on guide rails, hanging on four chains over two wheels at the top, wound on a grooved drum at the foot. Node `weight` of kind `level`, rise about 14.
- Between feed and drive a set of planet wheels in a cage: one sees feed and drive turn and the ratchet click.

## Rock Oil Well, 10 x 12 x 20, stage 3
Force west and east. Out: pipe (-2.5, 6, 2.5) north. Stands over a seep in the middle.
- A tall slender derrick of oak and iron with a bell-shaped curve, pointed arches in its lowest bay, crown wheels at the top, 20 high.
- A walking beam with a carved round head and a chain to the pump rod, a counterweight like a bronze clock weight, crank and two wheels driven from the shaft. One stroke in 3 turns.
- Well head: bronze stuffing box, a lead-lined settling box, pipe up to the opening. Dark drips, soot.

## Oil Fire Engine, 18 x 18 x 20, stage 3
In: oil by pipe (-4.5, -9, 2.5). Out: shaft west (-9, 0, 1.5).
- Two beams side by side that push one great wheel in turn (a quarter turn apart), twin cylinders of bronze, a round burner house in the middle of the south with a ring of flames under two tall copper boilers, twin slim stacks. Stained glass is not there yet (stage 4), but carved stone and bronze are.
- One round of the great wheel in 2 turns.

## Great Cistern, 14 x 14 x 12, stage 3, 30,000 l
In: pipe (-3.5, -7, 2.5). Out: (-3.5, 7, 2.5).
- A water castle: an eight-sided vessel of lead panels with cast roses in a ring of carved flying buttresses, a gallery at the top, a pointed lead roof with a lantern. A row of lancet glasses in a spiral or on one side shows how full it is. Family of the cistern, but a building.

## Blackfire Engine, 30 x 42 x 40, stage 4
In: black cakes by belt (0, -21), water by pipe (-7.5, -21, 2.5). Out: shaft west (-15, 0, 1.5), clinker by belt (0, 21).
- A cathedral of force: nave and aisles of slender ribs, open sides, four great beams in the aisles that push in turn on one crankshaft across the nave, a blue-white fire in a round choir in the south, clinker falling out below to a belt along the nave to the north. Two slender towers with stacks flank it, stained glass and gilded metal of stage 4 in the west rose window, which is a dial of the engine's speed.
- One round of the crankshaft in 4 turns.

## From the depth design (first rough concepts)
- Ore washer (6 x 12 x 6 m): a slatted oak drum turns half under water in a stone tank; line shaft and toothed hoop show the drive, mud settles in a pit beside it.
- Rendering vat (6 x 6 x 8 m): riveted iron cauldron in a round brick firebox, stirred from above through a standing shaft and bevel wheels.
- Millpond wheel (12 x 15 x 9 m): raised stone pond on pointed arches; its depth and the sluice gate show how much is saved, the gate lets it down on to the wheel.
- Deep shaft (9 x 9 x 18 m): oak headframe over a ringed pit, winding drum and two sheaves lift the cage, a pump takes the water out.
