# Machines of stages 1 and 2: sizes, ports and part slots

Made by `guide.py`. The same list as data: `extra/machines_1_2.json`.

Sizes and positions are in cm: x east, y up, z north, measured from the middle of the machine's floor. Goods come in on the south side and leave on the north side; turning force comes in on the west or the east side and passes through, so one shaft can drive a row of machines. Every opening sits on a 50 cm grid. Parts that need a supply add an opening on the east side.

## Work Bench (`work_bench`)

special, stage 1, 200 wide, 100 high, 100 deep.


## Clay Hearth (`clay_hearth`)

special, stage 1, 200 wide, 150 high, 200 deep.


## Camp Chest (`camp_chest`)

storage, stage 1, 100 wide, 100 high, 100 deep.


## Smelting Hearth (`hearth`)

crafter, stage 1, 600 wide, 700 high, 500 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -250 | south |
| belt_out_1 | belt | out | 0, 100, 250 | north |
| drive | shaft | in | -300, 150, 0 | west |
| drive_2 | shaft | in | 300, 150, 0 | east |

- Slot **tool**, on the plain machine: thick_lining, strong_draught, hot_mantle, star_grinder
- Slot **drive**, from tier 1 (Geared Smelting Hearth): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Smelting Hearth): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Smelting Hearth (key part workshop_heart), Pumped Smelting Hearth (key part pumped_heart), Striking Smelting Hearth (key part striking_heart), Star Smelting Hearth (key part star_heart)

## Shaping Bench (`shaping_bench`)

crafter, stage 1, 500 wide, 500 high, 700 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -350 | south |
| belt_out_1 | belt | out | 0, 100, 350 | north |
| drive | shaft | in | -250, 150, 0 | west |
| drive_2 | shaft | in | 250, 150, 0 | east |

- Slot **tool**, on the plain machine: broad_cutter, fine_cutter, master_cutter, star_grinder
- Slot **drive**, from tier 1 (Geared Shaping Bench): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Shaping Bench): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Shaping Bench (key part workshop_heart), Pumped Shaping Bench (key part pumped_heart), Striking Shaping Bench (key part striking_heart), Star Shaping Bench (key part star_heart)

## Trip Mill (`mill`)

crafter, stage 1, 700 wide, 800 high, 700 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -350 | south |
| belt_out_1 | belt | out | -200, 100, 350 | north |
| belt_out_2 | belt | out | 200, 100, 350 | north |
| drive | shaft | in | -350, 150, 0 | west |
| drive_2 | shaft | in | 350, 150, 0 | east |

- Slot **tool**, on the plain machine: broad_cutter, fine_cutter, catch_tray, lean_tray, master_cutter, star_grinder
- Slot **drive**, from tier 1 (Geared Trip Mill): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Trip Mill): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Trip Mill (key part workshop_heart), Pumped Trip Mill (key part pumped_heart), Striking Trip Mill (key part striking_heart), Star Trip Mill (key part star_heart)

## Draught Kiln (`kiln`)

crafter, stage 1, 600 wide, 900 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -150, 100, -300 | south |
| belt_in_2 | belt | in | 150, 100, -300 | south |
| belt_out_1 | belt | out | 0, 100, 300 | north |
| pipe_out_1 | pipe | out | -150, 250, 300 | north |
| drive | shaft | in | -300, 150, 0 | west |
| drive_2 | shaft | in | 300, 150, 0 | east |

- Slot **tool**, on the plain machine: thick_lining, strong_draught, catch_tray, lean_tray, hot_mantle, star_grinder
- Slot **drive**, from tier 1 (Geared Draught Kiln): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Draught Kiln): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Draught Kiln (key part workshop_heart), Pumped Draught Kiln (key part pumped_heart), Striking Draught Kiln (key part striking_heart), Star Draught Kiln (key part star_heart)

## Joiner's Bench (`joiner_bench`)

crafter, stage 1, 900 wide, 600 high, 1000 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -250, 100, -500 | south |
| belt_in_2 | belt | in | 250, 100, -500 | south |
| belt_out_1 | belt | out | 0, 100, 500 | north |
| drive | shaft | in | -450, 150, 0 | west |
| drive_2 | shaft | in | 450, 150, 0 | east |

- Slot **tool**, on the plain machine: broad_cutter, fine_cutter, master_cutter, star_grinder
- Slot **drive**, from tier 1 (Geared Joiner's Bench): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Joiner's Bench): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Joiner's Bench (key part workshop_heart), Pumped Joiner's Bench (key part pumped_heart), Striking Joiner's Bench (key part striking_heart), Star Joiner's Bench (key part star_heart)

