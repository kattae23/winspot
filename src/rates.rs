//! Tasas de cambio de Venezuela desde https://ve.dolarapi.com
//! - BCV  = dólar oficial
//! - USDT = dólar paralelo
//! - EUR  = euro oficial (BCV)

use serde::Deserialize;
use std::time::{Duration, Instant};

const BASE: &str = "https://ve.dolarapi.com/v1";

#[derive(Deserialize)]
struct Cotizacion {
    fuente: String,
    promedio: Option<f64>,
    #[serde(rename = "fechaActualizacion")]
    fecha_actualizacion: Option<String>,
}

#[derive(Clone, Copy)]
pub struct Rate {
    pub value: f64,
    pub date: [u8; 10],
}

impl Rate {
    pub fn date(&self) -> &str {
        std::str::from_utf8(&self.date).unwrap_or("")
    }
}

#[derive(Clone)]
pub struct Rates {
    pub bcv: Option<Rate>,
    pub usdt: Option<Rate>,
    pub eur: Option<Rate>,
    pub fetched_at: Instant,
}

pub fn fetch() -> Result<Rates, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .build();
    let get = |path: &str| -> Result<Vec<Cotizacion>, String> {
        agent
            .get(&format!("{BASE}{path}"))
            .call()
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())
    };
    let dolares = get("/dolares")?;
    // El euro es opcional: si falla, seguimos con el dólar.
    let euros = get("/euros").unwrap_or_default();

    let pick = |list: &[Cotizacion], fuente: &str| {
        list.iter().find(|c| c.fuente == fuente).and_then(|c| {
            let mut date = *b"          ";
            if let Some(f) = &c.fecha_actualizacion {
                let n = f.len().min(10);
                date[..n].copy_from_slice(&f.as_bytes()[..n]);
            }
            c.promedio.map(|value| Rate { value, date })
        })
    };
    Ok(Rates {
        bcv: pick(&dolares, "oficial"),
        usdt: pick(&dolares, "paralelo"),
        eur: pick(&euros, "oficial"),
        fetched_at: Instant::now(),
    })
}

/// Qué conversión pidió el usuario.
pub enum Query {
    /// Divisa → Bs con la tasa indicada (más inverso, cruce y diferencia).
    ToBs(f64, Which),
    /// Bs → USD (BCV y USDT).
    FromBs(f64),
}

#[derive(Clone, Copy)]
pub enum Which {
    Bcv,
    Usdt,
    Eur,
}

impl Which {
    pub fn label(self) -> &'static str {
        match self {
            Which::Bcv => "BCV",
            Which::Usdt => "USDT",
            Which::Eur => "EUR BCV",
        }
    }
    pub fn currency(self) -> &'static str {
        match self {
            Which::Eur => "EUR",
            _ => "USD",
        }
    }
    pub fn get(self, r: &Rates) -> Option<Rate> {
        match self {
            Which::Bcv => r.bcv,
            Which::Usdt => r.usdt,
            Which::Eur => r.eur,
        }
    }
}

/// Reconoce `bcv`, `bcv 100`, `100 usdt`, `dolar 20`, `euro 5`, `bs 1000`…
pub fn parse(q: &str) -> Option<Query> {
    let lower = q.trim().to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let (kw, rest) = match words.as_slice() {
        [] => return None,
        [kw] => (*kw, String::new()),
        [first, rest @ ..] if keyword(first).is_some() => (*first, rest.join(" ")),
        [rest @ .., last] if keyword(last).is_some() => (*last, rest.join(" ")),
        _ => return None,
    };
    let kind = keyword(kw)?;
    let amount = if rest.is_empty() {
        1.0
    } else {
        parse_amount(&rest)?
    };
    Some(match kind {
        Kw::Bs => Query::FromBs(amount),
        Kw::To(w) => Query::ToBs(amount, w),
    })
}

enum Kw {
    To(Which),
    Bs,
}

fn keyword(w: &str) -> Option<Kw> {
    Some(match w {
        "bcv" | "oficial" | "usd" | "dolar" | "dólar" | "dolares" | "dólares" | "$" => {
            Kw::To(Which::Bcv)
        }
        "usdt" | "paralelo" | "binance" => Kw::To(Which::Usdt),
        "eur" | "euro" | "euros" | "€" => Kw::To(Which::Eur),
        "bs" | "bolivares" | "bolívares" | "ves" => Kw::Bs,
        _ => return None,
    })
}

fn parse_amount(s: &str) -> Option<f64> {
    let s = s.trim();
    // "1.234,56" (formato venezolano) → 1234.56
    let normalized = if s.contains(',') {
        s.replace('.', "").replace(',', ".")
    } else {
        s.to_string()
    };
    normalized
        .parse::<f64>()
        .ok()
        .or_else(|| crate::calc::eval(&normalized))
        .filter(|v| v.is_finite() && *v >= 0.0)
}

/// Formato venezolano: 92.635,92
pub fn fmt_ve(v: f64) -> String {
    let s = format!("{:.2}", v);
    let (int, dec) = s.split_once('.').unwrap_or((&s, "00"));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{out},{dec}")
}

/// Para copiar al portapapeles: sin separador de miles, coma decimal.
pub fn fmt_copy(v: f64) -> String {
    format!("{:.2}", v).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert!(matches!(parse("bcv"), Some(Query::ToBs(a, _)) if a == 1.0));
        assert!(matches!(parse("bcv 100"), Some(Query::ToBs(a, _)) if a == 100.0));
        assert!(matches!(parse("50 usdt"), Some(Query::ToBs(a, _)) if a == 50.0));
        assert!(matches!(parse("bs 1.000,50"), Some(Query::FromBs(a)) if a == 1000.5));
        assert!(matches!(parse("usdt 10*3"), Some(Query::ToBs(a, _)) if a == 30.0));
        assert!(parse("bc").is_none());
        assert!(parse("chrome").is_none());
        assert_eq!(fmt_ve(92635.924), "92.635,92");
        assert_eq!(fmt_ve(5.0), "5,00");
        assert_eq!(fmt_ve(123456.0), "123.456,00");
    }

    /// Prueba contra la API real: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn live_fetch() {
        let r = fetch().expect("la API respondió");
        let (bcv, usdt) = (r.bcv.unwrap(), r.usdt.unwrap());
        println!(
            "BCV {} ({})  USDT {} ({})",
            bcv.value,
            bcv.date(),
            usdt.value,
            usdt.date()
        );
        if let Some(e) = r.eur {
            println!("EUR {} ({})", e.value, e.date());
        }
        assert!(bcv.value > 0.0 && usdt.value > 0.0);
    }
}
