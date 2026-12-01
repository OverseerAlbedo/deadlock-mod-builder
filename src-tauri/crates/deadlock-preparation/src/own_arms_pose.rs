//! The model's own arms in a pose (`own_arms::Plan`): the plan's bone
//! constraints evaluated on a pose of the hero, for the views that play the
//! hero's animations on the prepared character (the movement preview and the
//! Motion page's player). Nothing here changes a build.
//!
//! The constraints are evaluated in the plan's order, as the game evaluates the
//! list the build writes (the plan's constraints come before the hero's own in
//! that list). The compiled offsets of these constraints are identity, so:
//! - orient: the slave takes the target's model-space turn and keeps the place
//!   its parent gives it;
//! - point: the slave takes the target's model-space place and keeps its turn;
//! - aim: the slave's turn is `own_arms::aim_frame(slave, target, up)` times the
//!   aim offset, at the place its parent gives it.
//!
//! A slave keeps its new place relative to its parent afterwards, so what
//! hangs from it (fingers, carried points, kept moving parts) follows it, and a
//! later constraint that moves an ancestor carries it along. The hero's own
//! constraints (twist helpers and the like) are not evaluated here, as the
//! views never did.
use crate::own_arms::{aim_frame, from_axes, Plan, PREFIX};
use crate::{invalid, Result};
use deadlock_skeleton::transforms::{Matrix4, PreparedBone};
use std::collections::BTreeMap;

type V = [f64; 3];
type Q = [f64; 4];

/// Whether the prepared character carries the model's own arms (bones the plan adds).
pub fn has_own_arms(target: &[PreparedBone]) -> bool {
    target.iter().any(|b| b.name.starts_with(PREFIX))
}

fn mul(a: &Matrix4, b: &Matrix4) -> Matrix4 {
    let mut m = [[0.; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}
/// The inverse of an affine matrix (any 3x3 part with a non-zero determinant).
fn inverse(m: &Matrix4) -> Option<Matrix4> {
    let a = |r: usize, c: usize| m[r][c];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-18 || !det.is_finite() {
        return None;
    }
    let mut r = [[0.; 4]; 4];
    r[0][0] = (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) / det;
    r[0][1] = (a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2)) / det;
    r[0][2] = (a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1)) / det;
    r[1][0] = (a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2)) / det;
    r[1][1] = (a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0)) / det;
    r[1][2] = (a(0, 2) * a(1, 0) - a(0, 0) * a(1, 2)) / det;
    r[2][0] = (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0)) / det;
    r[2][1] = (a(0, 1) * a(2, 0) - a(0, 0) * a(2, 1)) / det;
    r[2][2] = (a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0)) / det;
    for i in 0..3 {
        r[i][3] = -(0..3).map(|k| r[i][k] * m[k][3]).sum::<f64>();
    }
    r[3][3] = 1.;
    Some(r)
}
fn local(position: V, rotation: Q, scale: f64) -> Matrix4 {
    let mut m = rotation_matrix(rotation, [scale; 3]);
    m[0][3] = position[0];
    m[1][3] = position[1];
    m[2][3] = position[2];
    m
}
/// A rotation (x, y, z, w) with each column scaled by `sizes`, at the origin.
fn rotation_matrix(q: Q, sizes: V) -> Matrix4 {
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    let [x, y, z, w] = q.map(|v| v / n);
    let r = [
        [1. - 2. * (y * y + z * z), 2. * (x * y - z * w), 2. * (x * z + y * w)],
        [2. * (x * y + z * w), 1. - 2. * (x * x + z * z), 2. * (y * z - x * w)],
        [2. * (x * z - y * w), 2. * (y * z + x * w), 1. - 2. * (x * x + y * y)],
    ];
    let mut m = [[0.; 4]; 4];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = r[i][j] * sizes[j];
        }
    }
    m[3][3] = 1.;
    m
}
fn position(m: &Matrix4) -> V {
    [m[0][3], m[1][3], m[2][3]]
}
fn column(m: &Matrix4, c: usize) -> V {
    [m[0][c], m[1][c], m[2][c]]
}
fn length(v: V) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
/// The sizes of a matrix's three columns (its scale).
fn sizes(m: &Matrix4) -> V {
    [0, 1, 2].map(|c| length(column(m, c)))
}
/// The turn of a matrix, from its columns made unit length.
fn turn(m: &Matrix4) -> Q {
    let unit = |c: usize| {
        let v = column(m, c);
        let n = length(v).max(1e-12);
        v.map(|x| x / n)
    };
    from_axes(unit(0), unit(1), unit(2))
}
/// A matrix with the turn `q`, the column sizes of `like` and the place `at`.
fn placed(q: Q, like: &Matrix4, at: V) -> Matrix4 {
    let mut m = rotation_matrix(q, sizes(like));
    m[0][3] = at[0];
    m[1][3] = at[1];
    m[2][3] = at[2];
    m
}
fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// One rule of the plan, by bone index.
#[derive(Debug, Clone)]
enum Rule {
    Orient { slave: usize, target: usize },
    Point { slave: usize, target: usize },
    Aim { slave: usize, target: usize, up: usize, offset: Q },
}

/// The plan's constraints bound to one prepared skeleton, ready to pose it.
#[derive(Debug, Clone)]
pub struct Evaluator {
    rules: Vec<Rule>,
    /// Per bone: its parent's index and its rest place under it.
    parents: Vec<Option<usize>>,
    binds: Vec<Matrix4>,
    names: Vec<String>,
    /// Per bone: the bones below it, in skeleton order.
    below: Vec<Vec<usize>>,
}

