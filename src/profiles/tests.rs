// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

use crate::model::{Brand, Game};
use serde_json::json;

#[test]
fn yarg_keeps_modes_devices_and_player_names_separate() {
    let data = json!({"Version":2,"Profiles":{"a":{"ModeMappings":{
        "FourLaneDrums":{"Bindings":{
          "FourDrums.RedPad":{"Controls":[{"ControlPath":"/<Keyboard>/note038"},{"DeviceIndex":2,"ControlPath":"/<MidiDevice>/note038","Parameters":{"PressPoint":"0.20"}}]},
          "FourDrums.BlueCymbal":{"Controls":[{"DeviceIndex":2,"ControlPath":"/<MidiDevice>/note049","Parameters":{"PressPoint":"0,5"}}]},
          "FourDrums.GreenCymbal":{"Controls":[{"DeviceIndex":4,"ControlPath":"/<MidiDevice>/note049"}]},
          "Drums.Kick":{"Controls":[{"DeviceIndex":2,"ControlPath":"/<MidiDevice>/note036"}]},
          "Menu.Start":{"Controls":[{"DeviceIndex":2,"ControlPath":"/<MidiDevice>/note044"}]}
        }},
        "FiveLaneDrums":{"Bindings":{"FiveDrums.OrangeCymbal":{"Controls":[{"DeviceIndex":2,"ControlPath":"/<MidiDevice>/note049","Parameters":{"PressPoint":1.0}}]}}}
    }}}});
    let kits = yarg(&data, &json!([{"Id":"A","Name":"My kit"}]));
    assert_eq!(kits.len(), 3);
    assert!(kits[0].title.contains("My kit"));
    assert_ne!(kits[0].title, kits[1].title);
    assert_eq!(kits[0].notes.len(), 3);
    assert_eq!(kits[0].notes[&36].threshold, Some(1));
    assert_eq!(kits[0].notes[&38].threshold, Some(25));
    assert_eq!(kits[0].notes[&49].threshold, Some(64));
    assert_eq!(kits[0].notes[&49].lane, Lane::BlueCym);
    assert_eq!(kits[1].notes[&49].lane, Lane::GreenCym);
    assert_eq!(
        kits[2].notes[&49],
        Binding {
            lane: Lane::Orange,
            threshold: Some(127)
        }
    );
    assert_eq!(midi_note("/<MidiDevice>/note128"), None);
    assert_eq!(midi_note("/<Gamepad>/note036"), None);
    assert_eq!(press_point(&json!("-0.3")), None);
}

const CLONE: &str = "DeviceName: 'Practice kit'
Mappings:
  Yellow Cymbal:
  - NoteNumber: 42
    Velocity: 14
    OverHitThreshold: 60
  - NoteNumber: 46
    Velocity: 9
  Kick Pad:
  - NoteNumber: 36
    Velocity: 0
  Start:
  - NoteNumber: 44
    Velocity: 57
  Select: []
  Blue Pad:
  - NoteNumber: 166
    Velocity: 10
  - NoteNumber: 50
    Velocity: 128
";

#[test]
fn clone_hero_accepts_multiple_zones_and_skips_menus_and_invalid_values() {
    let p = clone_hero(CLONE, "profile");
    assert_eq!(p.title, "Practice kit");
    assert_eq!(p.notes.len(), 3);
    assert_eq!(p.skipped, 2);
    assert_eq!(p.notes[&42].threshold, Some(14));
    assert_eq!(
        p.notes[&46],
        Binding {
            lane: Lane::YellowCym,
            threshold: Some(9)
        }
    );
    assert_eq!(p.notes[&36].threshold, Some(0));
}

