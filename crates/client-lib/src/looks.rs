//! Which of its looks a machine shows, in the words of `states` in its model: how far a batch
//! is, how warm an oven has become, whether a neighbour heats it, what it was set to make.
//! A model that doesn't know the word stays as it is.

use ff_client_core::{MachineState, MachineView, NearMachine};
use ff_content::{Content, MachineId, RecipeId};

/// `before`: the word it had, so that it doesn't flicker around a border. `view` is asked only
/// for the few machines that need more than what is told of everything nearby.
pub(crate) fn look(
    content: &Content,
    id: MachineId,
    m: &NearMachine,
    before: Option<&str>,
    view: impl FnOnce() -> Option<MachineView>,
) -> Option<&'static str> {
    let kind = content.machine(id)?;
    if kind.warms.is_some() {
        return Some(warm(view()?.warm_pct.unwrap_or(0), before));
    }
    if let Some(from) = &kind.neighbours {
        // A raid can make it a little faster too, but not by as much as one furnace.
        return Some(if u32::from(view()?.aid.speed) >= from.speed_pct { "heated" } else { "alone" });
    }
    match kind.id.as_str() {
        "charcoal_clamp" => Some(burnt(m)),
        "glasshouse" => Some(grown(m)),
        "weathering_yard" => Some(laid_out(content, m)),
        "fractionating_tower" | "pattern_loom" => {
            let recipe = RecipeId(u16::try_from(m.recipe).ok()?);
            // A loom goes through the pattern it was set to, a tower opens one of its taps.
            let pattern = view()?.pattern;
            let at = if pattern.is_empty() {
                let all = content.recipes.iter().enumerate().filter(|(_, r)| r.machines.contains(&id));
                all.map(|(n, _)| n).position(|n| n == usize::from(recipe.0))
            } else {
                pattern.iter().position(|r| *r == recipe)
            };
            ["first", "second", "third"].get(at?).copied()
        }
        _ => None,
    }
}

fn warm(pct: u8, before: Option<&str>) -> &'static str {
    // It becomes cooler only a little below where it became warmer.
    let least = |word: &str, up: u8| if before == Some(word) { up - 5 } else { up };
    let hot = least("hot", 90);
    let mild = if before == Some("hot") { 33 } else { least("warm", 33) };
    match pct {
        p if p >= hot => "hot",
        p if p >= mild => "warm",
        _ => "cold",
    }
}

/// The clamp is opened when the batch is nearly done, and stays open until it is carried out.
fn burnt(m: &NearMachine) -> &'static str {
    let is = |state: MachineState| m.state == state as u32;
    match m.progress {
        1000.. => "drawn",
        0.. if !is(MachineState::Runs) && !is(MachineState::Slowed) => "banked",
        875.. => "drawn",
        0.. => "burning",
        _ => "banked",
    }
}

/// Without power plants stand still, but they don't vanish.
fn grown(m: &NearMachine) -> &'static str {
    match m.progress {
        667.. => "grown",
        250.. => "sprouting",
        _ => "bare",
    }
}

/// What lies in the yard's beds. Its looks have the names of the recipes.
fn laid_out(content: &Content, m: &NearMachine) -> &'static str {
    const GOODS: [&str; 6] = ["bog_oak", "hone_stone", "fullers_earth", "sun_linen", "knee_timber", "cold_set_steel"];
    let recipe = u16::try_from(m.recipe).ok().and_then(|r| content.recipe(RecipeId(r)));
    // The beds stay empty until there is something to lay in them.
    let recipe = recipe.filter(|_| m.progress >= 0);
    GOODS.into_iter().find(|g| recipe.is_some_and(|r| r.id == *g)).unwrap_or("bare")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(state: MachineState, progress: i32) -> NearMachine {
        NearMachine { entity: 1, state: state as u32, progress, power: 100, recipe: -1, first_store: 0, store_count: 0 }
    }

    #[test]
    fn a_clamp_burns_and_is_opened_at_the_end() {
        use MachineState::{OutputFull, Runs, SwitchedOff, WaitsForInput};
        let of = |state, progress| burnt(&near(state, progress));
        assert_eq!(of(WaitsForInput, -1), "banked");
        assert_eq!([0, 874, 875, 999].map(|p| of(Runs, p)), ["burning", "burning", "drawn", "drawn"]);
        assert_eq!(of(OutputFull, 1000), "drawn");
        assert_eq!(of(SwitchedOff, 900), "banked");
    }

    /// Every good of the yard has a look of its own, so a new one is not forgotten.
    #[test]
    fn a_yard_shows_what_lies_in_it() {
        let content = ff_client_core::content().unwrap();
        let yard = content.find_machine("weathering_yard").unwrap();
        let mut seen = 0;
        for (n, r) in content.recipes.iter().enumerate().filter(|(_, r)| r.machines.contains(&yard)) {
            let at = |progress| NearMachine { recipe: n as i32, ..near(MachineState::Runs, progress) };
            assert_eq!((laid_out(&content, &at(0)), laid_out(&content, &at(-1))), (r.id.as_str(), "bare"));
            seen += 1;
        }
        assert_eq!(seen, 6);
    }

    #[test]
    fn beds_become_green_in_steps() {
        let of = |progress| grown(&near(MachineState::Runs, progress));
        assert_eq!([-1, 0, 249].map(of), ["bare"; 3]);
        assert_eq!([250, 666].map(of), ["sprouting"; 2]);
        assert_eq!([667, 1000].map(of), ["grown"; 2]);
    }

    #[test]
    fn an_oven_glows_by_its_warmth_and_does_not_flicker() {
        assert_eq!([0, 32, 33, 89, 90, 100].map(|p| warm(p, None)), ["cold", "cold", "warm", "warm", "hot", "hot"]);
        assert_eq!((warm(86, Some("hot")), warm(84, Some("hot")), warm(86, Some("warm"))), ("hot", "warm", "warm"));
        assert_eq!((warm(29, Some("warm")), warm(27, Some("warm")), warm(29, Some("cold"))), ("warm", "cold", "cold"));
    }
}
