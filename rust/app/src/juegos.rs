//! A qué se está jugando. Solo mira de qué programa es la ventana que está delante.
#[cfg(any(windows, test))]
const CONOCIDOS: [(&str, &str); 52] = [
    ("robloxplayerbeta.exe", "Roblox"), ("minecraft.windows.exe", "Minecraft"), ("fortniteclient-win64-shipping.exe", "Fortnite"), ("valorant-win64-shipping.exe", "VALORANT"),
    ("league of legends.exe", "League of Legends"), ("leagueclientux.exe", "League of Legends"), ("cs2.exe", "Counter-Strike 2"), ("gta5.exe", "GTA V"), ("gta5_enhanced.exe", "GTA V"), ("fivem.exe", "FiveM"),
    ("rocketleague.exe", "Rocket League"), ("among us.exe", "Among Us"), ("r5apex.exe", "Apex Legends"), ("r5apex_dx12.exe", "Apex Legends"), ("overwatch.exe", "Overwatch 2"), ("genshinimpact.exe", "Genshin Impact"),
    ("starrail.exe", "Honkai: Star Rail"), ("zenlesszonezero.exe", "Zenless Zone Zero"), ("osu!.exe", "osu!"), ("eldenring.exe", "ELDEN RING"), ("terraria.exe", "Terraria"), ("brawlhalla.exe", "Brawlhalla"),
    ("fallguys_client_game.exe", "Fall Guys"), ("geometrydash.exe", "Geometry Dash"), ("destiny2.exe", "Destiny 2"), ("wow.exe", "World of Warcraft"), ("hearthstone.exe", "Hearthstone"), ("diablo iv.exe", "Diablo IV"),
    ("dota2.exe", "Dota 2"), ("rainbowsix.exe", "Rainbow Six Siege"), ("rainbowsix_vulkan.exe", "Rainbow Six Siege"), ("tslgame.exe", "PUBG"), ("escapefromtarkov.exe", "Escape from Tarkov"), ("stardew valley.exe", "Stardew Valley"),
    ("cod.exe", "Call of Duty"), ("marvel-win64-shipping.exe", "Marvel Rivals"), ("ts4_x64.exe", "Los Sims 4"), ("fc24.exe", "EA SPORTS FC 24"), ("fc25.exe", "EA SPORTS FC 25"), ("fc26.exe", "EA SPORTS FC 26"),
    ("hollow_knight.exe", "Hollow Knight"), ("subnautica.exe", "Subnautica"), ("lethal company.exe", "Lethal Company"), ("repo.exe", "R.E.P.O."), ("palworld-win64-shipping.exe", "Palworld"), ("helldivers2.exe", "Helldivers 2"),
    ("cyberpunk2077.exe", "Cyberpunk 2077"), ("witcher3.exe", "The Witcher 3"), ("bg3.exe", "Baldur's Gate 3"), ("factorio.exe", "Factorio"), ("rust.exe", "Rust"), ("unturned.exe", "Unturned"),
];
#[cfg(any(windows, test))]
const CARPETAS: [&str; 9] = ["\\steamapps\\common\\", "\\epic games\\", "\\xboxgames\\", "\\riot games\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\ubisoft game launcher\\games\\", "\\ea games\\", "\\rockstar games\\"];
#[cfg(any(windows, test))]
const OTROS: [&str; 17] = ["launcher", "steamworks", "wallpaper", "steamvr", "online services", "redist", "riot client", "social club", "blender", "obs", "aseprite", "soundpad", "lossless", "crosshair", "directx", "tools", "sdk"];

/// El juego al que pertenece un programa, por su nombre o por la tienda de la que es.
#[cfg(any(windows, test))]
fn juego(ruta: &str, titulo: &str) -> Option<String> {
    let r = ruta.to_lowercase();
    let exe = r.rsplit('\\').next()?;
    if ["javaw.exe", "java.exe"].contains(&exe) {
        return titulo.starts_with("Minecraft").then(|| "Minecraft".into());
    }
    if let Some((_, n)) = CONOCIDOS.iter().find(|x| x.0 == exe) {
        return Some(n.to_string());
    }
    let i = CARPETAS.iter().find_map(|c| r.find(c).map(|i| i + c.len()))?;
    let n = ruta.get(i..)?.split('\\').next()?;
    (r[i..].contains('\\') && !OTROS.iter().any(|x| n.to_lowercase().contains(x))).then(|| n.replace('_', " ").chars().take(40).collect())
}

#[cfg(windows)]
mod so {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId},
    };

    /// El juego que está en primer plano y su proceso.
    pub fn delante() -> Option<(u32, String)> {
        if cfg!(feature = "prueba") {
            return std::fs::read_to_string(crate::sistema::carpeta().join("juego.txt")).ok().map(|t| (0, t));
        }
        let (mut pid, mut t, mut r, mut n) = (0, [0u16; 200], [0u16; 1024], 1024);
        // SAFETY: los búferes son locales y se pasa su tamaño; el proceso se abre y se cierra aquí.
        let (largo, bien) = unsafe {
            let w = GetForegroundWindow();
            GetWindowThreadProcessId(w, &mut pid);
            let largo = GetWindowTextW(w, t.as_mut_ptr(), 200);
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return None;
            }
            let bien = QueryFullProcessImageNameW(p, 0, r.as_mut_ptr(), &mut n);
            CloseHandle(p);
            (largo.max(0) as usize, bien)
        };
        if bien == 0 {
            return None;
        }
        super::juego(&String::from_utf16_lossy(&r[..n as usize]), &String::from_utf16_lossy(&t[..largo])).map(|j| (pid, j))
    }
    pub fn sigue(pid: u32) -> bool {
        if cfg!(feature = "prueba") {
            return delante().is_some();
        }
        // SAFETY: como arriba; `c` es local.
        unsafe {
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return false;
            }
            let mut c = 0;
            let vive = GetExitCodeProcess(p, &mut c) != 0 && c == 259;
            CloseHandle(p);
            vive
        }
    }
}
#[cfg(not(windows))]
mod so {
    pub fn delante() -> Option<(u32, String)> {
        None
    }
    pub fn sigue(_: u32) -> bool {
        false
    }
}
pub use so::*;

#[cfg(test)]
#[test]
fn se_reconocen() {
    let j = |r: &str| juego(r, "").unwrap_or_default();
    assert_eq!(j(r"C:\Users\x\AppData\Local\Roblox\Versions\a\RobloxPlayerBeta.exe"), "Roblox");
    assert_eq!(j(r"D:\SteamLibrary\steamapps\common\Hades II\Ship\Hades2.exe"), "Hades II");
    assert_eq!(j(r"C:\Program Files\Epic Games\RocketLeague\Binaries\Win64\RocketLeague.exe"), "Rocket League");
    for r in [r"C:\Program Files (x86)\Epic Games\Launcher\Portal\EpicGamesLauncher.exe", r"C:\Windows\explorer.exe", r"D:\steamapps\common\wallpaper_engine\wallpaper64.exe", r"C:\Riot Games\Riot Client\RiotClientServices.exe"] {
        assert_eq!(j(r), "", "{r}");
    }
    assert_eq!(juego(r"C:\jdk\bin\javaw.exe", "Minecraft 1.21.4"), Some("Minecraft".into()));
    assert_eq!(juego(r"C:\jdk\bin\javaw.exe", "Editor"), None);
}
