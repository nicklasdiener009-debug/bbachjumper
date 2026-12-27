//! Everything there is in the content, as tables for menus, ghosts and screens. Built once;
//! only what the team may use changes later, in place.

use crate::c::{FfPos, FfStack};
use crate::layout::c_structs;
use crate::texts::{Lists, Texts};
use crate::view::View;
use ff_content::{
    Amounts, Content, Flow, Form, How, MachineId, MachineKind, Port, PortKind, RecipeId, StageId, StructureId,
    TransportId, TransportKind, UnlockId,
};
use std::ffi::c_char;
use std::ptr::null;

/// `FF_MACHINE` and so on: the kinds of `ff_content`.
const RECIPE: u32 = RecipeId::KIND as u32;
const MACHINE: u32 = MachineId::KIND as u32;
const TRANSPORT: u32 = TransportId::KIND as u32;
const STRUCTURE: u32 = StructureId::KIND as u32;

/// One minute in ticks, and one tick in milliseconds.
const MINUTE: u32 = 60 * ff_base::TICKS_PER_SECOND as u32;
const TICK_MS: u32 = 1000 / ff_base::TICKS_PER_SECOND as u32;

c_structs! {
    LAYOUT

    pub struct FfOpening {
        pub carries: u32,
        pub out: u32,
        pub pos: FfPos,
        pub way: FfPos,
    }

    pub struct FfThingRef {
        pub list: u32,
        pub id: i32,
    }

    pub struct FfBuildable {
        pub list: u32,
        pub id: i32,
        pub key: *const c_char,
        pub name: *const c_char,
        pub sort: u32,
        pub unlocked: u32,
        pub stage: i32,
        pub extent: FfPos,
        pub ports: *const FfOpening,
        pub port_count: usize,
        pub cost: *const FfStack,
        pub cost_count: usize,
        pub cost_per_mm: u32,
        pub max_length_mm: u32,
        pub max_slope: u32,
        pub per_minute: u32,
        pub power_w: u32,
        pub gives_w: u32,
        pub slots: u32,
        pub health: u32,
        pub extracts: *const i32,
        pub extract_count: usize,
        pub fuels: *const FfFuel,
        pub fuel_count: usize,
    }

    pub struct FfFuel {
        pub item: i32,
        pub milliseconds: u32,
    }

    pub struct FfItem {
        pub key: *const c_char,
        pub name: *const c_char,
        pub form: u32,
        pub stack: u32,
        pub stage: i32,
        pub raw: u32,
        pub value: u32,
        pub color: u32,
    }

    pub struct FfRecipe {
        pub key: *const c_char,
        pub name: *const c_char,
        pub stage: i32,
        pub unlocked: u32,
        pub by_hand: u32,
        pub milliseconds: u32,
        pub power_w: i32,
        pub reserved: u32,
        pub machines: *const i32,
        pub machine_count: usize,
        pub inputs: *const FfStack,
        pub input_count: usize,
        pub outputs: *const FfStack,
        pub output_count: usize,
    }

    pub struct FfResource {
        pub key: *const c_char,
        pub name: *const c_char,
        pub item: i32,
        pub reserved: u32,
    }

    pub struct FfStage {
        pub key: *const c_char,
        pub name: *const c_char,
        pub order: u32,
        pub reserved: u32,
        pub delivery: *const FfStack,
        pub delivery_count: usize,
    }

    pub struct FfUnlock {
        pub key: *const c_char,
        pub name: *const c_char,
        pub stage: i32,
        pub how: u32,
        pub order: u32,
        pub state: u32,
        pub cost: *const FfStack,
        pub cost_count: usize,
        pub needs: *const i32,
        pub need_count: usize,
        pub gives: *const FfThingRef,
        pub give_count: usize,
    }

    pub struct FfCatalogue {
        pub size: u32,
        pub reserved: u32,
        pub buildables: *const FfBuildable,
        pub buildable_count: usize,
        pub items: *const FfItem,
        pub item_count: usize,
        pub recipes: *const FfRecipe,
        pub recipe_count: usize,
        pub resources: *const FfResource,
        pub resource_count: usize,
        pub stages: *const FfStage,
        pub stage_count: usize,
        pub unlocks: *const FfUnlock,
        pub unlock_count: usize,
    }
}

