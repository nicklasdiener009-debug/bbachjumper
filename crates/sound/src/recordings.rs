//! Written by `source/recordings.py`: do not edit.

/// The recorded takes of each sound that has them.
#[rustfmt::skip]
pub(crate) const RECORDINGS: &[(&str, &[&[u8]])] = &[
    ("bird", &[
        include_bytes!("../data/recordings/bird_1.wav"),
        include_bytes!("../data/recordings/bird_2.wav"),
        include_bytes!("../data/recordings/bird_3.wav"),
        include_bytes!("../data/recordings/bird_4.wav"),
        include_bytes!("../data/recordings/bird_5.wav"),
        include_bytes!("../data/recordings/bird_6.wav"),
        include_bytes!("../data/recordings/bird_7.wav"),
        include_bytes!("../data/recordings/bird_8.wav"),
    ]),
    ("thrush", &[
        include_bytes!("../data/recordings/thrush_1.wav"),
        include_bytes!("../data/recordings/thrush_2.wav"),
        include_bytes!("../data/recordings/thrush_3.wav"),
        include_bytes!("../data/recordings/thrush_4.wav"),
    ]),
    ("finch", &[
        include_bytes!("../data/recordings/finch_1.wav"),
        include_bytes!("../data/recordings/finch_2.wav"),
        include_bytes!("../data/recordings/finch_3.wav"),
        include_bytes!("../data/recordings/finch_4.wav"),
    ]),
    ("lark", &[
        include_bytes!("../data/recordings/lark_1.wav"),
        include_bytes!("../data/recordings/lark_2.wav"),
        include_bytes!("../data/recordings/lark_3.wav"),
    ]),
    ("raven", &[
        include_bytes!("../data/recordings/raven_1.wav"),
        include_bytes!("../data/recordings/raven_2.wav"),
        include_bytes!("../data/recordings/raven_3.wav"),
        include_bytes!("../data/recordings/raven_4.wav"),
    ]),
    ("hound_bark", &[
        include_bytes!("../data/recordings/hound_bark_1.wav"),
        include_bytes!("../data/recordings/hound_bark_2.wav"),
        include_bytes!("../data/recordings/hound_bark_3.wav"),
        include_bytes!("../data/recordings/hound_bark_4.wav"),
    ]),
    ("alarm_dogs", &[
        include_bytes!("../data/recordings/alarm_dogs_1.wav"),
        include_bytes!("../data/recordings/alarm_dogs_2.wav"),
    ]),
    ("hound_snarl", &[
        include_bytes!("../data/recordings/hound_snarl_1.wav"),
        include_bytes!("../data/recordings/hound_snarl_2.wav"),
        include_bytes!("../data/recordings/hound_snarl_3.wav"),
    ]),
    ("hound_yelp", &[
        include_bytes!("../data/recordings/hound_yelp_1.wav"),
        include_bytes!("../data/recordings/hound_yelp_2.wav"),
        include_bytes!("../data/recordings/hound_yelp_3.wav"),
    ]),
    ("dog_huff", &[
        include_bytes!("../data/recordings/dog_huff_1.wav"),
        include_bytes!("../data/recordings/dog_huff_2.wav"),
    ]),
    ("wolf_growl", &[
        include_bytes!("../data/recordings/wolf_growl_1.wav"),
        include_bytes!("../data/recordings/wolf_growl_2.wav"),
        include_bytes!("../data/recordings/wolf_growl_3.wav"),
    ]),
    ("wolf_snarl", &[
        include_bytes!("../data/recordings/wolf_snarl_1.wav"),
        include_bytes!("../data/recordings/wolf_snarl_2.wav"),
    ]),
    ("wolf", &[
        include_bytes!("../data/recordings/wolf_1.wav"),
        include_bytes!("../data/recordings/wolf_2.wav"),
        include_bytes!("../data/recordings/wolf_3.wav"),
    ]),
    ("ewe_bleat", &[
        include_bytes!("../data/recordings/ewe_bleat_1.wav"),
        include_bytes!("../data/recordings/ewe_bleat_2.wav"),
        include_bytes!("../data/recordings/ewe_bleat_3.wav"),
    ]),
    ("lamb_bleat", &[
        include_bytes!("../data/recordings/lamb_bleat_1.wav"),
        include_bytes!("../data/recordings/lamb_bleat_2.wav"),
        include_bytes!("../data/recordings/lamb_bleat_3.wav"),
    ]),
];
