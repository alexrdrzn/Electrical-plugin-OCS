//! Librería de símbolos IEC 60617 como datos puros.
//!
//! Cada símbolo se describe con primitivas geométricas simples (mm), sus
//! terminales de conexión y los atributos que muestra. El plugin traduce esto
//! a un bloque DWG; el motor no conoce el formato.
//!
//! Convención: trayectorias de corriente **verticales** (estilo IEC),
//! origen del símbolo en su centro, terminales de 2 polos en (0, ±5).

use crate::DeviceKind;

/// Primitiva geométrica en coordenadas locales del símbolo (mm).
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    Line { a: [f64; 2], b: [f64; 2] },
    Circle { c: [f64; 2], r: f64 },
    /// Arco antihorario de `start` a `end` (grados).
    Arc { c: [f64; 2], r: f64, start: f64, end: f64 },
    /// Texto fijo (no editable) dentro del símbolo.
    Text { at: [f64; 2], height: f64, value: std::borrow::Cow<'static, str> },
}

/// Punto de conexión de un cable.
#[derive(Debug, Clone, PartialEq)]
pub struct Terminal {
    pub name: &'static str,
    pub at: [f64; 2],
}

/// Posición de un atributo visible (p. ej. la designación).
#[derive(Debug, Clone, PartialEq)]
pub struct AttrSlot {
    pub tag: &'static str,
    pub at: [f64; 2],
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    /// Identificador estable (se guarda en XDATA).
    pub id: &'static str,
    /// Nombre para el usuario.
    pub name: &'static str,
    /// Nombre del bloque DWG.
    pub block: &'static str,
    pub kind: DeviceKind,
    /// Letra de clase IEC 81346 para autonumerar (`K`, `S`, `H`, `M`…).
    pub class: &'static str,
    /// `true` si toma la designación de su bobina (contactos), en vez de un número nuevo.
    pub inherits_tag: bool,
    pub prims: Vec<Prim>,
    pub terminals: Vec<Terminal>,
    pub attrs: Vec<AttrSlot>,
}

fn l(a: [f64; 2], b: [f64; 2]) -> Prim {
    Prim::Line { a, b }
}

/// Línea discontinua (unión mecánica) como segmentos cortos.
fn dashed(a: [f64; 2], b: [f64; 2], dash: f64) -> Vec<Prim> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    let n = (len / (2.0 * dash)).floor().max(1.0) as usize;
    (0..n)
        .map(|i| {
            let t0 = (2 * i) as f64 * dash / len;
            let t1 = ((2 * i + 1) as f64 * dash / len).min(1.0);
            l([a[0] + dx * t0, a[1] + dy * t0], [a[0] + dx * t1, a[1] + dy * t1])
        })
        .collect()
}

/// Contacto NA vertical centrado en x.
fn no_contact(x: f64) -> Vec<Prim> {
    vec![
        l([x, 5.0], [x, 2.0]),
        l([x, -5.0], [x, -2.0]),
        l([x, -2.0], [x - 2.0, 2.5]),
    ]
}

/// Contacto NC vertical centrado en x.
fn nc_contact(x: f64) -> Vec<Prim> {
    vec![
        l([x, 5.0], [x, 2.0]),
        l([x, 2.0], [x + 1.5, 2.0]),
        l([x, -5.0], [x, -2.0]),
        l([x, -2.0], [x + 1.8, 2.6]),
    ]
}

/// Accionamiento por pulsador a la izquierda, unido al contacto en `y`.
fn pushbutton_actuator(from_x: f64, y: f64) -> Vec<Prim> {
    let mut v = dashed([from_x, y], [-4.5, y], 0.6);
    v.extend([
        l([-4.5, y - 1.0], [-4.5, y + 1.0]),
        l([-4.5, y - 1.0], [-3.9, y - 1.0]),
        l([-4.5, y + 1.0], [-3.9, y + 1.0]),
    ]);
    v
}

fn two_pole(a: &'static str, b: &'static str) -> Vec<Terminal> {
    vec![Terminal { name: a, at: [0.0, 5.0] }, Terminal { name: b, at: [0.0, -5.0] }]
}

fn tag_left(x: f64) -> Vec<AttrSlot> {
    vec![AttrSlot { tag: "TAG", at: [x, -0.9], height: 2.5 }]
}

