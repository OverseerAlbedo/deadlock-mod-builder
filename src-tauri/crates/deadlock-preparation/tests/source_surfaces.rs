//! Transparency from the colour picture (`color_alpha`, `material_textures.py`)
//! is never taken for a material imported from an FBX file, on every path that
//! imports one: the model, a gun file, an ability object, and a correction of a
//! model prepared before the import marks existed. The worker's scripts are
//! checked here as text; the same scripts decide in Blender.

/// Whether the file has exactly this line (either line ending).
fn has_line(file: &str, line: &str) -> bool {
    file.lines().any(|l| l.trim_end_matches('\r') == line)
}

const TEXTURES: &str = include_str!("../resources/blender/material_textures.py");
const WORKER: &str = include_str!("../resources/blender/worker.py");
const GUN_FILE: &str = include_str!("../resources/blender/weapon_source.py");
const OBJECT: &str = include_str!("../resources/blender/ability_object.py");

#[test]
fn an_fbx_material_and_one_whose_file_kind_is_not_known_take_no_transparency_from_the_colour_picture() {
    assert!(has_line(TEXTURES, "NO_COLOR_ALPHA = {'fbx', 'earlier'}"), "the marks that never take color_alpha changed");
    assert!(
        TEXTURES.contains("if SWITCHES['color_alpha'] and mat.get(IMPORT_MARK) not in NO_COLOR_ALPHA and candidates.get('color')"),
        "color_alpha is decided without the import mark"
    );
}

#[test]
fn fbx_imports_are_marked_while_color_alpha_is_on_and_a_mark_is_never_replaced() {
    assert!(TEXTURES.contains("kind = ('fbx' if suffix == '.fbx' and (SWITCHES['plain_metal'] or SWITCHES['color_alpha'])"));
    assert!(TEXTURES.contains("if mat.as_pointer() not in known and IMPORT_MARK not in mat:"));
}

#[test]
fn every_import_path_marks_its_materials() {
    // The model, its clothing and attached props (one function); a correction marks what its prepared .blend does not hold.
    assert!(WORKER.contains("    if correction:material_textures.mark_earlier(bpy)\n    else:material_textures.mark_import(bpy,known,suffix)\n"));
    assert!(WORKER.contains("weapon_model=weapon_model,correction=bool(job.get('correction')))"));
    // A gun file joined to the character.
    assert!(GUN_FILE.contains("    known = material_textures.known_materials(bpy)\n"));
    assert!(GUN_FILE.contains("    material_textures.mark_import(bpy, known, suffix)\n"));
    // An ability object.
    assert!(OBJECT.contains("    material_textures.mark_import(bpy, known, suffix)\n"));
}
