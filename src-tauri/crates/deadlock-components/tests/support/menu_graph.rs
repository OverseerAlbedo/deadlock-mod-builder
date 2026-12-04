//! A hero's menu graph DATA built from the numbers of a decoded menu graph
//! (its shape, never its bytes): one state machine on the control value
//! `base_state`, per state one clip node, the conditions as ID comparisons.
#![allow(dead_code)]
use deadlock_resource::{Kind, Value};

/// One state of the machine: the IDs its condition compares with, whether
/// the state has an entry condition (one game state has none, only the
/// transitions into it), how many FollowBone nodes sit above its clip, and
/// its clip (a game path).
pub struct State<'a> {
    pub ids: &'a [&'a str],
    pub entry: bool,
    pub follow: usize,
    pub clip: &'a str,
}
pub fn state<'a>(ids: &'a [&'a str], clip: &'a str) -> State<'a> {
    State { ids, entry: true, follow: 0, clip }
}

fn s(text: &str) -> Value {
    Value::new(Kind::String(text.into()))
}
fn i(n: i64) -> Value {
    Value::new(Kind::I64(n))
}
fn obj(rows: Vec<(&str, Value)>) -> Value {
    Value::new(Kind::Object(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}
fn arr(items: Vec<Value>) -> Value {
    Value::new(Kind::Array(items))
}

/// The graph's DATA root. Clip paths are written as the game writes them
/// (`.vnmclip`, without `_c`), each once in `m_resources`.
pub fn graph(states: &[State]) -> Value {
    let mut resources: Vec<String> = vec![];
    for st in states {
        let path = st.clip.trim_end_matches("_c").to_string();
        if !resources.contains(&path) {
            resources.push(path);
        }
    }
    // Node 0: the control value; node 1: the machine; then per state its
    // state node, follow-bone nodes, clip node and condition node.
    let mut nodes: Vec<Value> = vec![obj(vec![("_class", s("CNmControlParameterIDNode::CDefinition")), ("m_nNodeIdx", i(0))])];
    let mut placed = vec![]; // (state node, condition node)
    let mut next = 2i64;
    let mut body = vec![];
    for st in states {
        let state_node = next;
        next += 1;
        body.push(obj(vec![("_class", s("CNmStateNode::CDefinition")), ("m_nNodeIdx", i(state_node)), ("m_nChildNodeIdx", i(next)), ("m_bIsOffState", Value::new(Kind::Bool(false)))]));
        for _ in 0..st.follow {
            body.push(obj(vec![("_class", s("CNmFollowBoneNode::CDefinition")), ("m_nNodeIdx", i(next)), ("m_nChildNodeIdx", i(next + 1)), ("m_bone", s("weapon"))]));
            next += 1;
        }
        let slot = resources.iter().position(|r| *r == st.clip.trim_end_matches("_c")).unwrap() as i64;
        body.push(obj(vec![("_class", s("CNmClipNode::CDefinition")), ("m_nNodeIdx", i(next)), ("m_bAllowLooping", Value::new(Kind::Bool(false))), ("m_nDataSlotIdx", i(slot))]));
        next += 1;
        let condition = next;
        next += 1;
        body.push(obj(vec![
            ("_class", s("CNmIDComparisonNode::CDefinition")),
            ("m_nNodeIdx", i(condition)),
            ("m_nInputValueNodeIdx", i(0)),
            ("m_comparison", s("Matches")),
            ("m_comparisionIDs", arr(st.ids.iter().map(|x| s(x)).collect())),
        ]));
        placed.push((state_node, condition));
    }
    let definitions = states
        .iter()
        .enumerate()
        .map(|(k, st)| {
            let transitions = (0..states.len())
                .filter(|&t| t != k)
                .map(|t| obj(vec![("m_nTargetStateIdx", i(t as i64)), ("m_nConditionNodeIdx", i(placed[t].1)), ("m_nTransitionNodeIdx", i(-1)), ("m_bCanBeForced", Value::new(Kind::Bool(false)))]))
                .collect();
            obj(vec![("m_nStateNodeIdx", i(placed[k].0)), ("m_nEntryConditionNodeIdx", i(if st.entry { placed[k].1 } else { -1 })), ("m_transitionDefinitions", arr(transitions))])
        })
        .collect();
    nodes.push(obj(vec![("_class", s("CNmStateMachineNode::CDefinition")), ("m_nNodeIdx", i(1)), ("m_stateDefinitions", arr(definitions))]));
    nodes.extend(body);
    obj(vec![
        ("m_variationID", s("test")),
        ("m_nRootNodeIdx", i(1)),
        ("m_controlParameterIDs", arr(vec![s("base_state")])),
        ("m_resources", arr(resources.iter().map(|r| Value { annotation: deadlock_resource::value::Annotation::Resource, kind: Kind::String(r.clone()) }).collect())),
        ("m_nodes", arr(nodes)),
    ])
}

/// The six states every menu graph of the game has, in the game's order
/// (shop, hero info, main menu without an entry condition, matchmaking,
/// hero select, and hero reveal with its clip under two follow-bone nodes),
/// with the clip of each.
pub fn game_shape<'a>(shop: &'a str, info: &'a str, main: &'a str, matchmaking: &'a str, select: &'a str, reveal: &'a str) -> Vec<State<'a>> {
    vec![
        state(&["shop"], shop),
        state(&["hero_info"], info),
        State { ids: &["main_menu", ""], entry: false, follow: 0, clip: main },
        state(&["matchmaking"], matchmaking),
        state(&["hero_select"], select),
        State { ids: &["hero_reveal"], entry: true, follow: 2, clip: reveal },
    ]
}