/// Librería base IEC (MVP).
pub fn iec_library() -> Vec<Symbol> {
    let mut v = Vec::new();

    v.push(Symbol {
        id: "IEC_BOBINA",
        name: "Bobina de contactor/relé",
        block: "OCS_IEC_BOBINA",
        kind: DeviceKind::Coil,
        class: "K",
        inherits_tag: false,
        prims: vec![
            l([0.0, 5.0], [0.0, 2.0]),
            l([0.0, -5.0], [0.0, -2.0]),
            l([-3.0, -2.0], [3.0, -2.0]),
            l([3.0, -2.0], [3.0, 2.0]),
            l([3.0, 2.0], [-3.0, 2.0]),
            l([-3.0, 2.0], [-3.0, -2.0]),
        ],
        terminals: two_pole("A1", "A2"),
        attrs: tag_left(-9.0),
    });

    v.push(Symbol {
        id: "IEC_CONTACTO_NA",
        name: "Contacto auxiliar NA",
        block: "OCS_IEC_CONTACTO_NA",
        kind: DeviceKind::ContactNo,
        class: "K",
        inherits_tag: true,
        prims: no_contact(0.0),
        terminals: two_pole("13", "14"),
        attrs: tag_left(-9.0),
    });

    v.push(Symbol {
        id: "IEC_CONTACTO_NC",
        name: "Contacto auxiliar NC",
        block: "OCS_IEC_CONTACTO_NC",
        kind: DeviceKind::ContactNc,
        class: "K",
        inherits_tag: true,
        prims: nc_contact(0.0),
        terminals: two_pole("11", "12"),
        attrs: tag_left(-9.0),
    });

    let mut pb_no = no_contact(0.0);
    pb_no.extend(pushbutton_actuator(-1.0, 0.25));
    v.push(Symbol {
        id: "IEC_PULSADOR_NA",
        name: "Pulsador NA",
        block: "OCS_IEC_PULSADOR_NA",
        kind: DeviceKind::Other,
        class: "S",
        inherits_tag: false,
        prims: pb_no,
        terminals: two_pole("13", "14"),
        attrs: tag_left(-11.0),
    });

    let mut pb_nc = nc_contact(0.0);
    pb_nc.extend(pushbutton_actuator(0.9, 0.3));
    v.push(Symbol {
        id: "IEC_PULSADOR_NC",
        name: "Pulsador NC",
        block: "OCS_IEC_PULSADOR_NC",
        kind: DeviceKind::Other,
        class: "S",
        inherits_tag: false,
        prims: pb_nc,
        terminals: two_pole("11", "12"),
        attrs: tag_left(-11.0),
    });

    let d = 2.5 * std::f64::consts::FRAC_1_SQRT_2;
    v.push(Symbol {
        id: "IEC_LAMPARA",
        name: "Lámpara de señalización",
        block: "OCS_IEC_LAMPARA",
        kind: DeviceKind::Other,
        class: "H",
        inherits_tag: false,
        prims: vec![
            l([0.0, 5.0], [0.0, 2.5]),
            l([0.0, -5.0], [0.0, -2.5]),
            Prim::Circle { c: [0.0, 0.0], r: 2.5 },
            l([-d, -d], [d, d]),
            l([-d, d], [d, -d]),
        ],
        terminals: two_pole("X1", "X2"),
        attrs: tag_left(-9.0),
    });

    // Motor trifásico: terminales U1 V1 W1 arriba, círculo r=6 centrado en (0,-6).
    let side_y = -6.0 + (36.0f64 - 25.0).sqrt();
    v.push(Symbol {
        id: "IEC_MOTOR_3F",
        name: "Motor trifásico",
        block: "OCS_IEC_MOTOR_3F",
        kind: DeviceKind::Other,
        class: "M",
        inherits_tag: false,
        prims: vec![
            l([-5.0, 5.0], [-5.0, side_y]),
            l([0.0, 5.0], [0.0, 0.0]),
            l([5.0, 5.0], [5.0, side_y]),
            Prim::Circle { c: [0.0, -6.0], r: 6.0 },
            Prim::Text { at: [-1.2, -6.2], height: 3.0, value: "M".into() },
            Prim::Text { at: [-1.6, -9.6], height: 2.0, value: "3~".into() },
        ],
        terminals: vec![
            Terminal { name: "U1", at: [-5.0, 5.0] },
            Terminal { name: "V1", at: [0.0, 5.0] },
            Terminal { name: "W1", at: [5.0, 5.0] },
        ],
        attrs: vec![AttrSlot { tag: "TAG", at: [-14.0, -6.9], height: 2.5 }],
    });

    // Contactos principales de contactor (3 polos) con función contactor ("d").
    let mut power = Vec::new();
    for x in [-5.0, 0.0, 5.0] {
        power.extend(no_contact(x));
        power.push(Prim::Arc { c: [x + 0.75, 2.0], r: 0.75, start: 0.0, end: 180.0 });
    }
    power.extend(dashed([-6.0, 0.25], [4.0, 0.25], 0.6));
    v.push(Symbol {
        id: "IEC_CONTACTOS_POTENCIA",
        name: "Contactos principales (3 polos)",
        block: "OCS_IEC_CONTACTOS_POTENCIA",
        kind: DeviceKind::PowerContact,
        class: "K",
        inherits_tag: true,
        prims: power,
        terminals: vec![
            Terminal { name: "1", at: [-5.0, 5.0] },
            Terminal { name: "3", at: [0.0, 5.0] },
            Terminal { name: "5", at: [5.0, 5.0] },
            Terminal { name: "2", at: [-5.0, -5.0] },
            Terminal { name: "4", at: [0.0, -5.0] },
            Terminal { name: "6", at: [5.0, -5.0] },
        ],
        attrs: tag_left(-14.0),
    });

    v.extend(power_symbols());
    v.extend(plc_symbols());

    // Borne de regleta: ambos lados llevan el número del borne (`-X1:5`), así
    // los cables a uno y otro lado quedan en el mismo potencial.
    v.push(Symbol {
        id: "IEC_BORNE",
        name: "Borne de regleta",
        block: "OCS_IEC_BORNE",
        kind: DeviceKind::Other,
        class: "X",
        inherits_tag: false,
        prims: vec![l([0.0, 5.0], [0.0, 0.8]), Prim::Circle { c: [0.0, 0.0], r: 0.8 }, l([0.0, -0.8], [0.0, -5.0])],
        terminals: two_pole("1", "2"),
        attrs: tag_left(-8.0),
    });
    v
}

