//! E/S de PLC: lectura de la tabla de señales (CSV) y agrupación en módulos.
//!
//! Direcciones aceptadas (estilo IEC 61131-3 / Siemens):
//!   - digitales: `%I0.0`, `I0.0`, `%IX0.0`, `%Q4.7`, `Q4.7`, `%QX4.7`
//!   - analógicas: `%IW64`, `IW64`, `PIW64`, `%QW80`, `QW80`, `PQW80`
//!
//! Un módulo digital agrupa un byte (8 canales); uno analógico, 4 canales
//! (palabras consecutivas de 8 bytes alineados).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IoKind {
    DigitalIn,
    DigitalOut,
    AnalogIn,
    AnalogOut,
}

impl IoKind {
    pub fn is_input(self) -> bool {
        matches!(self, Self::DigitalIn | Self::AnalogIn)
    }
    pub fn is_analog(self) -> bool {
        matches!(self, Self::AnalogIn | Self::AnalogOut)
    }
    /// Canales por módulo.
    pub fn channels(self) -> u32 {
        if self.is_analog() { 4 } else { 8 }
    }
    /// Sufijo del símbolo de módulo (`DI8`, `AO4`…).
    pub fn code(self) -> &'static str {
        match self {
            Self::DigitalIn => "DI8",
            Self::DigitalOut => "DO8",
            Self::AnalogIn => "AI4",
            Self::AnalogOut => "AO4",
        }
    }
}

/// Dirección de E/S: tipo, byte y bit (en analógicas, `bit` = 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address {
    pub kind: IoKind,
    pub byte: u32,
    pub bit: u8,
}

impl Address {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_uppercase();
        let s = s.strip_prefix('%').unwrap_or(&s);
        let s = s.strip_prefix('P').unwrap_or(s);
        let (input, rest) = match s.chars().next()? {
            'I' => (true, &s[1..]),
            'Q' => (false, &s[1..]),
            _ => return None,
        };
        if let Some(word) = rest.strip_prefix('W') {
            let byte: u32 = word.parse().ok()?;
            let kind = if input { IoKind::AnalogIn } else { IoKind::AnalogOut };
            return (byte % 2 == 0).then_some(Self { kind, byte, bit: 0 });
        }
        let rest = rest.strip_prefix('X').unwrap_or(rest);
        let (byte, bit) = rest.split_once('.')?;
        let (byte, bit): (u32, u8) = (byte.parse().ok()?, bit.parse().ok()?);
        let kind = if input { IoKind::DigitalIn } else { IoKind::DigitalOut };
        (bit < 8).then_some(Self { kind, byte, bit })
    }

    /// Clave del módulo al que pertenece.
    fn module_key(&self) -> (IoKind, u32) {
        if self.kind.is_analog() { (self.kind, self.byte / 8) } else { (self.kind, self.byte) }
    }

    /// Canal dentro del módulo (0..channels).
    pub fn channel(&self) -> u32 {
        if self.kind.is_analog() { (self.byte % 8) / 2 } else { self.bit as u32 }
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            IoKind::DigitalIn => write!(f, "I{}.{}", self.byte, self.bit),
            IoKind::DigitalOut => write!(f, "Q{}.{}", self.byte, self.bit),
            IoKind::AnalogIn => write!(f, "IW{}", self.byte),
            IoKind::AnalogOut => write!(f, "QW{}", self.byte),
        }
    }
}

/// Una señal de la tabla.
#[derive(Debug, Clone, PartialEq)]
pub struct IoPoint {
    pub address: Address,
    pub description: String,
    /// Dispositivo de campo (`-S1`, `-K3`…), si se indicó.
    pub device: Option<String>,
}

/// Módulo de E/S con sus canales (vacío = libre).
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub kind: IoKind,
    /// Primer byte del módulo.
    pub first_byte: u32,
    pub channels: Vec<Option<IoPoint>>,
}

impl Module {
    /// Dirección de cada canal, ocupado o no.
    pub fn addresses(&self) -> Vec<Address> {
        (0..self.kind.channels())
            .map(|c| match self.kind.is_analog() {
                true => Address { kind: self.kind, byte: self.first_byte + 2 * c, bit: 0 },
                false => Address { kind: self.kind, byte: self.first_byte, bit: c as u8 },
            })
            .collect()
    }

    pub fn title(&self) -> String {
        let a = self.addresses();
        format!("{} {}…{}", self.kind.code(), a[0], a[a.len() - 1])
    }
}

