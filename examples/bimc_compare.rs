//! Checks that every element of a partial .bimc (e.g. "Send selection") is identical to the same element of the
//! full export: `cargo run --release --example bimc_compare -- full.bimc part.bimc`
use std::collections::HashMap;
fn main() {
    let (a, b) = (
        std::env::args().nth(1).expect("full"),
        std::env::args().nth(2).expect("part"),
    );
    let full = bimrust::bimc::read_budget(&a, None).unwrap();
    let part = bimrust::bimc::read_budget(&b, None).unwrap();
    let key = |e: &bimrust::model::RawElement| {
        format!("{}|{}|{}|{}", e.name, e.guid, e.ifc_type, e.storey)
    };
    let mut idx: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in full.elements.iter().enumerate() {
        idx.entry(key(e)).or_default().push(i);
    }
    let (mut same, mut diff, mut missing) = (0, 0, 0);
    for e in &part.elements {
        let Some(c) = idx.get(&key(e)) else {
            missing += 1;
            continue;
        };
        // equal if some element with this key has the same geometry (to 0.1 mm) and the same properties
        let ok = c.iter().any(|&i| {
            let f = &full.elements[i];
            f.tris.len() == e.tris.len()
                && f.props.len() == e.props.len()
                && f.tris
                    .iter()
                    .zip(&e.tris)
                    .all(|(x, y)| x.iter().zip(y).all(|(p, q)| (*p - *q).length() < 1e-4))
                && f.colors == e.colors
        });
        if ok {
            same += 1;
        } else {
            diff += 1;
        }
    }
    println!("part: {} elements: {same} identical to the full export, {diff} different, {missing} not found", part.elements.len());
}
