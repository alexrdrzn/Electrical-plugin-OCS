//! `EL_LADDER`: dibuja una escalera IEC (rieles + banda de columnas).
//!
//! Flujo: `Hoja <n>:` → `Rieles <L+,M>:` → `Columnas <10>:` → `Esquina superior izquierda:`.
//! `EL_LADDER` propone `L+,M` (control) y `EL_LADDER3F` `L1,L2,L3,PE` (fuerza).

use crate::{blocks, xdata};
use elec_engine::ladder::Ladder;
use elec_engine::symbols::outline;
use ocs_plugin_api::host::{
    CommandStep, EntityType, InteractiveCommand, InteractiveInputKind, PreviewWire,
};

pub const LAYER: &str = "EL_ESCALERA";

enum Stage {
    Sheet,
    Rails,
    Columns,
    Point,
}

pub struct LadderCmd {
    sheet: u32,
    rails: Vec<String>,
    columns: u32,
    stage: Stage,
    error: Option<String>,
}

impl LadderCmd {
    pub fn new(next_sheet: u32, rails: &[&str]) -> Self {
        Self {
            sheet: next_sheet,
            rails: rails.iter().map(|s| s.to_string()).collect(),
            columns: 10,
            stage: Stage::Sheet,
            error: None,
        }
    }

    fn ladder(&self, at: [f64; 3]) -> Ladder {
        let rails: Vec<&str> = self.rails.iter().map(String::as_str).collect();
        Ladder::with_rails(self.sheet, [at[0], at[1]], self.columns, &rails)
    }

    /// Entidades de la escalera; el riel superior (la primera) lleva el XDATA.
    pub fn entities(ladder: &Ladder) -> Vec<EntityType> {
        let mut ents = blocks::prims_to_entities(&ladder.geometry(), [0.0, 0.0]);
        for e in &mut ents {
            match e {
                EntityType::Line(l) => l.common.layer = LAYER.into(),
                EntityType::Text(t) => t.common.layer = LAYER.into(),
                _ => {}
            }
        }
        if let Some(EntityType::Line(top)) = ents.first_mut() {
            top.common.extended_data.upsert_record(xdata::record(ladder.to_pairs()));
        }
        ents
    }

    fn parse_positive(text: &str, max: u32) -> Option<u32> {
        text.trim().parse().ok().filter(|n| (1..=max).contains(n))
    }
}

impl InteractiveCommand for LadderCmd {
    fn prompt(&self) -> String {
        let err = self.error.as_deref().map(|e| format!("{e}. ")).unwrap_or_default();
        match self.stage {
            Stage::Sheet => format!("{err}Escalera — hoja <{}>:", self.sheet),
            Stage::Rails => format!("{err}Rieles, de arriba abajo <{}>:", self.rails.join(",")),
            Stage::Columns => format!("{err}Columnas <{}>:", self.columns),
            Stage::Point => "Esquina superior izquierda (inicio del riel superior):".into(),
        }
    }

    fn input_kind(&self) -> InteractiveInputKind {
        match self.stage {
            Stage::Point => InteractiveInputKind::Point,
            Stage::Rails => InteractiveInputKind::FreeText,
            _ => InteractiveInputKind::SingleToken,
        }
    }