/// Separa una línea CSV respetando comillas dobles.
fn split_line(line: &str, sep: char) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                out.last_mut().unwrap().push('"');
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out.into_iter().map(|s| s.trim().to_string()).collect()
}

/// Lee la tabla: `dirección; descripción; dispositivo`. El separador (`;`, `,` o
/// tabulador) se detecta en la primera línea; una cabecera se ignora.
/// Devuelve las señales y los errores por línea (no se detiene en el primero).
pub fn parse_csv(text: &str) -> (Vec<IoPoint>, Vec<String>) {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let sep = [';', '\t', ','].into_iter().find(|c| first.contains(*c)).unwrap_or(';');
    let (mut points, mut errors) = (Vec::new(), Vec::new());
    let mut seen = std::collections::HashSet::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let cells = split_line(line, sep);
        let Some(address) = Address::parse(&cells[0]) else {
            if points.is_empty() && errors.is_empty() {
                continue; // cabecera
            }
            errors.push(format!("línea {}: dirección inválida «{}»", i + 1, cells[0]));
            continue;
        };
        if !seen.insert(address) {
            errors.push(format!("línea {}: {address} repetida", i + 1));
            continue;
        }
        let device = cells.get(2).filter(|d| !d.is_empty()).map(|d| {
            if d.starts_with(['-', '+', '=']) { d.clone() } else { format!("-{d}") }
        });
        points.push(IoPoint { address, description: cells.get(1).cloned().unwrap_or_default(), device });
    }
    (points, errors)
}

/// Agrupa señales en módulos, ordenados: DI, DO, AI, AO y por dirección.
pub fn group_modules(points: &[IoPoint]) -> Vec<Module> {
    let mut map: std::collections::BTreeMap<(IoKind, u32), Vec<&IoPoint>> = Default::default();
    for p in points {
        map.entry(p.address.module_key()).or_default().push(p);
    }
    map.into_iter()
        .map(|((kind, key), pts)| {
            let first_byte = if kind.is_analog() { key * 8 } else { key };
            let mut channels = vec![None; kind.channels() as usize];
            for p in pts {
                channels[p.address.channel() as usize] = Some(p.clone());
            }
            Module { kind, first_byte, channels }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let a = Address::parse("%I0.3").unwrap();
        assert_eq!((a.kind, a.byte, a.bit, a.channel()), (IoKind::DigitalIn, 0, 3, 3));
        assert_eq!(Address::parse("%QX4.7").unwrap().to_string(), "Q4.7");
        let w = Address::parse("PIW68").unwrap();
        assert_eq!((w.kind, w.channel()), (IoKind::AnalogIn, 2));
        assert_eq!(w.to_string(), "IW68");
        assert!(Address::parse("I0.8").is_none());
        assert!(Address::parse("IW65").is_none());
        assert!(Address::parse("M0.0").is_none());
    }

    #[test]
    fn csv_and_modules() {
        let csv = "Dirección;Descripción;Dispositivo\n\
                   %I0.0;Paro de emergencia;S0\n\
                   %I0.1;\"Arranque; banda 1\";-S1\n\
                   %I1.0;Nivel alto;B1\n\
                   %Q0.0;Motor banda;K1\n\
                   %IW64;Presión;B2\n\
                   %IW70;Temperatura;\n\
                   X1;malo;\n\
                   %I0.0;repetida;\n";
        let (pts, errs) = parse_csv(csv);
        assert_eq!(pts.len(), 6);
        assert_eq!(errs.len(), 2, "{errs:?}");
        assert_eq!(pts[1].description, "Arranque; banda 1");
        assert_eq!(pts[0].device.as_deref(), Some("-S0"));
        assert_eq!(pts[5].device, None);
        let m = group_modules(&pts);
        let titles: Vec<_> = m.iter().map(Module::title).collect();
        assert_eq!(titles, ["DI8 I0.0…I0.7", "DI8 I1.0…I1.7", "DO8 Q0.0…Q0.7", "AI4 IW64…IW70"]);
        assert!(m[3].channels[0].is_some() && m[3].channels[3].is_some() && m[3].channels[1].is_none());
    }

    #[test]
    fn comma_separator() {
        let (pts, errs) = parse_csv("I2.0,Selector,S5\nQ2.1,Lámpara,H2\n");
        assert!(errs.is_empty());
        assert_eq!(pts[1].address.to_string(), "Q2.1");
    }
}