/// Bornes de un aparato de 3 polos: 1,3,5 arriba y 2,4,6 abajo, en x = -5, 0, 5.
fn three_pole_terminals() -> Vec<Terminal> {
    vec![
        Terminal { name: "1", at: [-5.0, 5.0] },
        Terminal { name: "3", at: [0.0, 5.0] },
        Terminal { name: "5", at: [5.0, 5.0] },
        Terminal { name: "2", at: [-5.0, -5.0] },
        Terminal { name: "4", at: [0.0, -5.0] },
        Terminal { name: "6", at: [5.0, -5.0] },
    ]
}

/// Cruz de función interruptor (×) sobre el contacto fijo.
fn breaker_cross(x: f64) -> Vec<Prim> {
    vec![l([x - 0.7, 2.7], [x + 0.7, 1.3]), l([x - 0.7, 1.3], [x + 0.7, 2.7])]
}

/// Elemento térmico (bimetal) en un conductor vertical, entre y=+2 y y=-2.
fn bimetal(x: f64) -> Vec<Prim> {
    vec![
        l([x, 2.0], [x, 0.8]),
        l([x, 0.8], [x + 1.0, 0.8]),
        l([x + 1.0, 0.8], [x + 1.0, -0.8]),
        l([x + 1.0, -0.8], [x, -0.8]),
        l([x, -0.8], [x, -2.0]),
    ]
}

fn rect(a: [f64; 2], b: [f64; 2]) -> Vec<Prim> {
    vec![l(a, [b[0], a[1]]), l([b[0], a[1]], b), l(b, [a[0], b[1]]), l([a[0], b[1]], a)]
}

