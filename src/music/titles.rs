#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrackInfo {
    pub title: &'static str,
    pub artist: &'static str,
}

const TRACK_TITLES: &[(&str, TrackInfo)] = &[
    (
        "C6Ir95oKIzg",
        TrackInfo {
            title: "Anticipation",
            artist: "Ecliptica OST",
        },
    ),
    (
        "so2jp2gtVnk",
        TrackInfo {
            title: "Revival",
            artist: "Pseudoregalia OST",
        },
    ),
    (
        "M3S5hhvpDDg",
        TrackInfo {
            title: "Chronology, Pt. 3",
            artist: "Jean-Michel Jarre",
        },
    ),
    (
        "0-jvmh_lMXI",
        TrackInfo {
            title: "Oxygène, Pt. 6",
            artist: "Jean-Michel Jarre",
        },
    ),
    (
        "fOzvP1I5tLU",
        TrackInfo {
            title: "Checking In",
            artist: "Lena Raine",
        },
    ),
    (
        "dSpYUpBYhwA",
        TrackInfo {
            title: "North Easter",
            artist: "Cusco",
        },
    ),
    (
        "VOvAN-b2nJI",
        TrackInfo {
            title: "Nanga Parbat",
            artist: "Cusco",
        },
    ),
    (
        "v3a2d4LxeVY",
        TrackInfo {
            title: "Solar Dust Part 2",
            artist: "Lichtmond",
        },
    ),
    (
        "aNq4t6ECNW4",
        TrackInfo {
            title: "Chronology, Pt. 6",
            artist: "Jean-Michel Jarre",
        },
    ),
    (
        "Okh-AFhiMaY",
        TrackInfo {
            title: "Voices from the Past",
            artist: "Solaris",
        },
    ),
    (
        "s_n5FREXbhc",
        TrackInfo {
            title: "The Pride of Human Insects",
            artist: "Solaris",
        },
    ),
    (
        "lvPTvb5yKeo",
        TrackInfo {
            title: "Carousel",
            artist: "Happy the Man",
        },
    ),
    (
        "0OAPf23pw8g",
        TrackInfo {
            title: "Equinoxe, Pt. 7",
            artist: "Glenn Main",
        },
    ),
    (
        "zW3pe375HR0",
        TrackInfo {
            title: "White Elephant",
            artist: "Lebowski",
        },
    ),
    (
        "wPbiCNlBVZ0",
        TrackInfo {
            title: "ONE",
            artist: "Kalle Wallner",
        },
    ),
    (
        "n_Bcd9GL66s",
        TrackInfo {
            title: "The Equation",
            artist: "Arena",
        },
    ),
    (
        "ysPtBjY8o_A",
        TrackInfo {
            title: "Coalescence",
            artist: "Chris Christodoulou",
        },
    ),
    (
        "DR9fDT0T_H8",
        TrackInfo {
            title: "Volcano Rabbit & the Frog",
            artist: "Karfagen",
        },
    ),
    (
        "IYk5sZJxFtM",
        TrackInfo {
            title: "Field of Sinners",
            artist: "Arena",
        },
    ),
    (
        "AiHXaMT9x7s",
        TrackInfo {
            title: "The Legend of Elijah Shade",
            artist: "Arena",
        },
    ),
    (
        "yVXwqsJHHFA",
        TrackInfo {
            title: "You Know Her?",
            artist: "Portal 2 OST",
        },
    ),
    (
        "6lCwwTUl2d0",
        TrackInfo {
            title: "The Apparition",
            artist: "Beyond the Bridge",
        },
    ),
    (
        "1Yl9jtK8fc4",
        TrackInfo {
            title: "Chronology, Pt. 1",
            artist: "Jean-Michel Jarre",
        },
    ),
    (
        "wc1s_OhhMsc",
        TrackInfo {
            title: "World's End (with chanting)",
            artist: "Tea Common Shark",
        },
    ),
    (
        "FOrPd81RicU",
        TrackInfo {
            title: "Rules of Nature",
            artist: "Jamie Christopherson",
        },
    ),
    (
        "Sqhi0qWnftk",
        TrackInfo {
            title: "KILL YOU",
            artist: "Ecliptica OST",
        },
    ),
    (
        "UQVOQPBXiJM",
        TrackInfo {
            title: "Sloprano",
            artist: "Conker's Bad Fur Day",
        },
    ),
    (
        "5uA_RdV2_-E",
        TrackInfo {
            title: "Second Rendez-Vous",
            artist: "Glenn Main",
        },
    ),
    (
        "a2xDbnK65cc",
        TrackInfo {
            title: "RAOKIMERATERESIA",
            artist: "Xenoblade Chronicles X",
        },
    ),
    (
        "0bOUOCo6NLQ",
        TrackInfo {
            title: "Моя голова винтом",
            artist: "Kostromin",
        },
    ),
    (
        "4d6WNmJo--E",
        TrackInfo {
            title: "Lightning to Heaven",
            artist: "TETRA-FANG",
        },
    ),
    (
        "MeZ6ECW4tWk",
        TrackInfo {
            title: "嗚呼、我が浪漫の道よ",
            artist: "PelleK",
        },
    ),
    (
        "_ysPpT7-f4o",
        TrackInfo {
            title: "No Devil Lived On",
            artist: "Heaven Pierce Her",
        },
    ),
    (
        "XSwD3qXC0Do",
        TrackInfo {
            title: "Combat Cocktail",
            artist: "Consumer Softproducts",
        },
    ),
    (
        "oLhpO7cxEyI",
        TrackInfo {
            title: "Veiled Knives I",
            artist: "Go Younghwa",
        },
    ),
    (
        "tSSSxEuwvE4",
        TrackInfo {
            title: "Bride of Despair II",
            artist: "Go Younghwa",
        },
    ),
    (
        "eCf5RFjRy7M",
        TrackInfo {
            title: "Armor-Clad Faith",
            artist: "Daisuke Ishiwatari",
        },
    ),
    (
        "pvy9km7g6fw",
        TrackInfo {
            title: "Bury the Light",
            artist: "Casey Edwards",
        },
    ),
    (
        "L5q4uYj-gyg",
        TrackInfo {
            title: "Tenebre Rosso Sangue",
            artist: "Keygen Church",
        },
    ),
    (
        "9E0xFvFCUTM",
        TrackInfo {
            title: "ORDER",
            artist: "Heaven Pierce Her",
        },
    ),
    (
        "opvuEVpl_PM",
        TrackInfo {
            title: "Universal Collapse",
            artist: "DM DOKURO",
        },
    ),
    (
        "fmuyHQHXlxA",
        TrackInfo {
            title: "God-Shattering Star (Rain)",
            artist: "Takeru Kanazaki",
        },
    ),
    (
        "eICijnr1k_I",
        TrackInfo {
            title: "Devil Trigger",
            artist: "Casey Edwards",
        },
    ),
    (
        "8rEw9sCwo8E",
        TrackInfo {
            title: "Roar of the Jungle Dragon",
            artist: "DM DOKURO",
        },
    ),
    (
        "6EMGkxH2PcY",
        TrackInfo {
            title: "A Part Falling",
            artist: "Heaven Pierce Her",
        },
    ),
    (
        "qtqRVmMvgps",
        TrackInfo {
            title: "Dead Heat Pulse",
            artist: "Heaven Pierce Her",
        },
    ),
    (
        "8nW-IPrzM1g",
        TrackInfo {
            title: "The Vengeful One",
            artist: "Disturbed",
        },
    ),
    (
        "j4xCb_OU_lM",
        TrackInfo {
            title: "Blackwater Park",
            artist: "Opeth",
        },
    ),
    (
        "gFaC-RJv_z8",
        TrackInfo {
            title: "The Bishop of Lufford",
            artist: "Arena",
        },
    ),
    (
        "kxrsAVfW4Nw",
        TrackInfo {
            title: "The Call",
            artist: "Beyond the Bridge",
        },
    ),
    (
        "FTRsxfE1WIU",
        TrackInfo {
            title: "Alien Song",
            artist: "Solaris",
        },
    ),
    (
        "WpY2nk_oN_c",
        TrackInfo {
            title: "Arise from the Shadow",
            artist: "Hiroyuki Sawano",
        },
    ),
    (
        "E-ioB0f0Ot0",
        TrackInfo {
            title: "HOWL",
            artist: "Hiroyuki Sawano",
        },
    ),
    (
        "Oj6m8sJfbdU",
        TrackInfo {
            title: "The Voyage",
            artist: "The Moody Blues",
        },
    ),
    (
        "X6y7BR5EcpA",
        TrackInfo {
            title: "Berdly Battle",
            artist: "Andy's Toy",
        },
    ),
    (
        "GKje6sxXszQ",
        TrackInfo {
            title: "Canto IX Boss 4",
            artist: "Limbus Company OST",
        },
    ),
    (
        "oKW7QUVavsE",
        TrackInfo {
            title: "The Mastermind",
            artist: "Jamie Christopherson",
        },
    ),
    (
        "KetDSVHQU7Y",
        TrackInfo {
            title: "Might Makes Right",
            artist: "Jamie Christopherson",
        },
    ),
    (
        "rOmD2CQGgt4",
        TrackInfo {
            title: "It Has to Be This Way",
            artist: "Jamie Christopherson",
        },
    ),
    (
        "kRN-DYgSOeQ",
        TrackInfo {
            title: "Mob Kanjou no Bakuhatsu",
            artist: "Mob Psycho 100 OST",
        },
    ),
    (
        "9C6TPDgpvJs",
        TrackInfo {
            title: "Chronology, Pt. 2",
            artist: "Jean-Michel Jarre",
        },
    ),
    (
        "-3rqQ2FshHE",
        TrackInfo {
            title: "The Middleman",
            artist: "Ecliptica OST",
        },
    ),
    (
        "XlILSmGtT64",
        TrackInfo {
            title: "Event Horizon",
            artist: "Heaven Pierce Her",
        },
    ),
    (
        "OP63BRzKmB0",
        TrackInfo {
            title: "Blade Runner (End Titles)",
            artist: "Vangelis",
        },
    ),
    (
        "xOeb7StJlRc",
        TrackInfo {
            title: "Uncontrollable",
            artist: "Xenoblade Chronicles X",
        },
    ),
    (
        "VKfyq_hOL0c",
        TrackInfo {
            title: "Self-Embodiment of Perfection",
            artist: "Alisa Okehazama",
        },
    ),
    (
        "_D0YiIzjzyg",
        TrackInfo {
            title: "Transformation",
            artist: "Yoshimasa Terui",
        },
    ),
    (
        "FkGcXc4XeIA",
        TrackInfo {
            title: "Steel Haze (Rusted Pride)",
            artist: "Kota Hoshino",
        },
    ),
    (
        "RycVMzNnt0c",
        TrackInfo {
            title: "Bipolar Nightmare",
            artist: "Keigo Hoashi",
        },
    ),
    (
        "BQ9KWyufjCU",
        TrackInfo {
            title: "Dawnseeker Battle Theme",
            artist: "Arknights",
        },
    ),
    (
        "BJU0E1KHjzk",
        TrackInfo {
            title: "Cryptarithm",
            artist: "Sakuzyo",
        },
    ),
    (
        "xxqnL7Or2m0",
        TrackInfo {
            title: "The Malevolent Hero",
            artist: "Robert Russell",
        },
    ),
    (
        "zsCD5XCu6CM",
        TrackInfo {
            title: "Somewhere I Belong",
            artist: "Linkin Park",
        },
    ),
    (
        "rgnSmH3lU84",
        TrackInfo {
            title: "Voices",
            artist: "Monster Siren Records",
        },
    ),
    (
        "egKdBc1Ukrw",
        TrackInfo {
            title: "Intervallo VI-EX Boss 1",
            artist: "Limbus Company OST",
        },
    ),
    (
        "E-xg-GO73-Q",
        TrackInfo {
            title: "Ptolemy",
            artist: "Rocket Scientists",
        },
    ),
    (
        "LwrbjsO1su0",
        TrackInfo {
            title: "The Comrade's Song - One",
            artist: "Drakengard 3 OST",
        },
    ),
    (
        "h-rj8HVW3PQ",
        TrackInfo {
            title: "A Stranger I Remain",
            artist: "Jamie Christopherson",
        },
    ),
    (
        "xRHVX2A8L5s",
        TrackInfo {
            title: "eScape",
            artist: "Masayoshi Soken",
        },
    ),
];

pub(crate) fn track_info(id: &str) -> Option<TrackInfo> {
    TRACK_TITLES
        .iter()
        .find(|(track_id, _)| *track_id == id)
        .map(|(_, info)| *info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_track_has_title_and_artist() {
        let all_ids = super::super::tracks::all();
        assert_eq!(all_ids.len(), TRACK_TITLES.len());
        for track_id in all_ids {
            let info = track_info(track_id).expect("every track has title metadata");
            assert!(!info.title.is_empty(), "{track_id} title empty");
            assert!(!info.artist.is_empty(), "{track_id} artist empty");
        }
        assert_eq!(track_info("nonexistent"), None);
    }
}
