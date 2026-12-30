#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod core;
mod platforms;
mod renderer;
use crate::core::model::*;
use renderer::preview;
use std::path::PathBuf;
fn load() -> Vec<Profile> {
    let exe = std::env::current_exe().unwrap();
    let base = exe.parent().unwrap();
    let dirs = [
        #[cfg(target_os = "macos")]
        base.join("../Resources/pets"),
        base.join("pets"),
        base.join("../share/pocket-pals/pets"),
        #[cfg(any(test, debug_assertions))]
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pets"),
    ];
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        let list = profiles(dir);
        if !list.is_empty() {
            return list;
        }
    }
    [
        include_str!("../pets/01-maple.json"),
        include_str!("../pets/02-clover.json"),
        include_str!("../pets/03-sesame.json"),
    ]
    .iter()
    .map(|p| Profile::parse(p).unwrap())
    .collect()
}
fn profiles(dir: PathBuf) -> Vec<Profile> {
    let mut paths: Vec<_> = dir
        .read_dir()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|f| f.path()))
        .filter(|f| f.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|f| Profile::parse(&std::fs::read_to_string(f).ok()?))
        .collect()
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let usage = "pocket-pals [--preview FILE.png | --icon FILE.png SIZE]";
    match args.get(1).map(String::as_str) {
        Some("--preview") if args.len() == 3 => preview::lineup(&load(), &args[2]),
        Some("--icon") if args.len() == 4 => {
            let Some(n) = args[3]
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=1024).contains(n))
            else {
                eprintln!("Icon size must be between 1 and 1024 pixels.");
                std::process::exit(2);
            };
            preview::save(
                &args[2],
                &preview::render(
                    &load()[0],
                    Motion {
                        tilt: -0.07,
                        squash: 0.05,
                        ..Motion::default()
                    },
                    n,
                    true,
                ),
                n,
                n,
            );
        }
        Some("--help" | "-h") => println!("{usage}"),
        Some(arg) if arg.starts_with("--") => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
        _ => platforms::run(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shader_validates() {
        let module = naga::front::wgsl::parse_str(include_str!("renderer/pet.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(std::mem::size_of::<Pose>(), 6 * 64);
        assert_eq!(std::mem::size_of::<Vertex>(), 28);
    }
    #[test]
    fn swaps_work_across_species() {
        let pets = load();
        assert!(pets.len() >= 3);
        let render = |i: usize| preview::render(&pets[i], Motion::default(), 128, false);
        let first = render(0);
        let second = render(1);
        let third = render(2);
        assert_ne!(first, second);
        assert_ne!(first, third);
        assert_ne!(
            first[3..].iter().step_by(4).collect::<Vec<_>>(),
            second[3..].iter().step_by(4).collect::<Vec<_>>()
        );
        assert_eq!(first, render(0));
        for p in pets {
            let model = Mesh::new(&p);
            assert!(model.verts.iter().all(
                |v| v.p.iter().chain(&v.color).all(|n| n.is_finite()) && v.part < BONES as u32
            ));
            assert!(model
                .indices
                .iter()
                .all(|i| (*i as usize) < model.verts.len()));
        }
    }
    #[test]
    fn invalid_profiles_ignored() {
        let original = include_str!("../pets/01-maple.json");
        assert!(Profile::parse(&original.replace("cat", "unknown")).is_none());
        assert!(Profile::parse(&original.replace("#F6A44F", "blue")).is_none());
    }
}
