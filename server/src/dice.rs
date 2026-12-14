use rand::RngExt;
use serde::{Deserialize, Serialize};

/// Fuente autoritativa de números aleatorios en el servidor.
pub trait DiceRng: Send + Sync {
    /// Genera un entero aleatorio uniforme dentro del rango inclusivo `low..=high`.
    fn roll_inclusive(&self, low: i32, high: i32) -> i32;
}

/// Implementación de producción respaldada por el CSPRNG del hilo (`rand::rng()`).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemDiceRng;

impl DiceRng for SystemDiceRng {
    fn roll_inclusive(&self, low: i32, high: i32) -> i32 {
        assert!(low <= high, "invalid inclusive range: {}..={}", low, high);
        let mut rng = rand::rng();
        rng.random_range(low..=high)
    }
}

/// Genera un entero aleatorio en `low..=high` usando el RNG del sistema.
pub fn roll_inclusive(low: i32, high: i32) -> i32 {
    SystemDiceRng.roll_inclusive(low, high)
}

/// Calcula el modificador D&D 5e de una característica (`floor((score - 10) / 2)`).
pub fn ability_modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Formatea la fórmula informativa de iniciativa `1d20+X` o `1d20-X`.
pub fn format_initiative_formula(dex_mod: i32) -> String {
    if dex_mod >= 0 {
        format!("1d20+{}", dex_mod)
    } else {
        format!("1d20{}", dex_mod)
    }
}

/// Parsea el umbral mínimo en `1d6` para una regla de recarga (`4-6`, `5-6` o `6`).
pub fn parse_recharge_threshold(raw: &str) -> Option<i32> {
    let normalized: String = raw
        .trim()
        .replace(['–', '—'], "-")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    match normalized.as_str() {
        "4-6" => Some(4),
        "5-6" => Some(5),
        "6" | "6-6" => Some(6),
        _ => None,
    }
}

/// Resultado de una tirada autoritativa de iniciativa en el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitiativeRollOutcome {
    pub d20: i32,
    pub dex_mod: i32,
    pub total: i32,
    pub formula: String,
}

/// Calcula una tirada autoritativa `1d20 + mod(DEX)` a partir de la Destreza almacenada.
pub fn roll_initiative_from_dex(dex: i32, rng: &dyn DiceRng) -> InitiativeRollOutcome {
    let dex_mod = ability_modifier(dex);
    let d20 = rng.roll_inclusive(1, 20);
    InitiativeRollOutcome {
        d20,
        dex_mod,
        total: d20.saturating_add(dex_mod),
        formula: format_initiative_formula(dex_mod),
    }
}

/// Resultado de una tirada autoritativa de recarga `1d6` en el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RechargeRollOutcome {
    pub d6: i32,
    pub threshold: i32,
    pub recharged: bool,
}

