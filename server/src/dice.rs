use rand::RngExt;
use serde::{Deserialize, Serialize};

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
}