/// Holds what an `FfCatalogue` points to.
pub struct Catalogue {
    _keep: Keep,
    buildables: Vec<FfBuildable>,
    _items: Vec<FfItem>,
    recipes: Vec<FfRecipe>,
    _resources: Vec<FfResource>,
    _stages: Vec<FfStage>,
    unlocks: Vec<FfUnlock>,
    /// `View::learned` when `unlocked` and `state` were filled in.
    learned: Option<u64>,
    pub face: FfCatalogue,
}

#[derive(Default)]
struct Keep {
    texts: Texts,
    stacks: Lists<FfStack>,
    numbers: Lists<i32>,
    ports: Lists<FfOpening>,
    refs: Lists<FfThingRef>,
    fuels: Lists<FfFuel>,
}

impl Keep {
    fn amounts(&mut self, list: &Amounts) -> (*const FfStack, usize) {
        self.stacks.keep(list.iter().map(|(item, amount)| FfStack { item: item.0.into(), amount: *amount }))
    }
    fn openings(&mut self, list: &[Port]) -> (*const FfOpening, usize) {
        let carries = |kind| match kind {
            PortKind::Belt => 1,
            PortKind::Pipe => 2,
            PortKind::Shaft => 3,
        };
        self.ports.keep(list.iter().map(|p| FfOpening {
            carries: carries(p.kind),
            out: match p.flow {
                Flow::In => 0,
                Flow::Out => 1,
                Flow::Both => 2,
            },
            pos: (&p.pos).into(),
            way: (&p.out).into(),
        }))
    }
}

fn number(stage: StageId) -> i32 {
    stage.0.into()
}

fn machine_sort(kind: MachineKind) -> u32 {
    use MachineKind::*;
    match kind {
        Extractor => 1,
        Crafter => 2,
        Generator => 3,
        Storage => 4,
        PowerStorage => 5,
        Special => 6,
    }
}

fn transport_sort(kind: TransportKind) -> u32 {
    use TransportKind::*;
    match kind {
        Belt => 11,
        Lift => 12,
        Splitter => 13,
        Merger => 14,
        Sorter => 15,
        Pipe => 16,
        Pump => 17,
        Shaft => 18,
        Gearbox => 19,
        Cart => 20,
        Rail => 21,
        Boat => 22,
        Mount => 23,
        HandCart => 24,
        PipeCross => 25,
        Post => 26,
        Clutch => 27,
        Skiff => 28,
        Hound => 29,
        Lever => 41,
        Sensor => 42,
        Gate => 43,
        SteamWagon => 30,
        Airship => 31,
    }
}

const STRUCTURE_SORT: u32 = 32;

