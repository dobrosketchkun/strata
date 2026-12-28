use super::*;
use serde_json::{json, Value};
use terrain::{generate_with, CH, CW};

fn edited(change: impl FnOnce(&mut Value)) -> Result<Map, String> {
    let mut json: Value = serde_json::from_str(DEFAULT).unwrap();
    change(&mut json);
    Map::parse(&json.to_string(), Some("amber"))
}
#[test]
fn cosmetic_and_unused_changes_preserve_the_save_slot() {
    let mut doc: Value = serde_json::from_str(DEFAULT).unwrap();
    doc["biomes"]["Amber"]["height"] = json!(550);
    doc["biomes"]["Rime"]["name"] = json!("Ice");
    doc["structures"]["still"][0]["paint"] = json!("wood");
    doc["default"] = json!("amber");
    let source = doc.to_string();
    assert_eq!(Map::parse(&source, Some("classic")).unwrap().key, 0);
    assert_ne!(
        Map::parse(&source, None).unwrap().key,
        Map::parse(DEFAULT, Some("amber")).unwrap().key
    );
}
#[test]
fn stock_depths_and_variable_layers_repeat_after_the_landing() {
    let m = Map::parse(DEFAULT, None).unwrap();
    assert_eq!(m.key, 0);
    for (y, id) in [
        (-446, "Pines"),
        (-445, "Sump"),
        (259, "Sump"),
        (260, "Rime"),
        (640, "Bloom"),
        (1020, "Caldera"),
        (1400, "Rime"),
    ] {
        assert_eq!(m.at(y).id, id);
        assert!(m.edge(y) > y);
        assert_ne!(m.at(m.edge(y)).id, id);
    }
    let m = edited(|j| {
        j["biomes"]["Amber"]["height"] = json!(501);
        j["layouts"]["amber"] = json!(["Amber", "Bloom"]);
    })
    .unwrap();
    assert_ne!(m.key, 0);
    assert_eq!(m.at(760).id, "Amber");
    assert_eq!(m.at(761).id, "Bloom");
    assert_eq!(m.edge(761), 1141);
    assert_eq!(m.at(1141).id, "Amber");
    assert_eq!(m.edge(1141), 1642);
}
#[test]
fn custom_structure_at_negative_chunk_corner_is_independent_of_generation_order() {
    let m = edited(|j| {
        j["structures"]["box"] = json!([
            {"paint":"wall","at":[-4,-4],"size":[8,8]},
            {"paint":"Brine","at":[-3,-3],"size":[6,6]}
        ]);
        j["biomes"]["Amber"]["landmarks"] = json!([["box", -224, -10]]);
    })
    .unwrap();
    // Center (-80,480) touches four pages.
    let keys = [(-2, 7), (-1, 7), (-2, 8), (-1, 8)];
    let pages = keys.map(|key| generate_with(&m, 37, key));
    for ((cx, cy), p) in keys.into_iter().zip(pages).rev() {
        let again = generate_with(&m, 37, (cx, cy));
        assert_eq!(p.cells, again.cells);
        assert!(p
            .p
            .iter()
            .map(|p| (p.p, p.kind))
            .eq(again.p.iter().map(|p| (p.p, p.kind))));
        let mut count = 0;
        for j in 0..CH {
            for i in 0..CW {
                let (x, y) = (cx * CW + i + 80, cy * CH + j - 480);
                if !(-4..4).contains(&x) || !(-4..4).contains(&y) {
                    continue;
                }
                let border = matches!(x, -4 | 3) || matches!(y, -4 | 3);
                assert_eq!(
                    p.cells[(i + j * CW) as usize],
                    if border { WALL } else { AIR }
                );
                if !border {
                    assert!(p
                        .p
                        .iter()
                        .any(|q| cell(q.p) == (i, j) && q.kind == Kind::Brine));
                    count += 1;
                }
            }
        }
        assert_eq!(count, 9);
    }
}
#[test]
fn bad_layers_stamps_and_references_fail_before_streaming() {
    assert!(Map::parse(DEFAULT, Some("missing")).is_err());
    for (path, value) in [
        ("/biomes/Amber/height", json!(0)),
        ("/biomes/Amber/scale", json!([90, -3])),
        ("/biomes/Amber/deposits", json!([])),
        ("/biomes/Amber/pocket_threshold", json!(-1)),
        ("/biomes/Amber/creatures", json!(["missing"])),
        ("/biomes/Amber/encounters", json!([["Wing", 0, 0]])),
        ("/biomes/Amber/structures", json!(["missing"])),
        ("/layouts/amber", json!(["Amber", "Amber"])),
        ("/structures/still/0/paint", json!("unknown")),
        ("/structures/still/0/size", json!([2147483647, 5])),
    ] {
        assert!(
            edited(|j| *j.pointer_mut(path).unwrap() = value).is_err(),
            "{path}"
        );
    }
}
#[test]
fn authored_terrain_and_materials_affect_distant_pages() {
    let make = |opening| {
        edited(|j| {
            let layer = &mut j["biomes"]["Amber"];
            layer["opening"] = json!(opening);
            layer["structures"] = json!([]);
            layer["pockets"] = json!(["Blood"]);
            layer["pocket_threshold"] = json!(0.5);
        })
        .unwrap()
    };
    let a = make(0.);
    let b = make(0.5);
    assert_ne!(a.key, b.key);
    let mut solid = [0, 0];
    let mut blood = 0;
    for x in 25..35 {
        for (i, map) in [&a, &b].into_iter().enumerate() {
            let page = generate_with(map, 37, (x, 7));
            solid[i] += page.cells.iter().filter(|&&c| c != AIR).count();
            assert!(page.p.iter().all(|q| q.kind == Kind::Blood));
            blood += page.p.len();
        }
    }
    assert!(solid[0] > solid[1] && blood > 0);
}
