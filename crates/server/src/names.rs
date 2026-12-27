//! Names that nobody new gets: the worst words. Whoever is already known keeps their name. The lists
//! are written shifted by 13 letters, so that nobody has to read them here.

/// Refused wherever they stand, also inside another word or with signs between the letters.
const ANYWHERE: &str = "avttre avttn snttbg shpx phag uvgyre juber encvfg";
/// Refused only as a word of their own: parts of harmless names otherwise.
const WORDS: &str = "fuvg ovgpu nffubyr anmv encr xvxr fcvp puvax snt gjng fyhg cravf intvan ergneq ubre artre xnaxre";

fn shifted(c: char) -> char {
    match c {
        'a'..='m' => (c as u8 + 13) as char,
        'n'..='z' => (c as u8 - 13) as char,
        _ => c,
    }
}

/// In small letters, with figures that are written for letters taken as those.
fn plain(c: char) -> char {
    match c.to_ascii_lowercase() {
        '0' => 'o',
        '1' => 'i',
        '3' => 'e',
        '4' | '@' => 'a',
        '5' | '$' => 's',
        '7' => 't',
        other => other,
    }
}

pub fn decent(name: &str) -> bool {
    let name: String = name.chars().map(plain).collect();
    let joined: String = name.chars().filter(|c| c.is_alphanumeric()).collect();
    let listed = |list: &str, found: &dyn Fn(&str) -> bool| {
        list.split(' ').any(|w| found(&w.chars().map(shifted).collect::<String>()))
    };
    !listed(ANYWHERE, &|bad| joined.contains(bad))
        && !listed(WORDS, &|bad| name.split(|c: char| !c.is_alphanumeric()).any(|word| word == bad))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_words_are_no_names() {
        for good in ["Ada", "Big Bo", "Grape", "Cockburn", "Dickens", "Shitake", "Player 2", "Zoë"] {
            assert!(decent(good), "{good}");
        }
        // Built from the list, so that the words stand nowhere.
        let bad = |list: &str, n: usize| list.split(' ').nth(n).unwrap().chars().map(shifted).collect::<String>();
        let spread = bad(ANYWHERE, 3).to_uppercase().chars().map(String::from).collect::<Vec<_>>().join(".");
        for name in [spread, format!("x{}x", bad(ANYWHERE, 0)), format!("Big {}", bad(WORDS, 0))] {
            assert!(!decent(&name), "{name}");
        }
    }
}
