//! Comando interactivo de inserción de símbolos.
//!
//! Flujo: `Designación <-K1>:` (Enter acepta la sugerida) → `Punto de inserción:`.

use crate::blocks;
use elec_engine::symbols::{outline, Symbol};
use elec_engine::Designation;
use ocs_plugin_api::host::{
    CommandStep, EntityType, InteractiveCommand, InteractiveInputKind, PreviewWire,
};

enum Stage {
    Tag,
    Point,
}

/// Calcula el número de orden de un contacto según su designación final.
pub type OrdinalFn = Box<dyn Fn(&str) -> u32 + Send>;

pub struct InsertSymbol {
    sym: Symbol,
    tag: String,
    ordinal: OrdinalFn,
    /// Número de borne fijado a mano (`X1:5`).
    number: Option<u32>,
    stage: Stage,
    error: Option<String>,
}

impl InsertSymbol {
    pub fn new(sym: Symbol, suggested: String, ordinal: OrdinalFn) -> Self {
        Self { sym, tag: suggested, ordinal, number: None, stage: Stage::Tag, error: None }
    }

    /// Aplica el texto tecleado como designación. Acepta `K5` sin el guion y,
    /// en bornes, `X1:5` para fijar el número.
    pub fn set_tag(&mut self, text: &str) -> Result<(), String> {
        let mut t = text.trim();
        self.number = None;
        if self.sym.is_terminal_block() {
            if let Some((tag, n)) = t.rsplit_once(':') {
                self.number = Some(n.trim().parse().ok().filter(|n| *n > 0).ok_or_else(|| format!("Número de borne inválido «{n}»"))?);
                t = tag;
            }
        }
        let t = if t.starts_with(['-', '=', '+']) { t.to_string() } else { format!("-{t}") };
        let d = Designation::parse(&t).map_err(|e| format!("Designación inválida «{text}»: {e:?}"))?;
        self.tag = d.to_string();
        Ok(())
    }
}

impl InteractiveCommand for InsertSymbol {
    fn prompt(&self) -> String {
        let err = self.error.as_deref().map(|e| format!("{e}. ")).unwrap_or_default();
        match self.stage {
            Stage::Tag if self.sym.is_terminal_block() => {
                format!("{err}{} — regleta[:número] <{}:{}>:", self.sym.name, self.tag, (self.ordinal)(&self.tag))
            }
            Stage::Tag => format!("{err}{} — designación <{}>:", self.sym.name, self.tag),
            Stage::Point => format!("Punto de inserción de {}:", self.tag),
        }
    }

    fn input_kind(&self) -> InteractiveInputKind {
        match self.stage {
            Stage::Tag => InteractiveInputKind::FreeText,
            Stage::Point => InteractiveInputKind::Point,
        }
    }

    fn on_text_input(&mut self, text: &str) -> CommandStep {
        if matches!(self.stage, Stage::Tag) {
            if text.trim().is_empty() {
                self.stage = Stage::Point;
            } else {
                match self.set_tag(text) {
                    Ok(()) => {
                        self.error = None;
                        self.stage = Stage::Point;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        CommandStep::NeedPoint
    }

    fn on_enter(&mut self) -> CommandStep {
        match self.stage {
            Stage::Tag => {
                self.stage = Stage::Point;
                CommandStep::NeedPoint
            }
            Stage::Point => CommandStep::Cancel,
        }
    }

    fn on_point(&mut self, pt: [f64; 3]) -> CommandStep {
        if matches!(self.stage, Stage::Tag) {
            // Clic sin teclear designación: se usa la sugerida.
            self.stage = Stage::Point;
        }
        let ordinal = match self.number {
            Some(n) => n,
            None if self.sym.is_ordinal_contact() || self.sym.is_terminal_block() => (self.ordinal)(&self.tag),
            None => 0,
        };
        CommandStep::CommitAndEnd(EntityType::Insert(blocks::make_insert(&self.sym, pt, &self.tag, ordinal)))
    }

    fn on_cursor_move(&mut self, pt: [f64; 3]) -> Vec<PreviewWire> {
        outline(&self.sym, [pt[0], pt[1]])
            .into_iter()
            .map(|poly| PreviewWire::Polyline {
                points: poly.into_iter().map(|p| [p[0], p[1], pt[2]]).collect(),
                color: None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(id: &str) -> InsertSymbol {
        InsertSymbol::new(elec_engine::symbols::find(id).unwrap(), "-K1".into(), Box::new(|_| 2))
    }

    #[test]
    fn enter_accepts_suggestion_then_point_commits() {
        let mut c = cmd("IEC_BOBINA");
        assert!(c.prompt().contains("<-K1>"));
        assert!(matches!(c.on_enter(), CommandStep::NeedPoint));
        match c.on_point([10.0, 20.0, 0.0]) {
            CommandStep::CommitAndEnd(EntityType::Insert(i)) => {
                assert_eq!(i.block_name, "OCS_IEC_BOBINA");
                assert_eq!(i.attributes[0].value, "-K1");
                assert_eq!(i.attributes[0].insertion_point.x, 1.0);
                assert_eq!(i.attributes[1].value, "A1");
            }
            _ => panic!("se esperaba un Insert"),
        }
        let mut c = cmd("IEC_CONTACTO_NA");
        c.on_enter();
        match c.on_point([0.0, 0.0, 0.0]) {
            CommandStep::CommitAndEnd(EntityType::Insert(i)) => {
                let v: Vec<_> = i.attributes.iter().map(|a| a.value.as_str()).collect();
                assert_eq!(v, vec!["-K1", "23", "24"]);
            }
            _ => panic!("se esperaba un Insert"),
        }
    }

    #[test]
    fn typed_tag_without_dash_and_invalid_tag() {
        let mut c = cmd("IEC_LAMPARA");
        c.on_text_input("+tc1-h4");
        assert_eq!(c.tag, "+TC1-H4");
        let mut c = cmd("IEC_LAMPARA");
        c.on_text_input("h 4");
        assert!(c.prompt().starts_with("Designación inválida"));
        c.on_text_input("H5");
        assert_eq!(c.tag, "-H5");
        assert!(c.prompt().starts_with("Punto de inserción"));
    }

    #[test]
    fn preview_follows_cursor() {
        let mut c = cmd("IEC_BOBINA");
        let w = c.on_cursor_move([100.0, 0.0, 0.0]);
        assert_eq!(w.len(), 6);
    }
}