#[test]
fn phase_shift_reads_device_fragments_without_mistaking_note_off_for_velocity() {
    let mut devices=phase_shift(r#"<DEVICE><NAME>Guitar</NAME><TYPE>1</TYPE><BUTTONS><RED>48,9,0</RED></BUTTONS></DEVICE>
        <DEVICE><NAME>Kit &amp; pads</NAME><TYPE>0</TYPE><BUTTONS>
        <BASS>36,9,10</BASS><BASS>35,9,30</BASS><YELLOW>42,9,0</YELLOW><YELLOW_TOM>48,9,1</YELLOW_TOM>
        <START>44,9,1</START></BUTTONS></DEVICE>
        <DEVICE><NAME>Real</NAME><TYPE>5</TYPE><METHOD>3</METHOD><BUTTONS><YELLOW_O>46,9,0</YELLOW_O></BUTTONS></DEVICE>"#).unwrap();
    assert_eq!(devices.len(), 2);
    assert_eq!(devices[1].notes[&46].lane, Lane::YellowCym);
    let drum = devices.remove(0);
    assert_eq!(drum.notes.len(), 4);
    assert_eq!(drum.title, "Kit & pads");
    assert_eq!(
        drum.notes[&36],
        Binding {
            lane: Lane::Kick,
            threshold: None
        }
    );
    assert_eq!(drum.notes[&48].lane, Lane::YellowTom);
    assert!(phase_shift("<DEVICE><TYPE>0</TYPE>").is_err());
}

#[test]
fn stage_tour_uses_input_notes_not_mapper_output_or_menu_controls() {
    let mapper = json!({"Name":"My drums","Pads":[{"Id":"Crash","OutputNote":49,"Mappings":[{"InputNote":57,"Threshold":26},{"InputNote":55,"Threshold":13}]}]});
    let layout = &stage_tour(&mapper)[0];
    assert!(!layout.preset);
    assert!(layout.notes.len() == 2 && !layout.notes.contains_key(&49));
    assert_eq!(
        layout.notes[&57],
        Binding {
            lane: Lane::GreenCym,
            threshold: Some(26)
        }
    );
    let mod_file = json!([{"Name":"Kit","Actions":{"Menu/Red":[{"Path":"<MidiDevice>/note044"}],"Drums/RedPad":[{"Path":"<MidiDevice>/note038"},{"Path":"<MidiDevice>/note040"}]}}]);
    let modded = &stage_tour(&mod_file)[0];
    assert_eq!(modded.notes.len(), 2);
    assert_eq!(modded.notes[&40].lane, Lane::Red);
    assert!(stage_tour(&json!([{"ControlSchemes":{"Midi":"Preset"}}])).is_empty());
    let preset = stage_preset();
    assert!(preset.preset && preset.notes.len() == 8);
    assert_eq!(
        preset.notes[&41],
        Binding {
            lane: Lane::GreenTom,
            threshold: None
        }
    );
}

#[test]
fn conflicts_stay_out_even_if_the_same_note_is_repeated() {
    let mut p = stage_preset();
    p.add(Some(38), Lane::YellowTom, None);
    p.add(Some(38), Lane::Red, None);
    assert!(p.conflicts.contains(&38));
    assert!(!p.notes.contains_key(&38));
}

#[test]
fn preview_never_changes_defaults_and_undo_restores_existing_preferences() {
    let mut s = Settings::default();
    assert_eq!(s.lane_of(49), Some(Lane::GreenCym));
    assert_eq!(s.threshold_of(49), 0);
    let p = clone_hero(CLONE, "kit");
    assert!(s.notes.is_empty());
    s.game = Game::StageTour;
    s.brand = Brand::Yamaha;
    s.game_vel_threshold = 23;
    s.observe_note(42);
    s.observe_note(44);
    let setup = s.notes.get_mut(&42).unwrap();
    setup.label = "My hat".into();
    setup.lane = Some(Lane::BlueTom);
    setup.vel_threshold = Some(17);
    s.bindings_confirmed = true;
    let before = s.clone();
    let undo = p.apply(&mut s, true);
    assert_eq!(s.threshold_of(42), 14);
    assert_eq!(s.label_of(42), "My hat (42)");
    assert_eq!(s.notes[&44], before.notes[&44]);
    assert_eq!(s.game, before.game);
    assert!(!s.bindings_confirmed);
    undo.restore(&mut s);
    assert_eq!(s, before);
    let undo = p.apply(&mut s, false);
    assert_eq!(s.threshold_of(42), 17);
    assert_eq!(s.threshold_of(46), 23);
    s.observe_note(51);
    s.notes.get_mut(&36).unwrap().label = "My kick".into();
    undo.restore(&mut s);
    assert_eq!(s.label_of(36), "My kick (36)");
    assert!(s.notes.contains_key(&51) && !s.bindings_confirmed);
}

#[test]
fn discovery_and_browse_are_read_only_and_reject_unrelated_files() {
    let root = std::env::temp_dir().join(format!("kitdoctor-import-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("No extension");
    std::fs::write(&path, CLONE).unwrap();
    let kits = discovery::scan(Source::CloneHero, vec![root.clone(), root.clone()]);
    assert_eq!(kits.len(), 1);
    assert_eq!(
        load(Source::CloneHero, &path).unwrap()[0].notes,
        kits[0].notes
    );
    assert!(load(Source::Yarg, &path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), CLONE);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn steam_discovery_accepts_only_local_absolute_library_paths() {
    let vdf = r#""libraryfolders"
    {
        "path"    "D:\\Games\\Steam Library"
        "path"    "/media/drive/Steam Library"
        "path"    "\\\\server\\shared"
        "path"    "//server/share"
        "path"    "../relative"
        "label"   "/home/ignored"
    }"#;
    let libraries: Vec<_> = discovery::steam_libraries(vdf).collect();
    let expected = if cfg!(windows) {
        r"D:\Games\Steam Library"
    } else {
        "/media/drive/Steam Library"
    };
    assert_eq!(libraries, [std::path::PathBuf::from(expected)]);
}

#[test]
fn choosing_the_yarg_player_list_loads_its_sibling_bindings() {
    let root = std::env::temp_dir().join(format!("kitdoctor-yarg-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let names = root.join("profiles.json");
    let bindings = root.join("bindings.json");
    std::fs::write(&names, r#"[{"Name":"Studio","Id":"a"}]"#).unwrap();
    assert!(load(Source::Yarg, &names).is_err());
    let file = json!({"Profiles":{"a":{"ModeMappings":{"FourLaneDrums":{"Bindings":{
        "Drums.Kick":{"Controls":[{"ControlPath":"<MidiDevice>/note036"}]}
    }}}}}});
    std::fs::write(&bindings, file.to_string()).unwrap();
    let loaded = load(Source::Yarg, &names).unwrap();
    assert_eq!(loaded[0].title, "Studio · 4-lane");
    assert_eq!(loaded[0].notes[&36].lane, Lane::Kick);
    std::fs::remove_file(bindings).unwrap();
    std::fs::remove_file(names).unwrap();
    std::fs::remove_dir(root).unwrap();
}
