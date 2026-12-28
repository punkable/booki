//! Whether a program is a game: by where the shops keep theirs, by its name, and
//! by the list Windows itself has of what is played on this PC.

/// Where the shops keep their games.
pub(crate) const PLACES: [&str; 11] = [
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\gog galaxy\\games\\",
    "\\gog games\\",
    "\\riot games\\",
    "\\xboxgames\\",
    "\\ea games\\",
    "\\origin games\\",
    "\\ubisoft game launcher\\games\\",
    "\\rockstar games\\",
    "\\itch\\apps\\",
];
/// The games of those that have their own folder, or are anywhere.
const NAMES: [&str; 19] = [
    "cs2.exe",
    "dota2.exe",
    "hl2.exe",
    "rocketleague.exe",
    "league of legends.exe",
    "robloxplayerbeta.exe",
    "minecraft.windows.exe",
    "r5apex.exe",
    "gta5.exe",
    "gta5_enhanced.exe",
    "eldenring.exe",
    "cyberpunk2077.exe",
    "ffxiv_dx11.exe",
    "overwatch.exe",
    "wow.exe",
    "diablo iv.exe",
    "genshinimpact.exe",
    "starrail.exe",
    "osu!.exe",
];
/// In the folder of a shop, or taken by Windows for a game, without being one:
/// the shops themselves, what is sold there to work with, and browsers.
const OTHERS: [&str; 28] = [
    "steam.exe",
    "steamwebhelper.exe",
    "epicwebhelper.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "leagueclient.exe",
    "leagueclientux.exe",
    "galaxyclient.exe",
    "eadesktop.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "wallpaper32.exe",
    "wallpaper64.exe",
    "vrserver.exe",
    "vrmonitor.exe",
    "vrcompositor.exe",
    "soundpad.exe",
    "aseprite.exe",
    "obs64.exe",
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "discord.exe",
    "explorer.exe",
    "applicationframehost.exe",
];
/// What comes with a game and is not it.
const WITH: [&str; 4] = ["launcher", "crashhandler", "crashreport", "unins"];

#[cfg(any(windows, test))]
pub(crate) fn choice(path: &str, always: &[String], never: &[String]) -> Option<bool> {
    let exe = path.rsplit(['/', '\\']).next()?;
    let selected = |list: &[String]| list.iter().any(|id| id.eq_ignore_ascii_case(exe));
    if selected(never) {
        Some(false)
    } else {
        selected(always).then_some(true)
    }
}

/// Its path is in small letters. `played` says whether Windows has it on its list.
pub(crate) fn is_game(path: &str, played: impl FnOnce(&str) -> bool) -> bool {
    let path = path.replace('/', "\\");
    let exe = path.rsplit('\\').next().unwrap_or("");
    if exe.is_empty() {
        return false;
    }
    // How every game made with Unreal is called.
    if WITH.iter().any(|part| exe.contains(part)) || OTHERS.contains(&exe) {
        return false;
    }
    if NAMES.contains(&exe)
        || exe.ends_with("-win64-shipping.exe")
        || exe.ends_with("-wingdk-shipping.exe")
    {
        return true;
    }
    PLACES.iter().any(|place| path.contains(place)) || played(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_known_by_its_shop_its_name_or_by_windows() {
        let no = |_: &str| false;
        let list = ["Editor.exe".to_string()];
        assert_eq!(choice("c:/work/editor.exe", &list, &[]), Some(true));
        assert_eq!(choice("c:/work/editor.exe", &list, &list), Some(false));
        assert_eq!(choice("c:/work/other.exe", &list, &[]), None);
        for game in [
            "d:\\steamlibrary\\steamapps\\common\\hades\\x64\\hades.exe",
            "c:\\program files\\epic games\\fortnite\\fortniteclient-win64-shipping.exe",
            "c:/xboxgames/forza horizon 6/content/forzahorizon6.exe",
            "e:\\anywhere\\cs2.exe",
            "e:\\anywhere\\thing-wingdk-shipping.exe",
            "c:\\riot games\\valorant\\live\\valorant.exe",
            // Their names have another program inside.
            "d:\\steamapps\\common\\crash 4\\crashbandicoot4.exe",
            "d:\\steamapps\\common\\steamworld dig\\steamworld.exe",
        ] {
            assert!(is_game(game, no), "{game}");
        }
        for other in [
            "c:/tools/preview-shipping-editor.exe",
            "c:/tools/launcher-win64-shipping.exe",
            "",
            "c:\\program files (x86)\\steam\\steam.exe",
            "c:\\program files (x86)\\epic games\\launcher\\portal\\epicgameslauncher.exe",
            "d:\\steamapps\\common\\wallpaper_engine\\wallpaper64.exe",
            "c:\\riot games\\riot client\\riotclientservices.exe",
            "c:\\program files\\adobe\\photoshop.exe",
            "d:\\steamapps\\common\\hades\\unitycrashhandler64.exe",
        ] {
            assert!(!is_game(other, no), "{other}");
        }
        // What only Windows knows.
        let own = "e:\\from a friend\\little ship.exe";
        assert!(!is_game(own, no));
        assert!(is_game(own, |path| path == own));
        let web = "c:\\program files\\google\\chrome\\application\\chrome.exe";
        assert!(!is_game(web, |_| true), "somebody said so once");
    }
}