## Weaving Shed (`weaving_shed`)

crafter, stage 1, 900 wide, 700 high, 1200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -250, 100, -600 | south |
| belt_in_2 | belt | in | 250, 100, -600 | south |
| belt_out_1 | belt | out | 0, 100, 600 | north |
| drive | shaft | in | -450, 150, 0 | west |
| drive_2 | shaft | in | 450, 150, 0 | east |

- Slot **tool**, on the plain machine: broad_cutter, fine_cutter, master_cutter, star_grinder
- Slot **drive**, from tier 1 (Geared Weaving Shed): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Weaving Shed): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Weaving Shed (key part workshop_heart), Pumped Weaving Shed (key part pumped_heart), Striking Weaving Shed (key part striking_heart), Star Weaving Shed (key part star_heart)

## Charcoal Clamp (`charcoal_clamp`)

crafter, stage 1, 900 wide, 500 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -250, 100, -450 | south |
| belt_in_2 | belt | in | 250, 100, -450 | south |
| belt_out_1 | belt | out | 0, 100, 450 | north |

- Better tiers: Geared Charcoal Clamp (key part workshop_heart), Pumped Charcoal Clamp (key part pumped_heart), Striking Charcoal Clamp (key part striking_heart), Star Charcoal Clamp (key part star_heart)

## Timber Mine Head (`mine_head_1`)

extractor, stage 1, 700 wide, 900 high, 700 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_out_1 | belt | out | 0, 100, 350 | north |
| drive | shaft | in | -350, 150, 0 | west |
| drive_2 | shaft | in | 350, 150, 0 | east |

- Slot **tool**, on the plain machine: strong_yoke, light_yoke
- Slot **drive**, from tier 1 (Geared Timber Mine Head): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Timber Mine Head): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Timber Mine Head (key part workshop_heart), Pumped Timber Mine Head (key part pumped_heart), Striking Timber Mine Head (key part striking_heart), Star Timber Mine Head (key part star_heart)

## Forester's Lodge (`foresters_lodge`)

extractor, stage 1, 900 wide, 600 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_out_1 | belt | out | 0, 100, 450 | north |
| drive | shaft | in | -450, 150, 0 | west |
| drive_2 | shaft | in | 450, 150, 0 | east |

- Slot **tool**, on the plain machine: strong_yoke, light_yoke
- Slot **drive**, from tier 1 (Geared Forester's Lodge): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Forester's Lodge): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Forester's Lodge (key part workshop_heart), Pumped Forester's Lodge (key part pumped_heart), Striking Forester's Lodge (key part striking_heart), Star Forester's Lodge (key part star_heart)

## Farmstead (`farmstead`)

extractor, stage 1, 1200 wide, 600 high, 1200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_out_1 | belt | out | 0, 100, 600 | north |
| drive | shaft | in | -600, 150, 0 | west |
| drive_2 | shaft | in | 600, 150, 0 | east |

- Slot **tool**, on the plain machine: strong_yoke, light_yoke
- Slot **drive**, from tier 1 (Geared Farmstead): brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 2 (Pumped Farmstead): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Geared Farmstead (key part workshop_heart), Pumped Farmstead (key part pumped_heart), Striking Farmstead (key part striking_heart), Star Farmstead (key part star_heart)

## Garden Plot (`garden_plot`)

crafter, stage 1, 600 wide, 200 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -150, 100, -300 | south |
| belt_in_2 | belt | in | 150, 100, -300 | south |
| belt_out_1 | belt | out | 0, 100, 300 | north |

- Better tiers: Geared Garden Plot (key part workshop_heart), Pumped Garden Plot (key part pumped_heart), Striking Garden Plot (key part striking_heart), Star Garden Plot (key part star_heart)

## Horse Mill (`horse_mill`)

generator, stage 1, 1000 wide, 500 high, 1000 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -500 | south |
| drive | shaft | out | -500, 150, 0 | west |

- Slot **works**, on the plain machine: choke_plate, forced_draught

## Hand Crank (`hand_crank`)

generator, stage 1, 200 wide, 200 high, 200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| drive | shaft | out | -100, 100, 0 | west |


## Wood Fire Engine (`wood_engine`)

generator, stage 1, 500 wide, 500 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -300 | south |
| drive | shaft | out | -250, 150, 0 | west |

- Slot **works**, on the plain machine: choke_plate, forced_draught

## Water Wheel (`water_wheel`)