    fn on_text_input(&mut self, text: &str) -> CommandStep {
        let empty = text.trim().is_empty();
        match self.stage {
            Stage::Sheet => match (empty, Self::parse_positive(text, 9999)) {
                (true, _) => self.stage = Stage::Rails,
                (_, Some(n)) => {
                    self.sheet = n;
                    self.error = None;
                    self.stage = Stage::Rails;
                }
                _ => self.error = Some(format!("Hoja inválida «{}»", text.trim())),
            },
            // Un número aquí son las columnas: se conservan los rieles por defecto.
            Stage::Rails if !empty && text.trim().parse::<u32>().is_ok() => {
                self.stage = Stage::Columns;
                return self.on_text_input(text);
            }
            Stage::Rails => match (empty, Ladder::parse_rails(text)) {
                (true, _) => self.stage = Stage::Columns,
                (_, Some(r)) => {
                    self.rails = r;
                    self.error = None;
                    self.stage = Stage::Columns;
                }
                _ => self.error = Some(format!("Rieles inválidos «{}» (p. ej. L1,L2,L3,PE)", text.trim())),
            },
            Stage::Columns => match (empty, Self::parse_positive(text, 99)) {
                (true, _) => self.stage = Stage::Point,
                (_, Some(n)) => {
                    self.columns = n;
                    self.error = None;
                    self.stage = Stage::Point;
                }
                _ => self.error = Some(format!("Columnas inválidas «{}» (1–99)", text.trim())),
            },
            Stage::Point => {}
        }
        CommandStep::NeedPoint
    }

    fn on_enter(&mut self) -> CommandStep {
        self.stage = match self.stage {
            Stage::Sheet => Stage::Rails,
            Stage::Rails => Stage::Columns,
            Stage::Columns => Stage::Point,
            Stage::Point => return CommandStep::Cancel,
        };
        CommandStep::NeedPoint
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        if !matches!(self.stage, Stage::Point) {
            self.stage = Stage::Point;
        }
        CommandStep::CommitManyAndEnd(Self::entities(&self.ladder(pt)))
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        if !matches!(self.stage, Stage::Point) {
            return Vec::new();
        }
        let geo = self.ladder(pt).geometry();
        let sym = elec_engine::symbols::Symbol {
            id: "",
            name: "",
            block: "",
            kind: elec_engine::DeviceKind::Other,
            class: "",
            inherits_tag: false,
            prims: geo,
            terminals: vec![],
            attrs: vec![],
        };
        outline(&sym, [0.0, 0.0])
            .into_iter()
            .map(|p| PreviewWire::Polyline { points: p.into_iter().map(|q| [q[0], q[1], pt[2]]).collect(), color: None })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_and_commit() {
        let mut c = LadderCmd::new(2, elec_engine::ladder::CONTROL_RAILS);
        assert!(c.prompt().contains("<2>"));
        c.on_text_input("abc");
        assert!(c.prompt().starts_with("Hoja inválida"));
        c.on_text_input("5");
        assert!(c.prompt().contains("<L+,M>"));
        c.on_text_input("L1,L1");
        assert!(c.prompt().starts_with("Rieles inválidos"));
        c.on_text_input("l1 l2 l3 pe");
        c.on_text_input("");
        assert_eq!((c.sheet, c.columns), (5, 10));
        assert_eq!(c.rails, vec!["L1", "L2", "L3", "PE"]);
        match c.on_point([0.0, 200.0, 0.0]) {
            CommandStep::CommitManyAndEnd(ents) => {
                let EntityType::Line(top) = &ents[0] else { panic!() };
                let rec = top.common.extended_data.get_record(xdata::APP).unwrap();
                let back = Ladder::from_pairs(xdata::pairs(rec)).unwrap();
                assert_eq!(back.sheet, 5);
                assert_eq!(back.origin, [0.0, 200.0]);
                assert!(ents.iter().all(|e| match e {
                    EntityType::Line(l) => l.common.layer == LAYER,
                    EntityType::Text(t) => t.common.layer == LAYER,
                    _ => false,
                }));
            }
            _ => panic!(),
        }
    }

    #[test]
    fn number_at_rails_means_columns() {
        let mut c = LadderCmd::new(1, elec_engine::ladder::POWER_RAILS);
        c.on_text_input("3");
        c.on_text_input("6");
        assert_eq!((c.sheet, c.columns), (3, 6));
        assert_eq!(c.rails, vec!["L1", "L2", "L3", "PE"]);
        assert!(matches!(c.stage, Stage::Point));
    }
}
