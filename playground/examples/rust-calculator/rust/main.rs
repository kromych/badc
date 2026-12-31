//! A calculator. An expression is a tree of enums, the parser returns its errors
//! as values, which `?` passes on, and traits say how to print them.

use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Clone, Copy)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

enum Expression {
    Number(f64),
    Negative(Box<Expression>),
    Binary(Box<Expression>, Operator, Box<Expression>),
}

#[derive(Debug, PartialEq)]
enum Error {
    Unexpected(char),
    EndOfText,
    DivisionByZero,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Unexpected(c) => write!(f, "unexpected `{c}`"),
            Error::EndOfText => f.write_str("the text ends too early"),
            Error::DivisionByZero => f.write_str("division by zero"),
        }
    }
}

impl std::error::Error for Error {}

impl Expression {
    fn value(&self) -> Result<f64, Error> {
        match self {
            Expression::Number(n) => Ok(*n),
            Expression::Negative(inner) => Ok(-inner.value()?),
            Expression::Binary(left, operator, right) => {
                let (left, right) = (left.value()?, right.value()?);
                match operator {
                    Operator::Add => Ok(left + right),
                    Operator::Subtract => Ok(left - right),
                    Operator::Multiply => Ok(left * right),
                    Operator::Divide if right == 0.0 => Err(Error::DivisionByZero),
                    Operator::Divide => Ok(left / right),
                }
            }
        }
    }
}

struct Parser<'a> {
    text: Peekable<Chars<'a>>,
}

impl<'a> Parser<'a> {
    /// The expression that the whole text is.
    fn parse(text: &'a str) -> Result<Expression, Error> {
        let mut parser = Parser { text: text.chars().peekable() };
        let sum = parser.sum()?;
        match parser.peek() {
            Some(c) => Err(Error::Unexpected(c)),
            None => Ok(sum),
        }
    }

    fn peek(&mut self) -> Option<char> {
        while self.text.next_if(|c| c.is_whitespace()).is_some() {}
        self.text.peek().copied()
    }

    fn sum(&mut self) -> Result<Expression, Error> {
        self.chain(Self::product, |c| match c {
            '+' => Some(Operator::Add),
            '-' => Some(Operator::Subtract),
            _ => None,
        })
    }

    fn product(&mut self) -> Result<Expression, Error> {
        self.chain(Self::factor, |c| match c {
            '*' => Some(Operator::Multiply),
            '/' => Some(Operator::Divide),
            _ => None,
        })
    }

    /// Operands of `part` with operators between them, from left to right.
    fn chain(
        &mut self,
        part: fn(&mut Self) -> Result<Expression, Error>,
        operator: fn(char) -> Option<Operator>,
    ) -> Result<Expression, Error> {
        let mut left = part(self)?;
        while let Some(operator) = self.peek().and_then(operator) {
            self.text.next();
            left = Expression::Binary(Box::new(left), operator, Box::new(part(self)?));
        }
        Ok(left)
    }

    fn factor(&mut self) -> Result<Expression, Error> {
        match self.peek().ok_or(Error::EndOfText)? {
            '-' => {
                self.text.next();
                Ok(Expression::Negative(Box::new(self.factor()?)))
            }
            '(' => {
                self.text.next();
                let inner = self.sum()?;
                match self.peek().ok_or(Error::EndOfText)? {
                    ')' => self.text.next(),
                    other => return Err(Error::Unexpected(other)),
                };
                Ok(inner)
            }
            first => {
                let is_part = |c: &char| c.is_ascii_digit() || *c == '.';
                let digits: String = std::iter::from_fn(|| self.text.next_if(is_part)).collect();
                digits.parse().map(Expression::Number).map_err(|_| Error::Unexpected(first))
            }
        }
    }
}

fn main() {
    let lines = ["1 + 2 * 3", "-(4 - 6) * 2.5", "10 / 4 / 5", "7 / (3 - 3)", "2 * (3 + ", "2 $ 3"];
    for line in lines {
        match Parser::parse(line).and_then(|expression| expression.value()) {
            Ok(value) => println!("{line} = {value}"),
            Err(error) => println!("{line}: {error}"),
        }
    }
}