generator, stage 1, 300 wide, 900 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| drive | shaft | out | -150, 150, 0 | west |


## Goods Chest (`chest`)

storage, stage 1, 300 wide, 300 high, 300 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -150 | south |
| belt_out_1 | belt | out | 0, 100, 150 | north |


## Trencher Table (`trencher_table`)

storage, stage 1, 200 wide, 200 high, 200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -100 | south |


## Storehouse (`storehouse`)

storage, stage 1, 600 wide, 600 high, 1000 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -150, 100, -500 | south |
| belt_in_2 | belt | in | 150, 100, -500 | south |
| belt_out_1 | belt | out | -150, 100, 500 | north |
| belt_out_2 | belt | out | 150, 100, 500 | north |


## Market Hall (`market_hall`)

special, stage 1, 1600 wide, 1200 high, 1300 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -650 | south |
| drive | shaft | in | -800, 150, 0 | west |
| drive_2 | shaft | in | 800, 150, 0 | east |


## Stud Fold (`stud_fold`)

storage, stage 1, 600 wide, 200 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -300 | south |


## Wall Store (`wall_store`)

storage, stage 1, 400 wide, 400 high, 400 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -100, 100, -200 | south |
| belt_in_2 | belt | in | 100, 100, -200 | south |


## Keepsake House (`keepsake_house`)

storage, stage 1, 600 wide, 700 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -150, 100, -300 | south |
| belt_in_2 | belt | in | 150, 100, -300 | south |


## Expedition Gate (`expedition_gate`)

special, stage 1, 600 wide, 600 high, 300 deep.


## Tunnel Oven (`tunnel_oven`)

crafter, stage 2, 700 wide, 700 high, 1800 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -200, 100, -900 | south |
| belt_in_2 | belt | in | 200, 100, -900 | south |
| belt_out_1 | belt | out | 0, 100, 900 | north |
| pipe_out_1 | pipe | out | -200, 250, 900 | north |
| drive | shaft | in | -350, 150, 0 | west |
| drive_2 | shaft | in | 350, 150, 0 | east |

- Slot **tool**, on the plain machine: thick_lining, strong_draught, hot_mantle, star_grinder
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Tunnel Oven): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Tunnel Oven (key part pumped_heart), Striking Tunnel Oven (key part striking_heart), Star Tunnel Oven (key part star_heart)

## Waste-Heat Forge (`waste_heat_forge`)

crafter, stage 2, 600 wide, 600 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -150, 100, -300 | south |
| belt_in_2 | belt | in | 150, 100, -300 | south |
| belt_out_1 | belt | out | 0, 100, 300 | north |
| drive | shaft | in | -300, 150, 0 | west |
| drive_2 | shaft | in | 300, 150, 0 | east |

- Slot **tool**, on the plain machine: broad_cutter, fine_cutter, master_cutter, star_grinder
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Waste-Heat Forge): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Waste-Heat Forge (key part pumped_heart), Striking Waste-Heat Forge (key part striking_heart), Star Waste-Heat Forge (key part star_heart)

## Crucible Furnace (`crucible`)

crafter, stage 2, 1100 wide, 1200 high, 1100 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -350, 100, -550 | south |
| belt_in_2 | belt | in | 0, 100, -550 | south |
| belt_in_3 | belt | in | 350, 100, -550 | south |
| belt_out_1 | belt | out | -300, 100, 550 | north |
| belt_out_2 | belt | out | 300, 100, 550 | north |
| drive | shaft | in | -550, 150, 0 | west |
| drive_2 | shaft | in | 550, 150, 0 | east |

- Slot **tool**, on the plain machine: thick_lining, strong_draught, catch_tray, lean_tray, hot_mantle, star_grinder
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Crucible Furnace): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Crucible Furnace (key part pumped_heart), Striking Crucible Furnace (key part striking_heart), Star Crucible Furnace (key part star_heart)

## Boiling Vat (`boiling_vat`)

crafter, stage 2, 900 wide, 1100 high, 1600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -250, 100, -800 | south |
| belt_in_2 | belt | in | 250, 100, -800 | south |
| pipe_in_1 | pipe | in | -250, 250, -800 | south |
| belt_out_1 | belt | out | 0, 100, 800 | north |
| pipe_out_1 | pipe | out | -250, 250, 800 | north |
| drive | shaft | in | -450, 150, 0 | west |
| drive_2 | shaft | in | 450, 150, 0 | east |

- Slot **tool**, on the plain machine: fine_sieve, quick_paddle, catch_tray, lean_tray, cooling_coil, star_grinder
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Boiling Vat): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Boiling Vat (key part pumped_heart), Striking Boiling Vat (key part striking_heart), Star Boiling Vat (key part star_heart)

