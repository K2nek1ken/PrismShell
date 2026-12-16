// маленький разбор выражений для калькулятора-виджета: + − × ÷ ^ %, скобки, функции (sqrt, sin, cos, tan, asin, acos,
// atan, ln, log, abs, round, floor, ceil, exp), постоянные pi и e; запятая тоже десятичная. Большой калькулятор (Super+R)
// потом возьмёт этот же разбор
// a small expression parser for the calculator widget: + − × ÷ ^ %, brackets, functions (sqrt, sin, cos, tan, asin, acos,
// atan, ln, log, abs, round, floor, ceil, exp), the constants pi and e; a comma is a decimal point too. The big calculator
// (Super+R) will take this same parser later

pub fn eval(src: &str) -> Option<f64> {
    let s: Vec<char> = src.chars().map(|c| match c { '×' | '·' => '*', '÷' | ':' => '/', '−' => '-', ',' => '.', c => c }).filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return None;
    }
    let mut p = Parser { s, i: 0 };
    let v = p.expr()?;
    (p.i == p.s.len() && v.is_finite()).then_some(v)
}

// число без лишних нулей, до 10 значащих цифр / a number without trailing zeros, up to 10 significant digits
pub fn fmt(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.len() > 16 { format!("{v:.6e}") } else { s }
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

    // сумма / a sum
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

    // произведение (и умножение без знака: 2pi, 3(4+5)) / a product (and multiplication without a sign: 2pi, 3(4+5))
    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            if self.eat('*') {
                v *= self.power()?;
            } else if self.eat('/') {
                v /= self.power()?;
            } else if self.peek() == Some('(') || self.peek().is_some_and(|c| c.is_alphabetic()) {
                v *= self.power()?;
            } else {
                return Some(v);
            }
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.eat('^') {
            // степень правоассоциативна / the power is right-associative
            return Some(base.powf(self.power()?));
        }
        Some(base)
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        let mut v = self.atom()?;
        // проценты: 50% = 0.5 / percent: 50% = 0.5
        while self.eat('%') {
            v /= 100.0;
        }
        Some(v)
    }

    fn atom(&mut self) -> Option<f64> {
        if self.eat('(') {
            let v = self.expr()?;
            self.eat(')');
            return Some(v);
        }
        let start = self.i;
        if self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                self.i += 1;
            }
            // 1e3 / 1e3
            if self.peek() == Some('e') && self.s.get(self.i + 1).is_some_and(|c| c.is_ascii_digit() || *c == '-') {
                self.i += 2;
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.i += 1;
                }
            }
            return self.s[start..self.i].iter().collect::<String>().parse().ok();
        }
        if self.peek().is_some_and(|c| c.is_alphabetic() || c == 'π') {
            while self.peek().is_some_and(|c| c.is_alphabetic() || c == 'π') {
                self.i += 1;
            }
            let name: String = self.s[start..self.i].iter().collect::<String>().to_lowercase();
            match name.as_str() {
                "pi" | "π" => return Some(std::f64::consts::PI),
                "e" => return Some(std::f64::consts::E),
                _ => {}
            }
            let arg = self.unary()?;
            return Some(match name.as_str() {
                "sqrt" | "корень" => arg.sqrt(),
                "sin" => arg.sin(),
                "cos" => arg.cos(),
                "tan" | "tg" => arg.tan(),
                "asin" => arg.asin(),
                "acos" => arg.acos(),
                "atan" | "arctg" => arg.atan(),
                "ln" => arg.ln(),
                "log" | "lg" => arg.log10(),
                "abs" => arg.abs(),
                "round" => arg.round(),
                "floor" => arg.floor(),
                "ceil" => arg.ceil(),
                "exp" => arg.exp(),
                _ => return None,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(eval("2+2×2"), Some(6.0));
        assert_eq!(eval("(1+2)^2"), Some(9.0));
        assert_eq!(eval("2^3^2"), Some(512.0));
        assert_eq!(eval("50%"), Some(0.5));
        assert_eq!(eval("1,5*2"), Some(3.0));
        assert_eq!(eval("-3+1"), Some(-2.0));
        assert_eq!(eval("2(3+4)"), Some(14.0));
        assert!(eval("2+").is_none());
        assert_eq!(fmt(1.0 / 3.0), "0.3333333333");
    }
}
