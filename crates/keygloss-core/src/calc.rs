//! The calculator: the answer to a typed sum (`22+22=`, then two spaces).
//!
//! A wrong answer is worse than none. So the sum must be the whole expression: anything before
//! it that could be a part of it (`2^3+4`, `1 000+500`, `10:2+3`) means no answer.

/// An exact fraction, reduced, with a positive denominator.
#[derive(Clone, Copy)]
struct Fraction(i128, i128);

impl Fraction {
    fn new(n: i128, d: i128) -> Option<Fraction> {
        let (mut a, mut b) = (n.checked_abs()?, d.checked_abs()?);
        if b == 0 {
            return None;
        }
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let sign = d.signum();
        Some(Fraction(n / a * sign, d / a * sign))
    }

    fn add(self, o: Fraction) -> Option<Fraction> {
        Fraction::new(self.0.checked_mul(o.1)?.checked_add(o.0.checked_mul(self.1)?)?, self.1.checked_mul(o.1)?)
    }

    fn mul(self, o: Fraction) -> Option<Fraction> {
        Fraction::new(self.0.checked_mul(o.0)?, self.1.checked_mul(o.1)?)
    }

    /// `None` for division by zero.
    fn div(self, o: Fraction) -> Option<Fraction> {
        self.mul(Fraction::new(o.1, o.0)?)
    }

    fn neg(self) -> Fraction {
        Fraction(-self.0, self.1)
    }

    /// Rounded to [`DECIMALS`] places. `None` if that leaves nothing of it.
    fn format(self, separator: char) -> Option<String> {
        let scale = 10i128.pow(DECIMALS as u32);
        let n = self.0.abs().checked_mul(scale)?;
        let scaled = n / self.1 + i128::from(n % self.1 >= self.1 - n % self.1);
        if scaled == 0 && self.0 != 0 {
            return None;
        }
        let sign = if self.0 < 0 { "-" } else { "" };
        let decimals = format!("{:0DECIMALS$}", scaled % scale);
        let decimals = decimals.trim_end_matches('0');
        let point = if decimals.is_empty() { String::new() } else { format!("{separator}{decimals}") };
        Some(format!("{sign}{}{point}", scaled / scale))
    }
}

const DECIMALS: usize = 10;

/// Recursive descent over `+ - * /`, brackets and decimals.
struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    /// Operators between two numbers.
    operators: u32,
}

impl Parser<'_> {
    fn next(&mut self) -> Option<u8> {
        while self.s.get(self.i) == Some(&b' ') {
            self.i += 1;
        }
        self.s.get(self.i).copied()
    }

    fn sum(&mut self) -> Option<Fraction> {
        let mut v = self.product()?;
        while let Some(op @ (b'+' | b'-')) = self.next() {
            self.i += 1;
            self.operators += 1;
            let r = self.product()?;
            v = v.add(if op == b'+' { r } else { r.neg() })?;
        }
        Some(v)
    }

    fn product(&mut self) -> Option<Fraction> {
        let mut v = self.factor()?;
        while let Some(op @ (b'*' | b'/')) = self.next() {
            self.i += 1;
            self.operators += 1;
            let r = self.factor()?;
            v = if op == b'*' { v.mul(r)? } else { v.div(r)? };
        }
        Some(v)
    }

    fn factor(&mut self) -> Option<Fraction> {
        match self.next()? {
            // `- 5` is a dash before the sum, not a minus sign.
            b'-' if self.s.get(self.i + 1).is_some_and(|c| *c != b' ') => {
                self.i += 1;
                Some(self.factor()?.neg())
            }
            b'(' => {
                self.i += 1;
                let v = self.sum()?;
                (self.next()? == b')').then(|| self.i += 1)?;
                Some(v)
            }
            _ => self.number(),
        }
    }

    fn digits(&mut self) -> &str {
        let from = self.i;
        while self.s.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[from..self.i]).unwrap_or_default()
    }

    fn number(&mut self) -> Option<Fraction> {
        let whole = self.digits().to_string();
        if whole.is_empty() {
            return None;
        }
        let Some(point @ (b'.' | b',')) = self.s.get(self.i).copied() else {
            return Fraction::new(whole.parse().ok()?, 1);
        };
        self.i += 1;
        let decimals = self.digits().to_string();
        // `1,500` is 1.5 or 1500, depending on who wrote it.
        let ambiguous = point == b',' && decimals.len() == 3 && whole.len() <= 3 && whole != "0";
        if decimals.is_empty() || ambiguous {
            return None;
        }
        Fraction::new(format!("{whole}{decimals}").parse().ok()?, 10i128.checked_pow(decimals.len() as u32)?)
    }
}

