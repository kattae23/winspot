//! Calculadora mínima: + - * / % ^, paréntesis y funciones comunes.

pub fn eval(input: &str) -> Option<f64> {
    let s: Vec<char> = input
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            ',' => '.',
            '×' => '*',
            '÷' => '/',
            other => other,
        })
        .collect();
    if s.is_empty() {
        return None;
    }
    // Solo tratamos la entrada como cálculo si tiene pinta de expresión.
    let has_op = s.iter().any(|c| "+-*/%^(".contains(*c));
    let has_digit = s.iter().any(|c| c.is_ascii_digit());
    if !has_op || !has_digit {
        return None;
    }
    let mut p = Parser { s, i: 0 };
    let v = p.expr()?;
    if p.i != p.s.len() || !v.is_finite() {
        return None;
    }
    Some(v)
}

pub fn format(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{:.10}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

struct Parser {
    s: Vec<char>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        loop {
            if self.eat('+') {
                v += self.term()?;
            } else if self.eat('-') {
                v -= self.term()?;
            } else {
                return Some(v);
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            if self.eat('*') {
                v *= self.unary()?;
            } else if self.eat('/') {
                v /= self.unary()?;
            } else if self.eat('%') {
                v %= self.unary()?;
            } else {
                return Some(v);
            }
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.primary()?;
        if self.eat('^') {
            return Some(base.powf(self.unary()?));
        }
        Some(base)
    }

    fn primary(&mut self) -> Option<f64> {
        let c = self.peek()?;
        if c == '(' {
            self.i += 1;
            let v = self.expr()?;
            self.eat(')').then_some(v)
        } else if c.is_ascii_digit() || c == '.' {
            let start = self.i;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '.') {
                self.i += 1;
            }
            self.s[start..self.i]
                .iter()
                .collect::<String>()
                .parse()
                .ok()
        } else if c.is_ascii_alphabetic() {
            let start = self.i;
            while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
                self.i += 1;
            }
            let name: String = self.s[start..self.i]
                .iter()
                .collect::<String>()
                .to_lowercase();
            match name.as_str() {
                "pi" => return Some(std::f64::consts::PI),
                "e" => return Some(std::f64::consts::E),
                _ => {}
            }
            if !self.eat('(') {
                return None;
            }
            let a = self.expr()?;
            if !self.eat(')') {
                return None;
            }
            Some(match name.as_str() {
                "sqrt" | "raiz" => a.sqrt(),
                "sin" | "sen" => a.sin(),
                "cos" => a.cos(),
                "tan" => a.tan(),
                "ln" => a.ln(),
                "log" => a.log10(),
                "abs" => a.abs(),
                "round" => a.round(),
                _ => return None,
            })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(eval("2+2*3"), Some(8.0));
        assert_eq!(eval("(2+2)*3"), Some(12.0));
        assert_eq!(eval("-2^2"), Some(-4.0));
        assert_eq!(eval("2^3^2"), Some(512.0));
        assert_eq!(eval("1,5*2"), Some(3.0));
        assert_eq!(eval("sqrt(16)+1"), Some(5.0));
        assert_eq!(eval("chrome"), None);
        assert_eq!(eval("42"), None);
        assert_eq!(format(0.1 + 0.2), "0.3");
    }
}
