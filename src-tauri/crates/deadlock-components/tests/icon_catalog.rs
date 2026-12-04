use deadlock_components::{heroes, icon_catalog, icons, vector_icons};
use deadlock_core::{CancellationToken, safety};
use deadlock_project::customization::ResourceReplacement;
use deadlock_resource::{Kind,Value,binary};
use deadlock_vpk::{Vpk,write_vpk};
use serde_json::{Value as Json,json};
use std::{collections::BTreeSet,fs,path::{Path,PathBuf}};

fn value(v:&Json)->Value { Value::new(match v {
    Json::String(s)=>Kind::String(s.clone()), Json::Array(a)=>Kind::Array(a.iter().map(value).collect()),
    Json::Object(o)=>Kind::Object(o.iter().map(|(k,v)|(k.clone(),value(v))).collect()),
    _=>Kind::Null,
}) }
fn resource(data:&[u8])->Vec<u8> {
    let mut raw=vec![];
    raw.extend(((28+data.len()) as u32).to_le_bytes());raw.extend(12u16.to_le_bytes());raw.extend(3u16.to_le_bytes());
    raw.extend(8u32.to_le_bytes());raw.extend(1u32.to_le_bytes());raw.extend(b"DATA");raw.extend(8u32.to_le_bytes());
    raw.extend((data.len() as u32).to_le_bytes());raw.extend(data);raw
}
fn definition(v:&Json)->Vec<u8> { resource(&binary::encode(&value(v),[0;16]).unwrap()) }
fn vector(svg:&str)->Vec<u8> {
    let mut data=crc32fast::hash(svg.as_bytes()).to_le_bytes().to_vec();data.extend(0u16.to_le_bytes());data.extend(svg.as_bytes());resource(&data)
}
fn fixture(name:&str)->PathBuf {Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/icons").join(name)}
fn archive(root:&Path,files:Vec<(String,Vec<u8>)>)->Vpk {
    let tree=root.join("source");let mut paths=vec![];
    for (p,b) in files {safety::atomic_write(&tree.join(&p),&b).unwrap();paths.push(p);}
    let pak=root.join("icons_dir.vpk");write_vpk(&tree,&paths,&pak,None,2,&mut ||Ok(())).unwrap();Vpk::open(pak).unwrap()
}

#[test]
fn compiled_game_definitions_find_unnamed_icons_and_hash_variants_without_foreign_heroes() {
    let temp=tempfile::tempdir().unwrap();
    let hd=json!({"hero_future":{"m_strModelName":"models/heroes/future/body.vmdl","m_mapBoundAbilities":{"ESlot_Signature_1":"ability_xyz"},"image":"file://{images}/heroes/unrelated_sm.psd"},
        "hero_other":{"m_strModelName":"models/heroes/other/body.vmdl","image":"file://{images}/heroes/other_sm.psd"}});
    let ad=json!({"ability_xyz":{"m_strAbilityImage":"file://{images}/hud/abilities/unrelated_action.png","secondary":"ability_child"},"ability_child":{"icon":"file://{images}/hud/abilities/child.svg","back":"ability_xyz"}});
    let texture=fs::read(fixture("embedded.vtex_c")).unwrap();
    let paths=["panorama/images/heroes/unrelated_sm_psd.vtex_c","panorama/images/heroes/unrelated_sm_psd_1234abcd.vtex_c","panorama/images/hud/abilities/unrelated_action_png.vtex_c","panorama/images/heroes/other_sm_psd.vtex_c"];
    let mut files=vec![("scripts/heroes.vdata_c".into(),definition(&hd)),("scripts/abilities.vdata_c".into(),definition(&ad))];
    files.extend(paths.iter().map(|p|(p.to_string(),texture.clone())));
    files.push(("panorama/images/hud/abilities/child.vsvg_c".into(),vector("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><path d=\"M0 0L32 32\"/></svg>")));
    let pak=archive(temp.path(),files);let cancel=CancellationToken::new();
    let (rows,warnings)=icons::discover_with_warnings(&pak,"models/heroes/future/body.vmdl",&cancel).unwrap();
    assert!(warnings.is_empty());assert_eq!(rows.len(),4);assert!(rows.iter().all(|r|r.shared));
    assert!(!rows.iter().any(|r|r.target.contains("other_sm")));
    let svg=rows.iter().find(|r|r.target.ends_with(".vsvg_c")).unwrap();assert!(!svg.supported);assert_eq!(svg.method.as_deref(),Some("vector_preview"));assert_eq!((svg.width,svg.height),(32,32));
    let mut replacement=ResourceReplacement {source:Some(fixture("source.png").display().to_string()),target:Some(paths[0].into()),..Default::default()};
    assert!(icons::stage(&pak,&[replacement.clone()],&temp.path().join("staged"),"models/heroes/future/body.vmdl",&cancel).unwrap_err().to_string().contains("shared"));
    replacement.allow_shared=Some(true);
    assert!(icons::stage(&pak,&[replacement],&temp.path().join("staged"),"models/heroes/future/body.vmdl",&cancel).unwrap().entries[0].allow_shared);
}

#[test]
fn the_select_screen_pictures_come_from_the_hero_definition_fields() {
    let temp=tempfile::tempdir().unwrap();
    let hd=json!({"hero_future":{"m_strModelName":"models/heroes/future/body.vmdl","m_strIconHeroCard":"file://{images}/heroes/future_card.psd",
        "m_strTopBarVertical":"file://{images}/heroes/future_vertical.psd","m_strLogoImageEnglish":"file://{images}/heroes/hero_names/future.svg"},
        "hero_other":{"m_strModelName":"models/heroes/other/body.vmdl","m_strTopBarVertical":"file://{images}/heroes/other_vertical.psd"}});
    let texture=fs::read(fixture("embedded.vtex_c")).unwrap();
    let mut files=vec![("scripts/heroes.vdata_c".into(),definition(&hd))];
    for p in ["panorama/images/heroes/future_card_psd.vtex_c","panorama/images/heroes/future_vertical_psd.vtex_c","panorama/images/heroes/other_vertical_psd.vtex_c"] {files.push((p.to_string(),texture.clone()));}
    files.push(("panorama/images/heroes/hero_names/future.vsvg_c".into(),vector("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 8\"><path d=\"M0 0L32 8\"/></svg>")));
    let pak=archive(temp.path(),files);
    let (rows,_)=icons::discover_with_warnings(&pak,"models/heroes/future/body.vmdl",&CancellationToken::new()).unwrap();
    let role=|end:&str| rows.iter().find(|r|r.target.ends_with(end)).unwrap_or_else(||panic!("{end}")).select_screen;
    assert_eq!(role("future_vertical_psd.vtex_c"),Some(icon_catalog::SelectScreenPicture::Roster));
    assert_eq!(role("hero_names/future.vsvg_c"),Some(icon_catalog::SelectScreenPicture::Name));
    assert_eq!(role("future_card_psd.vtex_c"),None,"the card pictures stay ordinary Icons rows");
    assert!(!rows.iter().any(|r|r.target.contains("other_vertical")));
    let json=serde_json::to_value(rows.iter().find(|r|r.target.ends_with("future_card_psd.vtex_c")).unwrap()).unwrap();
    assert!(json.get("select_screen").is_none(),"absent for every other picture");
    assert_eq!(serde_json::to_value(rows.iter().find(|r|r.target.ends_with("vertical_psd.vtex_c")).unwrap()).unwrap()["select_screen"],"roster");
}

#[test]
fn an_abilitys_own_picture_is_marked_for_the_select_screen_and_what_else_it_reaches_is_not() {
    let temp=tempfile::tempdir().unwrap();
    let hd=json!({"hero_future":{"m_strModelName":"models/heroes/future/body.vmdl","m_strTopBarVertical":"file://{images}/heroes/future_vertical.psd",
        "m_mapBoundAbilities":{"ESlot_Signature_2":"ability_future_trick","ESlot_Weapon_Primary":"weapon_future"}}});
    let ad=json!({"ability_future_trick":{"m_strAbilityImage":"file://{images}/hud/abilities/future_trick.psd","buff":"file://{images}/hud/modifiers/future_trick_buff.psd"},
        "weapon_future":{"m_strAbilityImage":"file://{images}/hud/abilities/future_weapon.psd"}});
    let texture=fs::read(fixture("embedded.vtex_c")).unwrap();
    let mut files=vec![("scripts/heroes.vdata_c".into(),definition(&hd)),("scripts/abilities.vdata_c".into(),definition(&ad))];
    for p in ["panorama/images/heroes/future_vertical_psd.vtex_c","panorama/images/hud/abilities/future_trick_psd.vtex_c",
        "panorama/images/hud/modifiers/future_trick_buff_psd.vtex_c","panorama/images/hud/abilities/future_weapon_psd.vtex_c"] {files.push((p.to_string(),texture.clone()));}
    let pak=archive(temp.path(),files);
    let (rows,_)=icons::discover_with_warnings(&pak,"models/heroes/future/body.vmdl",&CancellationToken::new()).unwrap();
    let mark=|end:&str| serde_json::to_value(rows.iter().find(|r|r.target.ends_with(end)).unwrap_or_else(||panic!("{end}"))).unwrap().get("select_screen").cloned();
    assert_eq!(mark("future_trick_psd.vtex_c"),Some(json!("ability")));
    assert_eq!(mark("future_trick_buff_psd.vtex_c"),None,"another picture the ability reaches stays an ordinary Icons row");
    assert_eq!(mark("future_weapon_psd.vtex_c"),None,"the weapon's picture is not an ability picture");
    assert_eq!(mark("future_vertical_psd.vtex_c"),Some(json!("roster")));
}

#[test]
fn legacy_portrait_aliases_are_owned_and_other_heroes_are_excluded() {
    for (model,token) in [("models/heroes_wip/abrams/abrams.vmdl","bull"),("models/heroes_wip/geist/geist.vmdl","spectre"),("models/heroes_wip/dynamo/dynamo.vmdl","sumo"),("models/heroes_staging/viper/viper.vmdl","kali")] {
        let p=format!("panorama/images/heroes/{token}_sm_psd.vtex_c");
        let paths=icon_catalog::select_paths([p.as_str(),"panorama/images/heroes/haze_sm_psd.vtex_c"],model,&BTreeSet::new()).unwrap();
        assert_eq!(paths.len(),1);assert_eq!(paths[&p],false);
        for category in ["sounds/heroes","particles/abilities"] {assert!(heroes::owned(&format!("{category}/{token}/sample"),&heroes::tokens(model).unwrap()));}
    }
}

#[test]
fn shared_model_prototypes_do_not_contaminate_the_named_hero() {
    let doc=value(&json!({"hero_chrono":{"m_strModelName":"models/heroes_staging/chrono/chrono.vmdl","icon":"file://{images}/heroes/chrono_sm.psd"},"hero_gunslinger":{"m_strModelName":"models/heroes_staging/chrono/chrono.vmdl","icon":"file://{images}/heroes/gunslinger_sm.psd"}}));
    let refs=icon_catalog::referenced_images(&doc,None,"models/heroes_staging/chrono/chrono.vmdl").unwrap();
    assert_eq!(refs,BTreeSet::from(["panorama/images/heroes/chrono_sm_psd.vtex_c".to_string()]));
    assert!(icon_catalog::image_path("file://{images}/../../secrets.png").is_none());
}

#[test]
fn malformed_definitions_keep_named_images_and_report_the_incomplete_scan() {
    let temp=tempfile::tempdir().unwrap();let pak=archive(temp.path(),vec![("scripts/heroes.vdata_c".into(),b"broken".to_vec()),("panorama/images/heroes/bull_sm_psd.vtex_c".into(),fs::read(fixture("embedded.vtex_c")).unwrap())]);
    let (rows,warnings)=icons::discover_with_warnings(&pak,"models/heroes_wip/abrams/abrams.vmdl",&CancellationToken::new()).unwrap();
    assert_eq!(rows.len(),1);assert_eq!(warnings.len(),1);
    let cancel=CancellationToken::new();cancel.cancel();assert!(icons::discover(&pak,"models/heroes_wip/abrams/abrams.vmdl",&cancel).is_err());
}

#[test]
fn vector_preview_preserves_artwork_and_rejects_corruption_or_external_content() {
    let svg="<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 16\"><defs><linearGradient id=\"a\"/></defs><path fill=\"url(#a)\" d=\"M0 0L24 16\"/></svg>";
    let mut raw=vector(svg);let p=vector_icons::preview(&raw).unwrap();assert_eq!(p.svg,svg.as_bytes());assert_eq!((p.width,p.height),(24,16));
    *raw.last_mut().unwrap()^=1;assert!(vector_icons::preview(&raw).is_err());
    for content in ["<script>alert(1)</script>","<use href=\"https://example.com/a.svg\"/>","<path onclick=\"alert(1)\"/>","<style>@import 'https://example.com';</style>"] {
        assert!(vector_icons::preview(&vector(&format!("<svg>{content}</svg>"))).is_err());
    }
    if let Some(path)=std::env::var_os("DMB_ICON_NATIVE_FIXTURES") {
        let p=Path::new(&path);assert!(!vector_icons::preview(&fs::read(p.join("pip-left.vsvg_c")).unwrap()).unwrap().svg.is_empty());
        assert!(icon_catalog::definition(&fs::read(p.join("abilities_kv3_v5_zstd.vdata_c")).unwrap()).unwrap().object().unwrap().len()>100);
    }
}

#[test]
fn all_roster_members_include_every_available_referenced_image_in_the_real_game_inventory() {
    let input:Json=serde_json::from_slice(&fs::read(fixture("game-image-inventory.json")).unwrap()).unwrap();
    let hd=value(&input["heroes"]);let ad=value(&input["abilities"]);
    let paths:BTreeSet<String>=input["images"].as_array().unwrap().iter().map(|v|v.as_str().unwrap().to_string()).collect();
    assert_eq!(paths.len(),2742);
    let mut checked=0;
    for hero in heroes::roster().unwrap() {
        let mut models=vec![hero.path];models.extend(hero.extras.into_iter().map(|m|m.path));
        for model in models {
            let refs=icon_catalog::referenced_images(&hd,Some(&ad),&model).unwrap();
            let found=icon_catalog::select_paths(paths.iter().map(String::as_str),&model,&refs).unwrap();
            for path in refs.intersection(&paths) {assert!(found.contains_key(path),"{model} omitted {path}");}
            assert!(!found.is_empty(),"No images shown for {model}");checked+=1;
        }
    }
    assert_eq!(checked,47);
}

#[test]
fn pictures_are_labelled_from_the_definition_fields_and_the_bound_abilities() {
    let hd=value(&json!({"hero_future":{"m_strModelName":"models/heroes/future/body.vmdl",
        "m_strIconHeroCard":"file://{images}/heroes/future_card.psd","m_strIconHeroCardGloat":"file://{images}/heroes/future_card_gloat.psd",
        "m_strLogoImageEnglish":"file://{images}/heroes/hero_names/future.svg","m_strMinimapImage":"file://{images}/heroes/future_mm.psd",
        "m_ShopStatDisplay":{"m_eWeaponStatsDisplay":{"m_strWeaponImage":"file://{images}/heroes/guns/future_gun.psd"}},
        "m_mapBoundAbilities":{"ESlot_Signature_2":"ability_second","ESlot_Signature_1":"ability_first","ESlot_Weapon_Primary":"weapon_future","ESlot_Ability_Innate_1":"ability_run"}}}));
    let ad=value(&json!({"ability_first":{"m_strAbilityImage":"file://{images}/hud/abilities/future_first.psd","child":"ability_first_child"},
        "ability_first_child":{"m_strAbilityImage":"file://{images}/hud/abilities/future_first_extra.psd"},
        "ability_second":{"m_strAbilityImage":"file://{images}/hud/abilities/future_second.psd"},
        "weapon_future":{"m_strAbilityImage":"file://{images}/hud/abilities/weapon_damage.psd"},
        "ability_run":{"m_strAbilityImage":"file://{images}/hud/icons/run.svg"}}));
    let mut names=deadlock_components::effect_catalog::Names::default();
    names.add_text("\"lang\" { \"Tokens\" { \"ability_first\" \"Opening Move\" \"ability_run\" \"Swift Feet\" } }");
    let backgrounds=BTreeSet::from(["panorama/images/heroes/backgrounds/future_bg_psd.vtex_c".to_string()]);
    let uses=icon_catalog::picture_uses(&hd,Some(&ad),"models/heroes/future/body.vmdl",&names,&backgrounds).unwrap();
    let get=|path:&str| icon_catalog::use_of(&uses,path).unwrap_or_else(||panic!("{path}"));
    let line=|path:&str| { let u=get(path); (u.group,u.slot,u.label.clone(),u.place.clone()) };
    use icon_catalog::PictureGroup::*;
    assert_eq!(line("panorama/images/heroes/future_card_psd.vtex_c"),(Hero,None,Some("Hero card".into()),"The hero's card in the bar at the top of a match".into()));
    assert_eq!(line("panorama/images/heroes/future_card_gloat_psd.vtex_c").2.as_deref(),Some("Hero card, gloating"));
    assert_eq!(line("panorama/images/heroes/hero_names/future.vsvg_c").2.as_deref(),Some("Name picture"));
    assert_eq!(line("panorama/images/heroes/future_mm_psd.vtex_c").2.as_deref(),Some("Minimap icon"));
    assert_eq!(line("panorama/images/heroes/guns/future_gun_psd.vtex_c"),(Weapon,None,Some("Weapon picture".into()),"The hero's weapon in the shop's weapon stats".into()));
    // The ability's own picture: its name from the game's text, or from its record; its place 1 to 4.
    assert_eq!(line("panorama/images/hud/abilities/future_first_psd.vtex_c"),(Ability,Some(1),Some("Opening Move".into()),"Ability 1 in the ability bar".into()));
    assert_eq!(line("panorama/images/hud/abilities/future_second_psd.vtex_c"),(Ability,Some(2),Some("Second".into()),"Ability 2 in the ability bar".into()));
    // Other pictures an ability reaches keep their file-name label and say which definition names them.
    assert_eq!(line("panorama/images/hud/abilities/future_first_extra_psd.vtex_c"),(Ability,Some(1),None,"Named by the definition of Opening Move".into()));
    assert_eq!(line("panorama/images/hud/abilities/weapon_damage_psd.vtex_c"),(Weapon,None,None,"Named by the weapon's definition".into()));
    assert_eq!(line("panorama/images/hud/icons/run.vsvg_c"),(Other,None,None,"Named by the definition of Swift Feet".into()));
    assert_eq!(line("panorama/images/heroes/backgrounds/future_bg_psd.vtex_c").2.as_deref(),Some("Select screen background"));
    // A copy with the compiler's hash suffix is its base picture.
    assert_eq!(get("panorama/images/heroes/future_card_psd_1234abcd.vtex_c").label.as_deref(),Some("Hero card"));
    assert!(icon_catalog::use_of(&uses,"panorama/images/heroes/future_unnamed_psd.vtex_c").is_none());
    // Within each group the list order follows the table and the places.
    // The records those names come from, for showing them in the interface language.
    let records=|path:&str| { let u=get(path); (u.name_record.clone(),u.place_record.clone()) };
    assert_eq!(records("panorama/images/hud/abilities/future_first_psd.vtex_c"),(Some("ability_first".into()),None));
    assert_eq!(records("panorama/images/hud/abilities/future_first_extra_psd.vtex_c"),(None,Some("ability_first".into())));
    assert_eq!(records("panorama/images/hud/icons/run.vsvg_c"),(None,Some("ability_run".into())));
    assert_eq!(records("panorama/images/hud/abilities/weapon_damage_psd.vtex_c"),(None,None));
    assert_eq!(records("panorama/images/heroes/future_card_psd.vtex_c"),(None,None));
    assert!(get("panorama/images/hud/abilities/future_first_psd.vtex_c").order<get("panorama/images/hud/abilities/future_second_psd.vtex_c").order);
}

#[test]
fn discovered_rows_carry_their_label_and_use() {
    let temp=tempfile::tempdir().unwrap();
    let hd=json!({"hero_future":{"m_strModelName":"models/heroes/future/body.vmdl","m_strIconHeroCard":"file://{images}/heroes/future_card.psd",
        "m_mapBoundAbilities":{"ESlot_Signature_3":"ability_future_trick"}}});
    let ad=json!({"ability_future_trick":{"m_strAbilityImage":"file://{images}/hud/abilities/future_trick.psd"}});
    let texture=fs::read(fixture("embedded.vtex_c")).unwrap();
    let mut files=vec![("scripts/heroes.vdata_c".into(),definition(&hd)),("scripts/abilities.vdata_c".into(),definition(&ad))];
    for p in ["panorama/images/heroes/future_card_psd.vtex_c","panorama/images/hud/abilities/future_trick_psd.vtex_c","panorama/images/heroes/future_extra_psd.vtex_c"] {files.push((p.to_string(),texture.clone()));}
    let pak=archive(temp.path(),files);
    let (rows,_)=icons::discover_with_warnings(&pak,"models/heroes/future/body.vmdl",&CancellationToken::new()).unwrap();
    let row=|end:&str| rows.iter().find(|r|r.target.ends_with(end)).unwrap_or_else(||panic!("{end}"));
    assert_eq!(row("future_card_psd.vtex_c").label,"Hero card");
    // Without the game's text beside the archive the ability's record names it.
    assert_eq!(row("future_trick_psd.vtex_c").label,"Future trick");
    assert_eq!(row("future_trick_psd.vtex_c").picture.as_ref().unwrap().slot,Some(3));
    let json=serde_json::to_value(row("future_trick_psd.vtex_c")).unwrap();
    assert_eq!(json["picture"],json!({"group":"ability","slot":3,"order":3,"place":"Ability 3 in the ability bar","name_record":"ability_future_trick"}));
    // A picture the data does not name keeps the label from its file name and no use.
    assert_eq!(row("future_extra_psd.vtex_c").label,"future extra");
    assert!(serde_json::to_value(row("future_extra_psd.vtex_c")).unwrap().get("picture").is_none());
}