## Cooper's Filling House (`cooperage`)

crafter, stage 2, 700 wide, 600 high, 1100 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -550 | south |
| pipe_in_1 | pipe | in | -200, 250, -550 | south |
| belt_out_1 | belt | out | 0, 100, 550 | north |
| pipe_out_1 | pipe | out | -200, 250, 550 | north |
| drive | shaft | in | -350, 150, 0 | west |
| drive_2 | shaft | in | 350, 150, 0 | east |

- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Cooper's Filling House): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Cooper's Filling House (key part pumped_heart), Striking Cooper's Filling House (key part striking_heart), Star Cooper's Filling House (key part star_heart)

## Ore Washer (`ore_washer`)

crafter, stage 2, 800 wide, 600 high, 1200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -600 | south |
| pipe_in_1 | pipe | in | -200, 250, -600 | south |
| belt_out_1 | belt | out | -200, 100, 600 | north |
| belt_out_2 | belt | out | 200, 100, 600 | north |
| drive | shaft | in | -400, 150, 0 | west |
| drive_2 | shaft | in | 400, 150, 0 | east |

- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Ore Washer): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Ore Washer (key part pumped_heart), Striking Ore Washer (key part striking_heart), Star Ore Washer (key part star_heart)

## Weathering Yard (`weathering_yard`)

crafter, stage 2, 1200 wide, 500 high, 1200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -600 | south |
| pipe_in_1 | pipe | in | -300, 250, -600 | south |
| belt_out_1 | belt | out | 0, 100, 600 | north |

- Better tiers: Pumped Weathering Yard (key part pumped_heart), Striking Weathering Yard (key part striking_heart), Star Weathering Yard (key part star_heart)

## Rendering Vat (`rendering_vat`)

crafter, stage 2, 600 wide, 700 high, 700 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -350 | south |
| pipe_in_1 | pipe | in | -250, 250, -350 | south |
| pipe_in_2 | pipe | in | 100, 250, -350 | south |
| belt_out_1 | belt | out | 0, 100, 350 | north |
| pipe_out_1 | pipe | out | -150, 250, 350 | north |
| drive | shaft | in | -300, 150, 0 | west |
| drive_2 | shaft | in | 300, 150, 0 | east |

- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Rendering Vat): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Rendering Vat (key part pumped_heart), Striking Rendering Vat (key part striking_heart), Star Rendering Vat (key part star_heart)

## Grand Workshop (`grand_workshop`)

crafter, stage 2, 2200 wide, 1000 high, 1600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -850, 100, -800 | south |
| belt_in_2 | belt | in | -300, 100, -800 | south |
| belt_in_3 | belt | in | 300, 100, -800 | south |
| belt_in_4 | belt | in | 850, 100, -800 | south |
| pipe_in_1 | pipe | in | -550, 250, -800 | south |
| belt_out_1 | belt | out | 0, 100, 800 | north |
| drive | shaft | in | -1100, 150, 0 | west |
| drive_2 | shaft | in | 1100, 150, 0 | east |

- Slot **tool**, on the plain machine: broad_cutter, fine_cutter, master_cutter, star_grinder
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Grand Workshop): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Grand Workshop (key part pumped_heart), Striking Grand Workshop (key part striking_heart), Star Grand Workshop (key part star_heart)

## Winch Mine Head (`mine_head_2`)

extractor, stage 2, 700 wide, 1200 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_out_1 | belt | out | 0, 100, 450 | north |
| drive | shaft | in | -350, 150, 0 | west |
| drive_2 | shaft | in | 350, 150, 0 | east |

- Slot **tool**, on the plain machine: strong_yoke, light_yoke
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Winch Mine Head): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Winch Mine Head (key part pumped_heart), Striking Winch Mine Head (key part striking_heart), Star Winch Mine Head (key part star_heart)

## Bedded Field (`seed_field`)

crafter, stage 2, 1200 wide, 300 high, 1200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -300, 100, -600 | south |
| belt_in_2 | belt | in | 300, 100, -600 | south |
| pipe_in_1 | pipe | in | -300, 250, -600 | south |
| belt_out_1 | belt | out | 0, 100, 600 | north |
| drive | shaft | in | -600, 150, 0 | west |
| drive_2 | shaft | in | 600, 150, 0 | east |

- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Bedded Field): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Bedded Field (key part pumped_heart), Striking Bedded Field (key part striking_heart), Star Bedded Field (key part star_heart)