/// Evalúa una tirada autoritativa `1d6` contra una regla de recarga válida (`4-6`, `5-6` o `6`).
pub fn roll_recharge_with_rule(
    recharge_rule: &str,
    rng: &dyn DiceRng,
) -> Result<RechargeRollOutcome, &'static str> {
    let threshold = parse_recharge_threshold(recharge_rule)
        .ok_or("La acción no posee una regla de recarga 1d6 válida (4-6, 5-6 o 6).")?;
    let d6 = rng.roll_inclusive(1, 6);
    Ok(RechargeRollOutcome {
        d6,
        threshold,
        recharged: d6 >= threshold,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DieValue {
    pub value: i32,
    pub kept: bool,
    pub sides: u32,
    pub is_fate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiceGroupResult {
    pub notation: String,
    pub sign: i32,
    pub rolls: Vec<DieValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiceRollResult {
    pub formula: String,
    pub groups: Vec<DiceGroupResult>,
    pub modifier: i32,
    pub total: i32,
    pub secret: bool,
}

pub fn roll_expression(expr: &str, secret: bool) -> Result<DiceRollResult, String> {
    let clean: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() {
        return Err("La fórmula de dados está vacía.".to_string());
    }

    let mut terms: Vec<(i32, String)> = Vec::new();
    let mut current_sign = 1;
    let mut current_term = String::new();

    for (idx, ch) in clean.chars().enumerate() {
        if (ch == '+' || ch == '-') && idx > 0 {
            if current_term.is_empty() {
                return Err("Operador duplicado en la fórmula.".to_string());
            }
            terms.push((current_sign, current_term.clone()));
            current_term.clear();
            current_sign = if ch == '+' { 1 } else { -1 };
        } else if idx == 0 && ch == '-' {
            current_sign = -1;
        } else if idx == 0 && ch == '+' {
            current_sign = 1;
        } else {
            current_term.push(ch);
        }
    }

    if current_term.is_empty() {
        return Err("Fórmula incompleta.".to_string());
    }
    terms.push((current_sign, current_term));

    let mut rng = rand::rng();
    let mut groups = Vec::new();
    let mut modifier: i32 = 0;
    let mut total: i32 = 0;

    for (sign, term) in terms {
        let lower = term.to_lowercase();
        if let Some(d_pos) = lower.find('d') {
            let count_str = &lower[..d_pos];
            let count: usize = if count_str.is_empty() {
                1
            } else {
                count_str
                    .parse()
                    .map_err(|_| format!("Cantidad inválida: '{}'", count_str))?
            };

            if count == 0 || count > 100 {
                return Err("La cantidad de dados debe estar entre 1 y 100.".to_string());
            }

            let rest = &lower[d_pos + 1..];
            let (sides_str, keep_mode, keep_count) = if let Some(k_pos) = rest.find("kh") {
                let k_val: usize = rest[k_pos + 2..]
                    .parse()
                    .map_err(|_| format!("Filtro kh inválido en '{}'", term))?;
                (&rest[..k_pos], Some(true), k_val)
            } else if let Some(k_pos) = rest.find("kl") {
                let k_val: usize = rest[k_pos + 2..]
                    .parse()
                    .map_err(|_| format!("Filtro kl inválido en '{}'", term))?;
                (&rest[..k_pos], Some(false), k_val)
            } else {
                (rest, None, count)
            };

            let is_fate = sides_str == "f";
            let sides: u32 = if is_fate {
                3
            } else {
                sides_str
                    .parse()
                    .map_err(|_| format!("Caras de dado inválidas: '{}'", sides_str))?
            };

            if !is_fate && (sides == 0 || sides > 1000) {
                return Err("Las caras del dado deben estar entre 1 y 1000.".to_string());
            }

            let mut values: Vec<i32> = (0..count)
                .map(|_| {
                    if is_fate {
                        rng.random_range(-1..=1)
                    } else {
                        rng.random_range(1..=(sides as i32))
                    }
                })
                .collect();

            let mut kept_flags = vec![true; count];
            if let Some(keep_highest) = keep_mode {
                let k = keep_count.min(count);
                let mut indices: Vec<usize> = (0..count).collect();
                indices.sort_by(|&a, &b| {
                    if keep_highest {
                        values[b].cmp(&values[a])
                    } else {
                        values[a].cmp(&values[b])
                    }
                });
                kept_flags.fill(false);
                for &idx in indices.iter().take(k) {
                    kept_flags[idx] = true;
                }
            }

            let group_sum: i32 = values
                .iter()
                .zip(kept_flags.iter())
                .filter(|&(_, &kept)| kept)
                .map(|(&v, _)| v)
                .sum();

            total += sign * group_sum;

            let rolls = values
                .drain(..)
                .zip(kept_flags)
                .map(|(value, kept)| DieValue {
                    value,
                    kept,
                    sides,
                    is_fate,
                })
                .collect();

            groups.push(DiceGroupResult {
                notation: term,
                sign,
                rolls,
            });
        } else {
            let val: i32 = lower
                .parse()
                .map_err(|_| format!("Modificador inválido: '{}'", term))?;
            modifier += sign * val;
            total += sign * val;
        }
    }

    Ok(DiceRollResult {
        formula: clean,
        groups,
        modifier,
        total,
        secret,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FixedRng {
        values: Vec<i32>,
        idx: AtomicUsize,
    }

    impl FixedRng {
        fn new(values: Vec<i32>) -> Self {
            Self {
                values,
                idx: AtomicUsize::new(0),
            }
        }
    }

    impl DiceRng for FixedRng {
        fn roll_inclusive(&self, low: i32, high: i32) -> i32 {
            let pos = self.idx.fetch_add(1, Ordering::SeqCst);
            let val = self.values[pos % self.values.len()];
            assert!(
                (low..=high).contains(&val),
                "fixed rng value {} outside {}..={}",
                val,
                low,
                high
            );
            val
        }
    }

    #[test]
    fn parses_standard_and_advantage_rolls() {
        let r1 = roll_expression("1d20 + 5", false).unwrap();
        assert_eq!(r1.groups.len(), 1);
        assert_eq!(r1.modifier, 5);
        assert!(r1.total >= 6 && r1.total <= 25);

        let r2 = roll_expression("2d20kh1 + 3", false).unwrap();
        assert_eq!(r2.groups[0].rolls.len(), 2);
        assert_eq!(r2.groups[0].rolls.iter().filter(|d| d.kept).count(), 1);

        let r3 = roll_expression("4dF", true).unwrap();
        assert!(r3.secret);
        assert!(r3.total >= -4 && r3.total <= 4);
    }

    #[test]
    fn computes_ability_modifiers_and_initiative_outcomes() {
        assert_eq!(ability_modifier(10), 0);
        assert_eq!(ability_modifier(18), 4);
        assert_eq!(ability_modifier(9), -1);
        assert_eq!(ability_modifier(7), -2);
        assert_eq!(format_initiative_formula(4), "1d20+4");
        assert_eq!(format_initiative_formula(0), "1d20+0");
        assert_eq!(format_initiative_formula(-2), "1d20-2");

        let rng = FixedRng::new(vec![1, 20]);
        let low = roll_initiative_from_dex(18, &rng);
        assert_eq!(low.d20, 1);
        assert_eq!(low.dex_mod, 4);
        assert_eq!(low.total, 5);
        assert_eq!(low.formula, "1d20+4");

        let high = roll_initiative_from_dex(7, &rng);
        assert_eq!(high.d20, 20);
        assert_eq!(high.dex_mod, -2);
        assert_eq!(high.total, 18);
        assert_eq!(high.formula, "1d20-2");
    }

    #[test]
    fn parses_recharge_thresholds_and_evaluates_boundaries() {
        assert_eq!(parse_recharge_threshold("4-6"), Some(4));
        assert_eq!(parse_recharge_threshold(" 4–6 "), Some(4));
        assert_eq!(parse_recharge_threshold("5-6"), Some(5));
        assert_eq!(parse_recharge_threshold("5 — 6"), Some(5));
        assert_eq!(parse_recharge_threshold("6"), Some(6));
        assert_eq!(parse_recharge_threshold("6-6"), Some(6));
        assert_eq!(parse_recharge_threshold("Descanso Corto"), None);
        assert_eq!(parse_recharge_threshold("3-6"), None);
        assert_eq!(parse_recharge_threshold(""), None);

        let rng_46 = FixedRng::new(vec![3, 4]);
        let miss_46 = roll_recharge_with_rule("4-6", &rng_46).unwrap();
        assert!(!miss_46.recharged);
        assert_eq!(miss_46.d6, 3);
        let hit_46 = roll_recharge_with_rule("4-6", &rng_46).unwrap();
        assert!(hit_46.recharged);
        assert_eq!(hit_46.d6, 4);

        let rng_56 = FixedRng::new(vec![4, 5]);
        assert!(!roll_recharge_with_rule("5-6", &rng_56).unwrap().recharged);
        assert!(roll_recharge_with_rule("5-6", &rng_56).unwrap().recharged);

        let rng_6 = FixedRng::new(vec![5, 6]);
        assert!(!roll_recharge_with_rule("6", &rng_6).unwrap().recharged);
        assert!(roll_recharge_with_rule("6", &rng_6).unwrap().recharged);

        assert!(roll_recharge_with_rule("Descanso Corto", &rng_6).is_err());
    }
}