/// Símbolos de fuerza: aparatos de 3 polos y contacto auxiliar del térmico.
fn power_symbols() -> Vec<Symbol> {
    let mut v = Vec::new();

    let mut breaker = Vec::new();
    for x in [-5.0, 0.0, 5.0] {
        breaker.extend(no_contact(x));
        breaker.extend(breaker_cross(x));
    }
    breaker.extend(dashed([-6.0, 0.25], [4.0, 0.25], 0.6));
    let mut motor_cb = breaker.clone();
    v.push(Symbol {
        id: "IEC_INTERRUPTOR_3P",
        name: "Interruptor automático (3 polos)",
        block: "OCS_IEC_INTERRUPTOR_3P",
        kind: DeviceKind::Coil,
        class: "Q",
        inherits_tag: false,
        prims: breaker,
        terminals: three_pole_terminals(),
        attrs: tag_left(-14.0),
    });

    // Guardamotor: interruptor + disparo térmico (bimetal) y magnético (I>).
    motor_cb.extend(dashed([-6.0, 0.25], [-9.0, 0.25], 0.6));
    motor_cb.extend(rect([-13.0, -1.5], [-9.0, 2.0]));
    motor_cb.push(Prim::Text { at: [-12.6, -0.5], height: 1.6, value: "I>".into() });
    motor_cb.extend(rect([-13.0, 2.0], [-9.0, 5.5]));
    motor_cb.extend([
        l([-12.0, 3.0], [-11.0, 3.0]),
        l([-11.0, 3.0], [-11.0, 4.5]),
        l([-11.0, 4.5], [-10.0, 4.5]),
    ]);
    v.push(Symbol {
        id: "IEC_GUARDAMOTOR",
        name: "Guardamotor (3 polos)",
        block: "OCS_IEC_GUARDAMOTOR",
        kind: DeviceKind::Coil,
        class: "Q",
        inherits_tag: false,
        prims: motor_cb,
        terminals: three_pole_terminals(),
        attrs: vec![AttrSlot { tag: "TAG", at: [-19.0, -0.9], height: 2.5 }],
    });

    // Relé térmico: tres conductores con bimetal dentro de un rectángulo.
    let mut overload = rect([-7.5, -2.0], [7.5, 2.0]);
    for x in [-5.0, 0.0, 5.0] {
        overload.push(l([x, 5.0], [x, 2.0]));
        overload.push(l([x, -2.0], [x, -5.0]));
        overload.extend(bimetal(x));
    }
    v.push(Symbol {
        id: "IEC_RELE_TERMICO",
        name: "Relé térmico (3 polos)",
        block: "OCS_IEC_RELE_TERMICO",
        kind: DeviceKind::Coil,
        class: "F",
        inherits_tag: false,
        prims: overload,
        terminals: three_pole_terminals(),
        attrs: tag_left(-14.0),
    });

    // Contacto NC 95-96 del térmico, accionado por el bimetal.
    let mut nc = nc_contact(0.0);
    nc.extend(dashed([0.9, 0.3], [-4.0, 0.3], 0.6));
    nc.extend(rect([-6.5, -0.7], [-4.0, 1.3]));
    nc.extend([l([-5.8, -0.2], [-5.2, -0.2]), l([-5.2, -0.2], [-5.2, 0.8]), l([-5.2, 0.8], [-4.6, 0.8])]);
    v.push(Symbol {
        id: "IEC_TERMICO_NC",
        name: "Contacto del térmico 95-96",
        block: "OCS_IEC_TERMICO_NC",
        kind: DeviceKind::ContactNc,
        class: "F",
        inherits_tag: true,
        prims: nc,
        terminals: two_pole("95", "96"),
        attrs: tag_left(-12.0),
    });

    v
}

/// Separación entre canales de un módulo PLC: una columna de escalera (digital)
/// o dos (analógico).
pub fn plc_pitch(analog: bool) -> f64 {
    if analog { 40.0 } else { 20.0 }
}

