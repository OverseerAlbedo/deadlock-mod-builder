//! Writes the stored constraints of the model's own arms
//! (`deadlock_preparation::own_arms::Plan`, read from the prepared model's
//! record by `service::own_arms_plan`) into the hero's model source: into its
//! first `AnimConstraintList`, or into a new one (the first child of the
//! `RootNode`) when the hero has none. The layout is the one the game's own
//! decompiled models use (slave first, then the bone inputs; the slave's base
//! is its model-space rest). Nothing is fitted here.
use crate::invalid;
use deadlock_core::Result;
use deadlock_preparation::own_arms::Plan;

pub(crate) fn n(v: f64) -> String {
    let v = v as f32;
    format!("{:?}", if v == 0. { 0. } else { v })
}

/// The hero model source with the plan's constraints added, and their count.
pub fn with_constraints(text: &str, plan: &Plan) -> Result<(String, usize)> {
    let mut nodes = String::new();
    for c in &plan.constraints {
        let class = match c.kind.as_str() {
            "orient" => "AnimConstraintOrient",
            "point" => "AnimConstraintPoint",
            "aim" => "AnimConstraintAim",
            other => return Err(invalid(format!("Unknown own-arm constraint kind: {other}"))),
        };
        let (p, q) = (c.slave_position, c.slave_rotation);
        let a = deadlock_model::modeldoc::angles_of([q[0], q[1], q[2], q[3]]);
        if class == "AnimConstraintAim" {
            // The layout of the game's own decompiled aim constraints: slave, aim target (weight 1),
            // up object (weight 0), aim offset, up vector, up type 2 (toward the up object).
            let (Some(o), Some(up)) = (c.aim_offset, c.up.as_ref()) else {
                return Err(invalid("An own-arm aim constraint has no aim offset or up bone."));
            };
            let ao = deadlock_model::modeldoc::angles_of([o[0], o[1], o[2], o[3]]);
            nodes.push_str(&format!(
                "\n\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"AnimConstraintAim\"\n\t\t\t\t\t\tchildren = \n\t\t\t\t\t\t[\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintSlave\"\n\t\t\t\t\t\t\t\tparent_bone = \"{}\"\n\t\t\t\t\t\t\t\tweight = 1.0\n\t\t\t\t\t\t\t\trelative_origin = [ {}, {}, {} ]\n\t\t\t\t\t\t\t\trelative_angles = [ {}, {}, {} ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintBoneInput\"\n\t\t\t\t\t\t\t\tparent_bone = \"{}\"\n\t\t\t\t\t\t\t\tweight = 1.0\n\t\t\t\t\t\t\t\trelative_origin = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t\t\t\trelative_angles = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintBoneInput\"\n\t\t\t\t\t\t\t\tparent_bone = \"{}\"\n\t\t\t\t\t\t\t\tweight = 0.0\n\t\t\t\t\t\t\t\trelative_origin = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t\t\t\trelative_angles = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t]\n\t\t\t\t\t\taim_offset = [ {}, {}, {} ]\n\t\t\t\t\t\tup_vector = [ 0.0, 0.0, 1.0 ]\n\t\t\t\t\t\tup_type = 2\n\t\t\t\t\t}},",
                c.slave, n(p[0]), n(p[1]), n(p[2]), n(a[0]), n(a[1]), n(a[2]), c.target, up, n(ao[0]), n(ao[1]), n(ao[2])
            ));
            continue;
        }
        nodes.push_str(&format!(
            "\n\t\t\t\t\t{{\n\t\t\t\t\t\t_class = \"{class}\"\n\t\t\t\t\t\tchildren = \n\t\t\t\t\t\t[\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintSlave\"\n\t\t\t\t\t\t\t\tparent_bone = \"{}\"\n\t\t\t\t\t\t\t\tweight = 1.0\n\t\t\t\t\t\t\t\trelative_origin = [ {}, {}, {} ]\n\t\t\t\t\t\t\t\trelative_angles = [ {}, {}, {} ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\t_class = \"AnimConstraintBoneInput\"\n\t\t\t\t\t\t\t\tparent_bone = \"{}\"\n\t\t\t\t\t\t\t\tweight = 1.0\n\t\t\t\t\t\t\t\trelative_origin = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t\t\t\trelative_angles = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t\t\t}},\n\t\t\t\t\t\t]\n\t\t\t\t\t\tup_vector = [ 0.0, 0.0, 0.0 ]\n\t\t\t\t\t}},",
            c.slave, n(p[0]), n(p[1]), n(p[2]), n(a[0]), n(a[1]), n(a[2]), c.target
        ));
    }
    Ok((insert(text, &nodes)?, plan.constraints.len()))
}