fn evaluate(s: &str) -> Option<Fraction> {
    let mut p = Parser { s: s.as_bytes(), i: 0, operators: 0 };
    let v = p.sum()?;
    (p.next().is_none() && p.operators > 0).then_some(v)
}

/// True if a sum typed right after `before` stands on its own.
fn stands_alone(before: &str, cut: bool) -> bool {
    let text = before.trim_end_matches(' ');
    let mut chars = text.chars().rev();
    let Some(last) = chars.next() else { return !cut };
    if last.is_numeric() || "+-*/(^%".contains(last) {
        return false;
    }
    // After a number only sentence punctuation ends the expression (not `:`, `x`, `×` or `!`).
    if chars.find(|c| *c != ' ').is_some_and(|c| c.is_numeric() || c == ')') && !".,;?)=\"”»".contains(last) {
        return false;
    }
    text.len() < before.len() || "=\"“„«[{".contains(last)
}

/// The answer to the sum at the end of `line`, which ends in `=` and a space. `cut`: something
/// unknown may stand before `line`. `comma`: the decimal separator if the sum has none.
pub fn answer(line: &str, cut: bool, comma: bool) -> Option<String> {
    let text = line.strip_suffix("= ")?;
    let is_math = |c: char| c.is_ascii_digit() || "+-*/()., ".contains(c);
    let from = text.trim_end_matches(is_math).len();
    // The longest valid expression.
    let (start, value) = (from..text.len())
        .filter(|&i| !text[i..].starts_with(' '))
        .find_map(|i| Some((i, evaluate(&text[i..])?)))?;
    if !stands_alone(&text[..start], cut) {
        return None;
    }
    let sum = &text[start..];
    let separator = if sum.contains(',') || comma && !sum.contains('.') { ',' } else { '.' };
    value.format(separator)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calc(sum: &str) -> Option<String> {
        answer(&format!("{sum}= "), false, false)
    }

    #[test]
    fn calculates() {
        for (sum, result) in [
            ("22+22", "44"),
            ("22 + 22 ", "44"),
            ("2+2*2", "6"),
            ("(2+2)*2", "8"),
            ("10-4-3", "3"),
            ("100/8/2", "6.25"),
            ("-5+3", "-2"),
            ("5*-3", "-15"),
            ("5-5", "0"),
            ("0.1+0.2", "0.3"),
            ("12345678.9-12345678", "0.9"),
            ("1,5+2", "3,5"),
            ("0,125*2", "0,25"),
            ("1.125*2", "2.25"),
            ("10/3", "3.3333333333"),
            ("2/3", "0.6666666667"),
            ("0.99999999999+0", "1"),
            ("99999999999*99999999999", "9999999999800000000001"),
        ] {
            assert_eq!(calc(sum).as_deref(), Some(result), "{sum}");
        }
        assert_eq!(answer("5/2= ", false, true).as_deref(), Some("2,5"));
        assert_eq!(answer("5.0/2= ", false, true).as_deref(), Some("2.5"));
    }

    #[test]
    fn no_answer_to_what_is_not_a_sum() {
        for sum in [
            "", "5", "-5", "5+", "+5", "5++", "x", "a+b", "(5+5", "5+5)", "()", "1/0", "1/(2-2)", "1.2.3+4", "5.+1", "2**3",
            "1+1=", "1/99999999999999", "99999999999999999999999999999999999999999+1", "- 5 + 3",
        ] {
            assert_eq!(calc(sum), None, "{sum}");
        }
        assert_eq!(answer("22+22=", false, false), None);
        assert_eq!(answer("22+22=  ", false, false), None);
    }

    #[test]
    fn finds_the_sum_after_other_text() {
        for sum in ["Итого 150+200", "Итого: 150+200", "Купил 3. 150+200", "x=150+200", "100+50= 150+200", "\"150+200", "раз, 150+200"] {
            assert_eq!(calc(sum).as_deref(), Some("350"), "{sum}");
        }
    }

    #[test]
    fn no_answer_to_a_part_of_an_expression() {
        for sum in [
            "1 000+500", "1,000+500", "2^3+4", "10:2+3", "10 : 2 + 3", "5 x 3 + 2", "5 × 3 + 2", "10% + 5 + 5", "10%+5+5",
            "x2+2", "$5+5", "√9+1", "5!+3+4", "Итого - 150+200", "2*(5+5", "3² 5+5",
        ] {
            assert_eq!(calc(sum), None, "{sum}");
        }
        // What stood before the line is unknown: maybe `100+`.
        assert_eq!(answer("5+5= ", true, false), None);
        assert_eq!(answer("Итого 5+5= ", true, false).as_deref(), Some("10"));
    }
}
