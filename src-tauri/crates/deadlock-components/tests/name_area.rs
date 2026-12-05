//! The hero's name area written into the game's two compiled stylesheets: the
//! name picture's (height, widest, the space under and at the left) and the
//! select screen's (its own width limit), on made-up stylesheets laid out as the
//! game's are, one of them with a table of the files it refers to.
use deadlock_components::{hero_styles, name_area};
use deadlock_project::name_area::NameArea;

/// A compiled stylesheet: RED2, DATA (four bytes, the number of referred files,
/// each file's name with eight bytes after it, the text), SrMa; one that
/// refers to files also has RERL (their list) first.
fn compiled(text: &str, refers: &[&str]) -> Vec<u8> {
    let mut data = vec![7, 7, 7, 7];
    data.extend((refers.len() as u16).to_le_bytes());
    for name in refers {
        data.extend(name.as_bytes());
        data.push(0);
        data.extend([0, 9, 0, 9, 1, 2, 0, 3]);
    }
    data.extend(text.as_bytes());
    let mut blocks: Vec<(&str, Vec<u8>)> = vec![("RED2", b"input".to_vec()), ("DATA", data), ("SrMa", b"map".to_vec())];
    if !refers.is_empty() {
        blocks.insert(0, ("RERL", b"references".to_vec()));
    }
    let mut out = vec![0u8; 16];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
    out.resize(16 + 12 * blocks.len(), 0);
    for (i, (name, bytes)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let (start, at) = (out.len(), 16 + 12 * i);
        out.extend(bytes);
        out[at..at + 4].copy_from_slice(name.as_bytes());
        out[at + 4..at + 8].copy_from_slice(&((start - at - 4) as u32).to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}
fn text(raw: &[u8]) -> String {
    name_area::style_text(raw).unwrap()
}

const LOGO: &str = "CitadelHeroLogo{flow-children: down;}#LogoImage{max-width: 600px;height: 160px;wash-color: offWhite;}.ShowHeroLogo #LogoImage{visibility: visible;}.hero_tall :not(.DisablePerHeroAdjustments) #LogoImage{height: 200px;margin-bottom: 10px;}.hero_wolf :not(.DisablePerHeroAdjustments) #LogoImage{height: 230px;}.Language_english .hero_wolf :not(.DisablePerHeroAdjustments) #LogoImage{margin-bottom: -30px;}.hero_moved :not(.DisablePerHeroAdjustments) #LogoImage{height: 270px;margin-left: 40px;margin-bottom: -20px;}#CitadelPostGameNew .hero_tall #LogoImage{height: 90px;}.hero_last #LogoImage{opacity: 1;}";
const ROSTER: &str = "CitadelPopupRosterSelect{width: 100%;}#HeroInfo .HeroNameContainer #HeroLogo{vertical-align: center;horizontal-align: center;max-width: 500px;}#Other{opacity: 1;}";
const REFERS: [&str; 2] = ["panorama/images/icons/icon_arrow.vsvg", "panorama/images/main_menu/smoke_bg_psd.vtex"];

#[test]
fn the_game_s_area_of_each_hero_comes_from_its_rule_and_the_base_rules() {
    let (logo, roster) = (compiled(LOGO, &[]), compiled(ROSTER, &REFERS));
    let game = |class: &str| name_area::game_area(&logo, &roster, class);
    // A hero without a rule: the base height, the select screen's width, no spaces.
    assert_eq!(game("hero_plain"), name_area::GameArea { height: 160, width: 500, bottom: 0, left: 0, space: 600, read: true, fade: None });
    // Its own rule, the space under it; another screen's rule is not read.
    assert_eq!(game("hero_tall"), name_area::GameArea { height: 200, width: 500, bottom: 10, left: 0, space: 600, read: true, fade: None });
    // Zero and negative spaces are values like any other; the English rule is the one shown.
    assert_eq!(game("hero_moved"), name_area::GameArea { height: 270, width: 500, bottom: -20, left: 40, space: 600, read: true, fade: None });
    assert_eq!(game("hero_wolf"), name_area::GameArea { height: 230, width: 500, bottom: -30, left: 0, space: 600, read: true, fade: None });
    // Stylesheets the app cannot read: the usual area, said so.
    assert_eq!(name_area::game_area(b"nothing", &roster, "hero_tall"), name_area::GameArea { height: 160, width: 500, bottom: 0, left: 0, space: 600, read: false, fade: None });
}

#[test]
fn the_space_the_name_shares_with_the_badge_is_the_select_screen_s_info_box() {
    // The info box holds the badge and the name side by side; its width is read, not assumed.
    let roster = format!("#HeroInfo{{flow-children: down;width: 640px;padding: 0px;}}#HeroInfo .HeroNameContainer{{flow-children: right;}}{ROSTER}");
    let (logo, roster) = (compiled(LOGO, &[]), compiled(&roster, &REFERS));
    assert_eq!(name_area::game_area(&logo, &roster, "hero_moved"), name_area::GameArea { height: 270, width: 500, bottom: -20, left: 40, space: 640, read: true, fade: None });
    // A select screen without that box keeps the usual space.
    assert_eq!(name_area::game_area(&logo, &compiled(ROSTER, &REFERS), "hero_plain").space, 600);
}

#[test]
fn a_larger_or_moved_area_changes_the_hero_s_rule_or_adds_one_and_nothing_else() {
    let logo = compiled(LOGO, &[]);
    let area = NameArea { height: Some(300), width: None, bottom: Some(-40), left: Some(120) };
    // A hero with a rule: its values set, the missing ones added to it; the
    // English rule's space set too; the other screen's rule left alone.
    let written = name_area::restyle_logo(&logo, &[("hero_wolf".into(), area)]).unwrap();
    let after = text(&written);
    assert!(after.contains(".hero_wolf :not(.DisablePerHeroAdjustments) #LogoImage{height: 300px;margin-left: 120px;margin-bottom: -40px;}"), "{after}");
    assert!(after.contains(".Language_english .hero_wolf :not(.DisablePerHeroAdjustments) #LogoImage{margin-bottom: -40px;}"), "{after}");
    assert_eq!(after.replace("height: 300px;margin-left: 120px;margin-bottom: -40px;", "height: 230px;").replace("margin-bottom: -40px;}", "margin-bottom: -30px;}"), LOGO);
    // A hero without a rule gets one at the end; a width writes the widest.
    let wide = NameArea { width: Some(600), height: Some(320), ..Default::default() };
    let after = text(&name_area::restyle_logo(&logo, &[("hero_plain".into(), wide)]).unwrap());
    assert_eq!(after, format!("{LOGO}.hero_plain :not(.DisablePerHeroAdjustments) #LogoImage{{height: 320px;max-width: 600px;}}"));
    // Nothing set: the game's bytes.
    assert_eq!(name_area::restyle_logo(&logo, &[("hero_tall".into(), NameArea::default())]).unwrap(), logo);
    // A class the writer will not put into a selector.
    assert!(name_area::restyle_logo(&logo, &[("hero_a b".into(), area)]).unwrap_err().to_string().ends_with(name_area::NO_RULE));
    // The header past the size, byte for byte.
    assert_eq!(written[4..16], logo[4..16]);
}

#[test]
fn a_wider_area_also_widens_the_select_screen_s_limit_and_keeps_its_table_of_files() {
    let roster = compiled(ROSTER, &REFERS);
    let wide = NameArea { width: Some(580), ..Default::default() };
    let written = name_area::restyle_roster(&roster, &[("hero_plain".into(), wide), ("hero_tall".into(), NameArea { height: Some(250), ..Default::default() })]).unwrap();
    let after = text(&written);
    assert_eq!(after, ROSTER.replace("max-width: 500px;}", "max-width: 500px;}.hero_plain #HeroInfo .HeroNameContainer #HeroLogo{max-width: 580px;}"));
    // The table of files the stylesheet refers to is kept as it was.
    let head = |raw: &[u8]| raw.windows(4).position(|w| w == [7, 7, 7, 7]).map(|at| raw[at..at + 100].to_vec()).unwrap();
    assert_eq!(head(&written), head(&roster));
    // No width: the game's bytes.
    assert_eq!(name_area::restyle_roster(&roster, &[("hero_tall".into(), NameArea { height: Some(250), ..Default::default() })]).unwrap(), roster);
    // Without the select screen's rule there is nothing to add after.
    let bare = compiled("#Other{opacity: 1;}", &[]);
    assert!(name_area::restyle_roster(&bare, &[("hero_plain".into(), wide)]).unwrap_err().to_string().ends_with(name_area::NO_RULE));
    // A file not laid out as the game's (a table that runs past the text).
    let mut broken = compiled(ROSTER, &REFERS);
    let at = broken.windows(4).position(|w| w == [7, 7, 7, 7]).unwrap();
    broken[at + 4] = 200;
    assert!(name_area::restyle_roster(&broken, &[("hero_plain".into(), wide)]).unwrap_err().to_string().ends_with(name_area::STYLE_FORM));
}

#[test]
fn the_colours_writer_reads_a_stylesheet_with_a_table_of_files() {
    let raw = compiled(".x{color: red;}", &REFERS);
    assert_eq!(hero_styles::style_text(&raw).unwrap(), ".x{color: red;}");
}

#[test]
fn the_name_area_has_its_own_switch_on_in_this_version() {
    assert!(name_area::SWITCHES.area);
    assert_eq!(name_area::switches(), name_area::SWITCHES);
}

#[test]
fn a_hero_whose_name_the_game_fades_says_where_the_fade_starts_and_how_faint_it_ends() {
    // The game's form: an opacity brush on the hero's own logo rule, full from a point, faint at the end.
    let logo = format!("{LOGO}.hero_faded #LogoImage{{opacity-brush: gradient( linear, 40% 0%, 100% 0%, from( #ffffff ), to( #ffffff30 ) );}}");
    let (logo, roster) = (compiled(&logo, &[]), compiled(ROSTER, &REFERS));
    let faded = name_area::game_area(&logo, &roster, "hero_faded");
    assert_eq!(faded.fade, Some(name_area::Fade { start: 40, end: 100, opacity: 19 }));
    // Another hero's name is not faded; a brush the app does not know is no fade it draws.
    assert_eq!(name_area::game_area(&logo, &roster, "hero_tall").fade, None);
    let odd = compiled(&format!("{LOGO}.hero_odd #LogoImage{{opacity-brush: radial( 1 );}}"), &[]);
    assert_eq!(name_area::game_area(&odd, &roster, "hero_odd").fade, None);
}