/// The hero model source with constraint nodes (`nodes`, written in the layout
/// above) put first into its first `AnimConstraintList`, or into a new one (the
/// first child of the `RootNode`) when the hero has none.
pub(crate) fn insert(text: &str, nodes: &str) -> Result<String> {
    let Some(at) = text.find("_class = \"AnimConstraintList\"") else {
        // A hero model without bone constraints: a new AnimConstraintList as the
        // first child of the RootNode, holding only these constraints.
        let root = text.find("_class = \"RootNode\"").ok_or_else(|| invalid("The hero's model source has no RootNode."))?;
        let children = text[root..].find("children = ").map(|k| root + k).ok_or_else(|| invalid("The hero's model source RootNode has no children."))?;
        let bracket = text[children..].find('[').map(|k| children + k).ok_or_else(|| invalid("The hero's model source RootNode children are not a list."))?;
        let mut out = String::with_capacity(text.len() + nodes.len() + 200);
        out.push_str(&text[..=bracket]);
        out.push_str("\n\t\t\t{\n\t\t\t\t_class = \"AnimConstraintList\"\n\t\t\t\tchildren = \n\t\t\t\t[");
        out.push_str(nodes);
        out.push_str("\n\t\t\t\t]\n\t\t\t},");
        out.push_str(&text[bracket + 1..]);
        return Ok(out);
    };
    let children = text[at..].find("children = ").map(|k| at + k).ok_or_else(|| invalid("The hero's AnimConstraintList has no children."))?;
    let bracket = text[children..].find('[').map(|k| children + k).ok_or_else(|| invalid("The hero's AnimConstraintList children are not a list."))?;
    let mut out = String::with_capacity(text.len() + nodes.len());
    out.push_str(&text[..=bracket]);
    out.push_str(nodes);
    out.push_str(&text[bracket + 1..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_preparation::own_arms::{Constraint, Plan};
    fn plan() -> Plan {
        let rest = |slave: &str, target: &str, kind: &str| Constraint {
            kind: kind.into(), slave: slave.into(), target: target.into(), slave_position: [1., 2., 3.], slave_rotation: [0., 0., 0., 1.], up: None, aim_offset: None,
        };
        let mut aim = rest("dmb_own_arm_upper_L", "dmb_own_hf_elbow_L", "aim");
        aim.up = Some("dmb_own_hf_up_arm_upper_L".into());
        aim.aim_offset = Some([0., 0., 0., 1.]);
        Plan { constraints: vec![rest("dmb_own_clavicle_L", "clavicle_L", "orient"), aim, rest("dmb_own_hand_L", "dmb_own_hf_hand_L", "point")], ..Default::default() }
    }
    /// A hero without bone constraints gets a list of its own as the RootNode's
    /// first child; a hero with a list keeps its own constraints after the new ones.
    #[test]
    fn constraints_go_into_the_hero_list_or_a_new_one() {
        let bare = "{\n\trootNode = \n\t{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n\t\t\t{ _class = \"Skeleton\" },\n\t\t]\n\t}\n}\n";
        let (text, count) = with_constraints(bare, &plan()).unwrap();
        assert_eq!(count, 3);
        let list = text.find("_class = \"AnimConstraintList\"").unwrap();
        assert!(list < text.find("_class = \"Skeleton\"").unwrap(), "the new list comes first");
        let order: Vec<usize> = ["AnimConstraintOrient", "AnimConstraintAim", "AnimConstraintPoint"].iter().map(|c| text.find(&format!("_class = \"{c}\"")).unwrap()).collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "constraints keep the plan's order");
        assert!(text.contains("parent_bone = \"dmb_own_hf_up_arm_upper_L\"\n\t\t\t\t\t\t\t\tweight = 0.0") && text.contains("up_type = 2"));
        let own = "{\n\trootNode = \n\t{\n\t\t_class = \"RootNode\"\n\t\tchildren = \n\t\t[\n\t\t\t{\n\t\t\t\t_class = \"AnimConstraintList\"\n\t\t\t\tchildren = \n\t\t\t\t[\n\t\t\t\t\t{ _class = \"AnimConstraintTiltTwist\" },\n\t\t\t\t]\n\t\t\t},\n\t\t]\n\t}\n}\n";
        let (text, _) = with_constraints(own, &plan()).unwrap();
        assert_eq!(text.matches("_class = \"AnimConstraintList\"").count(), 1);
        assert!(text.find("AnimConstraintPoint").unwrap() < text.find("AnimConstraintTiltTwist").unwrap());
        let mut bad = plan();
        bad.constraints[1].up = None;
        assert!(with_constraints(own, &bad).is_err(), "an aim constraint needs its up bone");
    }
}