/// Módulos de E/S de PLC (clase `A`). Bornes `0..n` en y = 0; las entradas
/// tienen el cuerpo debajo (el cable llega desde arriba) y las salidas encima.
fn plc_symbols() -> Vec<Symbol> {
    use crate::plc::IoKind::*;
    let defs: [(_, &str, &str, &str, &str); 4] = [
        (DigitalIn, "IEC_PLC_DI8", "Módulo PLC 8 entradas digitales", "OCS_IEC_PLC_DI8", "PLC DI8"),
        (DigitalOut, "IEC_PLC_DO8", "Módulo PLC 8 salidas digitales", "OCS_IEC_PLC_DO8", "PLC DO8"),
        (AnalogIn, "IEC_PLC_AI4", "Módulo PLC 4 entradas analógicas", "OCS_IEC_PLC_AI4", "PLC AI4"),
        (AnalogOut, "IEC_PLC_AO4", "Módulo PLC 4 salidas analógicas", "OCS_IEC_PLC_AO4", "PLC AO4"),
    ];
    const NAMES: [&str; 8] = ["0", "1", "2", "3", "4", "5", "6", "7"];
    defs.into_iter()
        .map(|(kind, id, name, block, label)| {
            let pitch = plc_pitch(kind.is_analog());
            let n = kind.channels() as usize;
            let last = (n - 1) as f64 * pitch;
            // Signo: -1 cuerpo debajo (entradas), +1 encima (salidas).
            let s = if kind.is_input() { -1.0 } else { 1.0 };
            let mut prims = rect([-8.0, 3.0 * s], [last + 8.0, 15.0 * s]);
            let mut terminals = Vec::new();
            for (i, t) in NAMES.iter().take(n).enumerate() {
                let x = i as f64 * pitch;
                prims.push(l([x, 0.0], [x, 3.0 * s]));
                terminals.push(Terminal { name: t, at: [x, 0.0] });
            }
            prims.push(Prim::Text { at: [-6.0, 13.0 * s - 1.0], height: 1.8, value: label.into() });
            Symbol {
                id,
                name,
                block,
                kind: DeviceKind::Other,
                class: "A",
                inherits_tag: false,
                prims,
                terminals,
                attrs: vec![AttrSlot { tag: "TAG", at: [-6.0, 8.0 * s - 1.0], height: 2.5 }],
            }
        })
        .collect()
}

impl Symbol {
    /// Borne de regleta (clase `X`): su "orden" es el número de borne.
    pub fn is_terminal_block(&self) -> bool {
        self.class == "X"
    }

    /// `true` para contactos auxiliares numerados por orden (13-14, 23-24…).
    /// Los de bornes fijos (95-96 del térmico) no se numeran por orden.
    pub fn is_ordinal_contact(&self) -> bool {
        matches!(self.kind, DeviceKind::ContactNo | DeviceKind::ContactNc)
            && self.terminals.iter().all(|t| ["11", "12", "13", "14"].contains(&t.name))
    }

    /// Polos de paso (índice de borne de entrada, de salida): `1→2`, `3→4`, `5→6`.
    /// Solo en aparatos de 3 polos con bornes 1,3,5 / 2,4,6.
    pub fn poles(&self) -> Vec<(usize, usize)> {
        let names: Vec<&str> = self.terminals.iter().map(|t| t.name).collect();
        if names == ["1", "3", "5", "2", "4", "6"] {
            vec![(0, 3), (1, 4), (2, 5)]
        } else {
            Vec::new()
        }
    }

    /// Nombres de terminal reales. En contactos auxiliares el primer dígito es el
    /// número de orden (IEC 60947): NA `n3`/`n4`, NC `n1`/`n2`.
    pub fn terminal_names(&self, ordinal: u32) -> Vec<String> {
        if self.is_terminal_block() && ordinal > 0 {
            return vec![ordinal.to_string(); self.terminals.len()];
        }
        self.terminals
            .iter()
            .map(|t| {
                if self.is_ordinal_contact() && ordinal > 0 {
                    format!("{ordinal}{}", &t.name[t.name.len() - 1..])
                } else {
                    t.name.to_string()
                }
            })
            .collect()
    }

    /// Posición de la etiqueta del terminal `i`: a la derecha del pin, hacia dentro.
    pub fn terminal_label_at(&self, i: usize) -> [f64; 2] {
        let t = &self.terminals[i];
        let dy = if t.at[1] > 0.0 { -2.2 } else { 0.9 };
        [t.at[0] + 0.8, t.at[1] + dy]
    }
}

/// Siguiente número de orden libre para un contacto de `tag` (1..9).
pub fn next_ordinal(used: impl IntoIterator<Item = u32>) -> u32 {
    let used: std::collections::BTreeSet<u32> = used.into_iter().collect();
    (1..=9).find(|n| !used.contains(n)).unwrap_or(1)
}

