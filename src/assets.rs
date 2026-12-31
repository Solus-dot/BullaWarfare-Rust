//! The screens' pictures, built into the program. The fighters' own come from the roster.

pub const TEXTURES: &[(&str, &[u8])] = &[
    (
        "assets/ui/BattleScene/BattleStation.png",
        include_bytes!("../assets/ui/BattleScene/BattleStation.png"),
    ),
    (
        "assets/ui/BattleScene/Hand.png",
        include_bytes!("../assets/ui/BattleScene/Hand.png"),
    ),
    (
        "assets/ui/CharacterSelect/CharacterSelectBG.png",
        include_bytes!("../assets/ui/CharacterSelect/CharacterSelectBG.png"),
    ),
    (
        "assets/ui/MainMenuScene/OnlineButton.png",
        include_bytes!("../assets/ui/MainMenuScene/OnlineButton.png"),
    ),
    (
        "assets/ui/MainMenuScene/MainMenuBG.png",
        include_bytes!("../assets/ui/MainMenuScene/MainMenuBG.png"),
    ),
    (
        "assets/ui/MainMenuScene/OfflineButton.png",
        include_bytes!("../assets/ui/MainMenuScene/OfflineButton.png"),
    ),
    (
        "assets/ui/BattleScene/BGs/Corvid.png",
        include_bytes!("../assets/ui/BattleScene/BGs/Corvid.png"),
    ),
];