fn buildables(c: &Content, keep: &mut Keep) -> Vec<FfBuildable> {
    let blank = || FfBuildable {
        list: 0,
        id: 0,
        key: null(),
        name: null(),
        sort: 0,
        unlocked: 0,
        stage: 0,
        extent: FfPos::default(),
        ports: null(),
        port_count: 0,
        cost: null(),
        cost_count: 0,
        cost_per_mm: 0,
        max_length_mm: 0,
        max_slope: 0,
        per_minute: 0,
        power_w: 0,
        gives_w: 0,
        slots: 0,
        health: 0,
        extracts: null(),
        extract_count: 0,
        fuels: null(),
        fuel_count: 0,
    };
    let mut all = vec![];
    for (id, m) in (0u16..).zip(&c.machines) {
        let (ports, port_count) = keep.openings(&m.ports);
        let (cost, cost_count) = keep.amounts(&m.build_cost);
        let (extracts, extract_count) = keep.numbers.keep(m.extracts.iter().map(|r| r.0.into()));
        let fuel = |f: &ff_content::Fuel| FfFuel { item: f.item.0.into(), milliseconds: f.ticks * TICK_MS };
        let (fuels, fuel_count) = keep.fuels.keep(m.fuels.iter().map(fuel));
        all.push(FfBuildable {
            list: MACHINE,
            id: id.into(),
            key: keep.texts.keep(&m.id),
            name: keep.texts.keep(c.title("machines", id)),
            sort: machine_sort(m.kind),
            stage: number(m.stage),
            extent: (&m.size).into(),
            ports,
            port_count,
            cost,
            cost_count,
            per_minute: m.extract_per_min,
            power_w: m.power_w,
            gives_w: m.generates_w,
            slots: m.slots.into(),
            extracts,
            extract_count,
            fuels,
            fuel_count,
            ..blank()
        });
    }
    for (id, t) in (0u16..).zip(&c.transports) {
        let (ports, port_count) = keep.openings(&t.ports);
        let (cost, cost_count) = keep.amounts(&t.build_cost);
        all.push(FfBuildable {
            list: TRANSPORT,
            id: id.into(),
            key: keep.texts.keep(&t.id),
            name: keep.texts.keep(c.title("transports", id)),
            sort: transport_sort(t.kind),
            stage: number(t.stage),
            extent: if port_count > 0 { (&t.size).into() } else { FfPos::default() },
            ports,
            port_count,
            cost,
            cost_count,
            cost_per_mm: t.cost_per_mm,
            max_length_mm: t.max_length_mm,
            max_slope: t.max_slope_pct,
            per_minute: MINUTE.checked_div(t.gap_ticks).unwrap_or(0),
            ..blank()
        });
    }
    for (id, s) in (0u16..).zip(&c.structures) {
        let (cost, cost_count) = keep.amounts(&s.build_cost);
        all.push(FfBuildable {
            list: STRUCTURE,
            id: id.into(),
            key: keep.texts.keep(&s.id),
            name: keep.texts.keep(c.title("structures", id)),
            sort: STRUCTURE_SORT,
            stage: number(s.stage),
            extent: (&s.size).into(),
            cost,
            cost_count,
            health: s.health,
            ..blank()
        });
    }
    all
}