## Copper Kitchen (`kitchen`)

crafter, stage 2, 900 wide, 600 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -300, 100, -450 | south |
| belt_in_2 | belt | in | 0, 100, -450 | south |
| belt_in_3 | belt | in | 300, 100, -450 | south |
| pipe_in_1 | pipe | in | -250, 250, -450 | south |
| belt_out_1 | belt | out | -250, 100, 450 | north |
| belt_out_2 | belt | out | 250, 100, 450 | north |
| drive | shaft | in | -450, 150, 0 | west |
| drive_2 | shaft | in | 450, 150, 0 | east |

- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Copper Kitchen): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Copper Kitchen (key part pumped_heart), Striking Copper Kitchen (key part striking_heart), Star Copper Kitchen (key part star_heart)

## Stock Pen (`stock_pen`)

crafter, stage 2, 900 wide, 500 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -450 | south |
| belt_out_1 | belt | out | -250, 100, 450 | north |
| belt_out_2 | belt | out | 250, 100, 450 | north |
| drive | shaft | in | -450, 150, 0 | west |
| drive_2 | shaft | in | 450, 150, 0 | east |

- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Stock Pen): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Stock Pen (key part pumped_heart), Striking Stock Pen (key part striking_heart), Star Stock Pen (key part star_heart)

## Pasture Yard (`pasture`)

extractor, stage 2, 1600 wide, 500 high, 1600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_out_1 | belt | out | 0, 100, 800 | north |
| drive | shaft | in | -800, 150, 0 | west |
| drive_2 | shaft | in | 800, 150, 0 | east |

- Slot **tool**, on the plain machine: strong_yoke, light_yoke
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Pasture Yard): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Pasture Yard (key part pumped_heart), Striking Pasture Yard (key part striking_heart), Star Pasture Yard (key part star_heart)

## Water Intake (`water_intake`)

extractor, stage 2, 1000 wide, 800 high, 1000 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| pipe_out_1 | pipe | out | -250, 250, 500 | north |
| drive | shaft | in | -500, 150, 0 | west |
| drive_2 | shaft | in | 500, 150, 0 | east |

- Slot **tool**, on the plain machine: strong_yoke, light_yoke
- Slot **drive**, on the plain machine: brisk_gears, patient_gears, greased_drive, racing_gears, jewelled_drive
- Slot **mount**, from tier 1 (Pumped Water Intake): stone_bed, locked_hub, open_hub, deep_hopper, hub_bell
- Better tiers: Pumped Water Intake (key part pumped_heart), Striking Water Intake (key part striking_heart), Star Water Intake (key part star_heart)

## Windmill (`windmill`)

generator, stage 2, 1200 wide, 2600 high, 1200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| drive | shaft | out | -600, 150, 0 | west |

- Slot **works**, on the plain machine: storm_sails, reefed_sails

## Coal Fire Engine (`coal_engine`)

generator, stage 2, 1000 wide, 1800 high, 2400 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -1200 | south |
| pipe_in_1 | pipe | in | -250, 250, -1200 | south |
| drive | shaft | out | -500, 150, 0 | west |

- Slot **works**, on the plain machine: choke_plate, forced_draught
- Better tiers: Pumped Coal Fire Engine, Striking Coal Fire Engine, Star Coal Fire Engine

## Cistern (`cistern`)

storage, stage 2, 600 wide, 600 high, 600 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| pipe_in_1 | pipe | in | -150, 250, -300 | south |
| pipe_out_1 | pipe | out | -150, 250, 300 | north |


## Flywheel (`flywheel`)

power_storage, stage 2, 300 wide, 300 high, 200 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| feed | shaft | in | 150, 150, 0 | east |
| drive | shaft | out | -150, 150, 0 | west |


## Millpond Wheel (`millpond_wheel`)

power_storage, stage 2, 400 wide, 900 high, 900 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| feed | shaft | in | 200, 150, 0 | east |
| drive | shaft | out | -200, 150, 0 | west |


## Cart Yard (`cart_stop`)

storage, stage 2, 1100 wide, 600 high, 1700 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | 0, 100, -850 | south |
| belt_out_1 | belt | out | 0, 100, 850 | north |


## Blending Vat (`blending_vat`)

storage, stage 2, 700 wide, 900 high, 700 deep.

| Port | Kind | Flow | Position x, y, z | Faces |
|---|---|---|---|---|
| belt_in_1 | belt | in | -200, 100, -350 | south |
| belt_in_2 | belt | in | 200, 100, -350 | south |