/// Primer número libre (desde 1), p. ej. el siguiente borne de una regleta.
pub fn next_number(used: impl IntoIterator<Item = u32>) -> u32 {
    let used: std::collections::BTreeSet<u32> = used.into_iter().collect();
    (1..).find(|n| !used.contains(n)).unwrap()
}

/// Busca un símbolo por id (sin distinguir mayúsculas).
pub fn find(id: &str) -> Option<Symbol> {
    iec_library().into_iter().find(|s| s.id.eq_ignore_ascii_case(id))
}

/// Contorno del símbolo como polilíneas (para vista previa), desplazado a `origin`.
pub fn outline(sym: &Symbol, origin: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
    let o = |p: [f64; 2]| [p[0] + origin[0], p[1] + origin[1]];
    let arc = |c: [f64; 2], r: f64, a0: f64, a1: f64| {
        let n = 24;
        (0..=n)
            .map(|i| {
                let t = (a0 + (a1 - a0) * i as f64 / n as f64).to_radians();
                o([c[0] + r * t.cos(), c[1] + r * t.sin()])
            })
            .collect::<Vec<_>>()
    };
    sym.prims
        .iter()
        .filter_map(|p| match *p {
            Prim::Line { a, b } => Some(vec![o(a), o(b)]),
            Prim::Circle { c, r } => Some(arc(c, r, 0.0, 360.0)),
            Prim::Arc { c, r, start, end } => {
                let end = if end < start { end + 360.0 } else { end };
                Some(arc(c, r, start, end))
            }
            Prim::Text { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_is_consistent() {
        let lib = iec_library();
        assert_eq!(lib.len(), 17);
        let mut ids = std::collections::HashSet::new();
        for s in &lib {
            assert!(ids.insert(s.id), "id duplicado {}", s.id);
            assert!(s.block.starts_with("OCS_IEC_"));
            assert!(!s.prims.is_empty() && !s.terminals.is_empty());
            assert!(s.attrs.iter().any(|a| a.tag == "TAG"));
            // Cada terminal toca el extremo de alguna línea del símbolo.
            for t in &s.terminals {
                let touches = s.prims.iter().any(|p| matches!(p,
                    Prim::Line { a, b } if *a == t.at || *b == t.at));
                assert!(touches, "{}: terminal {} suelto", s.id, t.name);
            }
        }
    }

    #[test]
    fn contacts_inherit_and_coil_does_not() {
        assert!(find("iec_contacto_na").unwrap().inherits_tag);
        assert!(!find("IEC_BOBINA").unwrap().inherits_tag);
        assert!(find("NOPE").is_none());
    }

    #[test]
    fn ordinal_terminal_names() {
        let no = find("IEC_CONTACTO_NA").unwrap();
        let nc = find("IEC_CONTACTO_NC").unwrap();
        assert_eq!(no.terminal_names(2), vec!["23", "24"]);
        assert_eq!(nc.terminal_names(3), vec!["31", "32"]);
        assert_eq!(no.terminal_names(0), vec!["13", "14"]);
        assert_eq!(find("IEC_BOBINA").unwrap().terminal_names(4), vec!["A1", "A2"]);
        assert_eq!(next_ordinal([1, 3]), 2);
        assert_eq!(next_ordinal([]), 1);
    }

    #[test]
    fn power_poles_and_fixed_contacts() {
        let q = find("IEC_GUARDAMOTOR").unwrap();
        assert_eq!(q.poles(), vec![(0, 3), (1, 4), (2, 5)]);
        assert!(find("IEC_CONTACTOS_POTENCIA").unwrap().poles().len() == 3);
        assert!(find("IEC_BOBINA").unwrap().poles().is_empty());
        let t = find("IEC_TERMICO_NC").unwrap();
        assert!(!t.is_ordinal_contact());
        assert_eq!(t.terminal_names(2), vec!["95", "96"]);
        assert!(t.inherits_tag);
        let x = find("IEC_BORNE").unwrap();
        assert_eq!(x.terminal_names(12), vec!["12", "12"]);
        assert_eq!(next_number([1, 2, 4]), 3);
    }

    #[test]
    fn outline_is_translated() {
        let s = find("IEC_LAMPARA").unwrap();
        let o = outline(&s, [100.0, 50.0]);
        assert_eq!(o[0], vec![[100.0, 55.0], [100.0, 52.5]]);
        assert_eq!(o.len(), 5);
    }
}