impl Catalogue {
    pub fn new(c: &Content) -> Self {
        let mut keep = Keep::default();
        let buildables = buildables(c, &mut keep);
        let mut items = vec![];
        for (id, i) in (0u16..).zip(&c.items) {
            items.push(FfItem {
                key: keep.texts.keep(&i.id),
                name: keep.texts.keep(c.title("items", id)),
                form: match i.form {
                    Form::Solid => 0,
                    Form::Liquid => 1,
                    Form::Gas => 2,
                },
                stack: i.stack,
                stage: number(i.stage),
                raw: i.raw.into(),
                value: i.value,
                color: i.color,
            });
        }
        let mut recipes = vec![];
        for (id, r) in (0u16..).zip(&c.recipes) {
            let (machines, machine_count) = keep.numbers.keep(r.machines.iter().map(|m| m.0.into()));
            let (inputs, input_count) = keep.amounts(&r.inputs);
            let (outputs, output_count) = keep.amounts(&r.outputs);
            recipes.push(FfRecipe {
                key: keep.texts.keep(&r.id),
                name: keep.texts.keep(c.title("recipes", id)),
                stage: number(r.stage),
                unlocked: 0,
                by_hand: r.by_hand.into(),
                milliseconds: r.ticks * TICK_MS,
                power_w: r.power_w.map_or(-1, |w| w.try_into().unwrap_or(i32::MAX)),
                reserved: 0,
                machines,
                machine_count,
                inputs,
                input_count,
                outputs,
                output_count,
            });
        }
        let mut resources = vec![];
        for (id, r) in (0u16..).zip(&c.resources) {
            resources.push(FfResource {
                key: keep.texts.keep(&r.id),
                name: keep.texts.keep(c.title("resources", id)),
                item: r.item.0.into(),
                reserved: 0,
            });
        }
        let mut stages = vec![];
        for (id, s) in (0u16..).zip(&c.stages) {
            let (delivery, delivery_count) = keep.amounts(&s.delivery);
            stages.push(FfStage {
                key: keep.texts.keep(&s.id),
                name: keep.texts.keep(c.title("stages", id)),
                order: s.order,
                reserved: 0,
                delivery,
                delivery_count,
            });
        }
        let mut unlocks = vec![];
        for (id, u) in (0u16..).zip(&c.unlocks) {
            let (cost, cost_count) = keep.amounts(&u.cost);
            let (needs, need_count) = keep.numbers.keep(u.needs.iter().map(|n| n.0.into()));
            let all = |list: u32, ids: Vec<u16>| ids.into_iter().map(move |id| FfThingRef { list, id: id.into() });
            let gives = all(MACHINE, u.machines.iter().map(|i| i.0).collect())
                .chain(all(TRANSPORT, u.transports.iter().map(|i| i.0).collect()))
                .chain(all(STRUCTURE, u.structures.iter().map(|i| i.0).collect()))
                .chain(all(RECIPE, u.recipes.iter().map(|i| i.0).collect()));
            let (gives, give_count) = keep.refs.keep(gives);
            unlocks.push(FfUnlock {
                key: keep.texts.keep(&u.id),
                name: keep.texts.keep(c.title("unlocks", id)),
                stage: number(u.stage),
                how: match u.how {
                    How::Start => 0,
                    How::Milestone => 1,
                    How::Research => 2,
                    How::Found => 3,
                },
                order: u.order,
                state: 0,
                cost,
                cost_count,
                needs,
                need_count,
                gives,
                give_count,
            });
        }
        let face = FfCatalogue {
            size: size_of::<FfCatalogue>() as u32,
            reserved: 0,
            buildables: buildables.as_ptr(),
            buildable_count: buildables.len(),
            items: items.as_ptr(),
            item_count: items.len(),
            recipes: recipes.as_ptr(),
            recipe_count: recipes.len(),
            resources: resources.as_ptr(),
            resource_count: resources.len(),
            stages: stages.as_ptr(),
            stage_count: stages.len(),
            unlocks: unlocks.as_ptr(),
            unlock_count: unlocks.len(),
        };
        Self {
            _keep: keep,
            buildables,
            _items: items,
            recipes,
            _resources: resources,
            _stages: stages,
            unlocks,
            learned: None,
            face,
        }
    }

    /// Fills in what the team may use now. Costs nothing while that stays the same.
    pub fn refresh(&mut self, view: &View) {
        if self.learned.replace(view.learned) == Some(view.learned) {
            return;
        }
        let content = &view.content;
        let have = |u: &UnlockId| view.unlocks.as_ref().is_none_or(|all| all.contains(u));
        let everything = u32::from(view.unlocks.is_none());
        let place = |list: u32| match list {
            TRANSPORT => content.machines.len(),
            STRUCTURE => content.machines.len() + content.transports.len(),
            _ => 0,
        };
        self.buildables.iter_mut().for_each(|b| b.unlocked = everything);
        self.recipes.iter_mut().for_each(|r| r.unlocked = everything);
        let order = |s: StageId| content.stage(s).map_or(u32::MAX, |s| s.order);
        let now = order(view.progress.stage);
        for (id, u) in (0u16..).map(UnlockId).zip(&content.unlocks) {
            let Some(face) = self.unlocks.get_mut(usize::from(id.0)) else { continue };
            face.state = match () {
                _ if have(&id) => 2,
                _ if u.is_bought() && order(u.stage) <= now && u.needs.iter().all(have) => 1,
                _ => 0,
            };
            if face.state < 2 {
                continue;
            }
            for r in &u.recipes {
                self.recipes[usize::from(r.0)].unlocked = 1;
            }
            let mut give = |list, id: u16| self.buildables[place(list) + usize::from(id)].unlocked = 1;
            u.machines.iter().for_each(|i| give(MACHINE, i.0));
            u.transports.iter().for_each(|i| give(TRANSPORT, i.0));
            u.structures.iter().for_each(|i| give(STRUCTURE, i.0));
        }
    }
}
