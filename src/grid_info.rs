//! Grids and levels written by the readers in the model info (`~grids`, `~levels`).
//!
//! The IFC reader (`src/ifc.rs`) and the Revit add-in (`revit-addin/ModelLevels.cs`) write the same JSON, in source
//! coordinates: `[[name, [x, y, z], [x, y, z]], ...]` for the grids and `[[name, z], ...]` for the levels.
//! `src/app/grids.rs` turns them into the scene coordinates.

/// Grids from a `~grids` value: (name, end 1, end 2). An unreadable value gives no grids.
pub(crate) fn parse_grids(v: &str) -> Vec<(String, [f64; 3], [f64; 3])> {
    serde_json::from_str(v).unwrap_or_default()
}

/// Levels from a `~levels` value: (name, elevation). An unreadable value gives no levels.
pub(crate) fn parse_levels(v: &str) -> Vec<(String, f64)> {
    serde_json::from_str(v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_revit_addin_writes() {
        // the values as `ModelLevels.Add` writes them: four decimals, invariant culture (a dot)
        let levels = parse_levels(r#"[["Level 1",0.0000],["Nivel 2",3500.0000],["Roof",-0.5000]]"#);
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[1], ("Nivel 2".to_string(), 3500.0));
        assert_eq!(levels[2].1, -0.5);

        let grids = parse_grids(
            r#"[["1",[0.0000,0.0000,-500.0000],[40000.0000,0.0000,-500.0000]],["A \"x\"",[1.0000,2.0000,3.0000],[4.0000,5.0000,6.0000]]]"#,
        );
        assert_eq!(grids.len(), 2);
        assert_eq!(grids[0].0, "1");
        assert_eq!(grids[0].2, [40000.0, 0.0, -500.0]);
        assert_eq!(grids[1].0, "A \"x\"");
        assert_eq!(grids[1].1, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn unreadable_values_give_nothing() {
        assert!(parse_levels("").is_empty());
        assert!(parse_levels("[[\"a\"]").is_empty());
        assert!(parse_levels(r#"[{"name":"a","z":1}]"#).is_empty());
        assert!(parse_grids("").is_empty());
        assert!(parse_grids(r#"[["A",[0,0,0]]]"#).is_empty());
    }
}
