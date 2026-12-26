use std::fs;
use std::fs::create_dir;
use std::path::Path;
use tauri_plugin_log::log;
#[cfg(target_os = "windows")]
use windows_registry::*;

const SYNTH_RIDERS_APP: &str = "885000";

#[tauri::command]
pub fn synth_id() -> &'static str {
    SYNTH_RIDERS_APP
}

#[cfg(target_os = "windows")]
pub fn discover_steam() -> Option<String> {
    println!("Discovering Steam");
    let collection = CURRENT_USER.open("SOFTWARE\\Valve\\Steam").unwrap();
    let synth_key = collection.get_string("SteamPath");
    synth_key.ok()
}

#[cfg(target_os = "linux")]
fn discover_steam() -> Option<String> {
    Some("~/.local/share/Steam/".to_string())
}

enum GameVersion {
    PC,
    FRAME,
    QUEST,
    UNKNOWN,
}

pub fn discover_version(synth: &String) -> GameVersion {
    let path = Path::new(synth);
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    if path.join("SynthRiders.exe").exists() {
        return GameVersion::PC;
    }

    #[cfg(target_os = "linux")]
    if path.join("SynthRidersFrame.apk").exists() {
        return GameVersion::FRAME;
    }

    #[cfg(target_os = "android")]
    if Path::new("/SynthRidersUC/").exists() {
        return GameVersion::QUEST;
    }

    GameVersion::UNKNOWN
}

#[tauri::command]
pub fn discover_custom_content_folder() -> Option<String> {
    let synth_path = discover_synthriders();

    if synth_path.is_none() {
        return None;
    }

    let base_path = synth_path.unwrap();

    let version = discover_version(&base_path);
    match version {
        GameVersion::PC => Some(
            Path::new(&base_path)
                .join("SynthRidersUC")
                .into_string()
                .unwrap(),
        ),
        GameVersion::FRAME => Some(
            Path::new(&base_path)
                .join("../../compatdata/")
                .join(SYNTH_RIDERS_APP)
                .join("external/SynthRidersUC")
                .into_string()
                .unwrap(),
        ),
        GameVersion::QUEST => Some("/SynthRidersUC/".parse().unwrap()),
        _ => None,
    }
}

#[tauri::command]
pub fn ensure_folders_exist(
    custom_content_path: String,
    create_folders: Option<bool>,
) -> Option<bool> {
    let create_if_not_exist = create_folders.unwrap_or(false);
    let base_path = Path::new(&custom_content_path);
    log::info!("Checking {}", base_path.to_str().unwrap_or("Undefined"));

    const PATHS: &'static [&str] = &[
        "Avatars",
        "CustomSongs",
        "CustomDecal",
        "CustomIndicators",
        "CustomPlaylists",
        "CustomStages",
    ];

    let mut passes = true;

    for path in PATHS {
        let current_path = base_path.join(path);
        log::debug!("Checking {}", current_path.to_str().unwrap_or("Undefined"));
        if !current_path.exists() {
            if !create_if_not_exist {
                log::info!("Missing folder {}", path);
                passes = false;
                break;
            }

            let ok = create_dir(current_path.clone());
            if ok.is_err() {
                log::error!(
                    "An error occured while trying to make path {}",
                    current_path.to_str().unwrap_or("Undefined")
                );
                passes = false;
                break;
            }
        }
    }

    Some(passes)
}

pub fn discover_synthriders() -> Option<String> {
    let steam_path = discover_steam();
    println!("Steam Result: {:?}", steam_path);
    match steam_path {
        None => None,
        Some(steam_path) => {
            println!("Discovered Steam Path at: {}", steam_path);
            let path = Path::new(&steam_path);
            let library_file = path.join("config/libraryfolders.vdf");
            match library_file.is_file() {
                false => None,
                true => {
                    println!("Found libraryfolders.vdf");
                    let data = fs::read_to_string(library_file).unwrap();
                    let vdf_parser = keyvalues_parser::parse(data.as_str()).unwrap();
                    let libs = vdf_parser.value.get_obj()?.clone().into_vdfs();

                    for lib in libs {
                        let obj = lib.value.get_obj().unwrap();
                        let has_app = obj
                            .get("apps")
                            .unwrap()
                            .first()
                            .unwrap()
                            .get_obj()
                            .unwrap()
                            .contains_key(SYNTH_RIDERS_APP);
                        if has_app {
                            let library_path =
                                obj.get("path").unwrap().first().unwrap().get_str().unwrap();
                            let base_path = Path::new(library_path);
                            let synth_folder = base_path
                                .join("steamapps")
                                .join("common")
                                .join("SynthRiders");
                            return match synth_folder.is_dir() {
                                false => None,
                                true => Some(synth_folder.to_str().unwrap().to_string()),
                            };
                        }
                    }

                    None
                }
            }
        }
    }
}