/// What one rule did to a pose: the slave's place before and after it
/// (`Evaluator::pose_traced`, for checks).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub kind: &'static str,
    pub slave: String,
    pub before: V,
    pub after: V,
}

impl Evaluator {
    /// Binds `plan` to `target` (parents first, as `prepare_target` lists them).
    /// Fails when a bone the plan names is not in the skeleton.
    pub fn new(plan: &Plan, target: &[PreparedBone]) -> Result<Self> {
        let index: BTreeMap<&str, usize> = target.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
        let at = |name: &str| index.get(name).copied().ok_or_else(|| invalid(format!("own arms: the prepared model has no bone {name}")));
        let parents: Vec<Option<usize>> = target.iter().map(|b| b.parent.as_deref().and_then(|p| index.get(p).copied())).collect();
        if parents.iter().enumerate().any(|(i, p)| p.is_some_and(|p| p >= i)) {
            return Err(invalid("own arms: the prepared skeleton does not list parents first"));
        }
        let mut rules = vec![];
        for c in &plan.constraints {
            let (slave, target) = (at(&c.slave)?, at(&c.target)?);
            rules.push(match c.kind.as_str() {
                "orient" => Rule::Orient { slave, target },
                "point" => Rule::Point { slave, target },
                "aim" => {
                    let (Some(up), Some(offset)) = (c.up.as_deref(), c.aim_offset) else {
                        return Err(invalid("An own-arm aim constraint has no aim offset or up bone."));
                    };
                    Rule::Aim { slave, target, up: at(up)?, offset }
                }
                other => return Err(invalid(format!("Unknown own-arm constraint kind: {other}"))),
            });
        }
        let mut below = vec![vec![]; target.len()];
        for i in 0..target.len() {
            let mut p = parents[i];
            while let Some(k) = p {
                below[k].push(i);
                p = parents[k];
            }
        }
        Ok(Self {
            rules,
            parents,
            binds: target.iter().map(|b| local(b.local_position, b.local_rotation, b.local_scale)).collect(),
            names: target.iter().map(|b| b.name.clone()).collect(),
            below,
        })
    }

    /// `held` (model-space joints of a pose, as `stance::skin_matrices` takes
    /// them) with the model-space place of every bone the plan's constraints
    /// move, and of every bone below one, added. Bones of `held` are never
    /// changed. Fails on a place that is not a finite number.
    pub fn pose(&self, held: &BTreeMap<String, Matrix4>) -> Result<BTreeMap<String, Matrix4>> {
        Ok(self.pose_traced(held)?.0)
    }

    /// `pose`, and what each rule did.
    pub fn pose_traced(&self, held: &BTreeMap<String, Matrix4>) -> Result<(BTreeMap<String, Matrix4>, Vec<Step>)> {
        let n = self.names.len();
        let mut world: Vec<Matrix4> = Vec::with_capacity(n);
        let mut locals: Vec<Matrix4> = Vec::with_capacity(n);
        for i in 0..n {
            let parent = self.parents[i].map(|p| world[p]);
            match held.get(&self.names[i]) {
                Some(m) => {
                    world.push(*m);
                    locals.push(match parent.as_ref().and_then(inverse) {
                        Some(inv) => mul(&inv, m),
                        None => *m,
                    });
                }
                None => {
                    world.push(parent.map_or(self.binds[i], |p| mul(&p, &self.binds[i])));
                    locals.push(self.binds[i]);
                }
            }
        }
        let mut moved = vec![false; n];
        let mut steps = vec![];
        for rule in &self.rules {
            let (slave, kind, new) = match *rule {
                Rule::Orient { slave, target } => (slave, "orient", placed(turn(&world[target]), &world[slave], position(&world[slave]))),
                Rule::Point { slave, target } => {
                    let mut m = world[slave];
                    let at = position(&world[target]);
                    for (r, row) in m.iter_mut().take(3).enumerate() {
                        row[3] = at[r];
                    }
                    (slave, "point", m)
                }
                Rule::Aim { slave, target, up, offset } => {
                    let from = position(&world[slave]);
                    let frame = aim_frame(from, position(&world[target]), position(&world[up]));
                    (slave, "aim", placed(qmul(frame, offset), &world[slave], from))
                }
            };
            if new.iter().flatten().any(|v| !v.is_finite()) {
                return Err(invalid(format!("own arms: {} could not be posed", self.names[slave])));
            }
            steps.push(Step { kind, slave: self.names[slave].clone(), before: position(&world[slave]), after: position(&new) });
            world[slave] = new;
            locals[slave] = match self.parents[slave].and_then(|p| inverse(&world[p])) {
                Some(inv) => mul(&inv, &new),
                None => new,
            };
            moved[slave] = true;
            for &d in &self.below[slave] {
                if held.contains_key(&self.names[d]) {
                    continue;
                }
                if let Some(p) = self.parents[d] {
                    world[d] = mul(&world[p], &locals[d]);
                }
                moved[d] = true;
            }
        }
        let mut out = held.clone();
        for i in (0..n).filter(|&i| moved[i] && !held.contains_key(&self.names[i])) {
            out.insert(self.names[i].clone(), world[i]);
        }
        Ok((out, steps))
    }
}
