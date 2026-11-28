//! Exact scalar evaluation for integer controls. Floats are used only for
//! explicitly approximate functions after their selected inputs pass a lossless check.
use super::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

const MAX_BITS: usize = 4096;
const MAX_EXPONENT: u32 = 1024;

fn bounded(value: BigRational) -> Result<BigRational, Error> {
    if value.numer().to_signed_bytes_be().len() * 8 > MAX_BITS
        || value.denom().to_signed_bytes_be().len() * 8 > MAX_BITS
    {
        Err(Error::TooComplex)
    } else {
        Ok(value)
    }
}

pub(super) fn parse_decimal(raw: &str) -> Result<BigRational, Error> {
    let (mantissa, exponent) = match raw.find(['e', 'E']) {
        Some(at) => {
            let exponent = raw[at + 1..]
                .parse::<i32>()
                .map_err(|_| Error::TooComplex)?;
            (&raw[..at], exponent)
        }
        None => (raw, 0),
    };
    if exponent.unsigned_abs() > MAX_EXPONENT {
        return Err(Error::TooComplex);
    }
    let mut digits = String::with_capacity(mantissa.len());
    let mut decimals = 0_i32;
    let mut fraction = false;
    for byte in mantissa.bytes() {
        if byte == b'.' {
            fraction = true;
        } else {
            digits.push(char::from(byte));
            decimals += i32::from(fraction);
        }
    }
    let numerator = BigInt::parse_bytes(digits.as_bytes(), 10).ok_or(Error::Domain)?;
    let shift = exponent - decimals;
    let ten = BigInt::from(10_u8);
    let value = if shift >= 0 {
        BigRational::from_integer(numerator * ten.pow(shift as u32))
    } else {
        BigRational::new(numerator, ten.pow(shift.unsigned_abs()))
    };
    bounded(value)
}

pub(super) fn decimal_is_safe(raw: &str) -> bool {
    parse_decimal(raw).is_ok_and(|value| {
        value.abs() <= BigRational::from_integer(BigInt::from(9_007_199_254_740_992_u64))
            && value
                .to_f64()
                .and_then(BigRational::from_float)
                .is_some_and(|binary| binary == value)
    })
}

fn round_integer(value: &BigRational) -> BigInt {
    let quotient = value.numer() / value.denom();
    let remainder = value.numer() % value.denom();
    if remainder.abs() * 2 >= *value.denom() {
        quotient + value.numer().signum()
    } else {
        quotient
    }
}

fn floor_integer(value: &BigRational) -> BigInt {
    let quotient = value.numer() / value.denom();
    let remainder = value.numer() % value.denom();
    if value.numer().is_negative() && !remainder.is_zero() {
        quotient - 1
    } else {
        quotient
    }
}

fn ceil_integer(value: &BigRational) -> BigInt {
    let quotient = value.numer() / value.denom();
    let remainder = value.numer() % value.denom();
    if value.numer().is_positive() && !remainder.is_zero() {
        quotient + 1
    } else {
        quotient
    }
}

fn power(base: BigRational, exponent: &BigRational) -> Result<BigRational, Error> {
    if !exponent.is_integer() {
        return Err(Error::Domain);
    }
    let exponent = exponent.to_integer().to_i32().ok_or(Error::TooComplex)?;
    if exponent.unsigned_abs() > MAX_EXPONENT {
        return Err(Error::TooComplex);
    }
    if exponent < 0 && base.is_zero() {
        return Err(Error::DivisionByZero);
    }
    let mut result = BigRational::one();
    for _ in 0..exponent.unsigned_abs() {
        result = bounded(result * &base)?;
    }
    if exponent < 0 {
        bounded(result.recip())
    } else {
        Ok(result)
    }
}

impl Expression {
    fn evaluate_integral(
        &self,
        x: i128,
        vars: &HashMap<String, NumericValue>,
    ) -> Result<i128, Error> {
        match self {
            Self::ExactNumber(value) => Ok(*value),
            Self::Decimal(_) | Self::Number(_) => Err(Error::Domain),
            Self::Name(name) if name == "x" => Ok(x),
            Self::Name(name) if name == "pi" || name == "e" => Err(Error::Domain),
            Self::Name(name) => match vars.get(name) {
                Some(NumericValue::Integer(value)) => Ok(i128::from(*value)),
                Some(NumericValue::Unsigned(value)) => Ok(i128::from(*value)),
                Some(NumericValue::Float(_)) => Err(Error::Domain),
                None => Err(Error::UnknownName(name.clone())),
            },
            Self::Unary { negative, value } => {
                let value = value.evaluate_integral(x, vars)?;
                if *negative {
                    value.checked_neg().ok_or(Error::Overflow)
                } else {
                    Ok(value)
                }
            }
            Self::Binary {
                operation,
                left,
                right,
            } => {
                let left = left.evaluate_integral(x, vars)?;
                let right = right.evaluate_integral(x, vars)?;
                match operation {
                    BinaryOperation::Add => left.checked_add(right).ok_or(Error::Overflow),
                    BinaryOperation::Subtract => left.checked_sub(right).ok_or(Error::Overflow),
                    BinaryOperation::Multiply => left.checked_mul(right).ok_or(Error::Overflow),
                    BinaryOperation::Divide => Err(Error::Domain),
                    BinaryOperation::Remainder if right == 0 => Err(Error::DivisionByZero),
                    BinaryOperation::Remainder => left.checked_rem(right).ok_or(Error::Overflow),
                    BinaryOperation::Power if right < 0 => Err(Error::Domain),
                    BinaryOperation::Power => {
                        let exponent = u32::try_from(right).map_err(|_| Error::TooComplex)?;
                        if exponent > MAX_EXPONENT {
                            return Err(Error::TooComplex);
                        }
                        left.checked_pow(exponent).ok_or(Error::Overflow)
                    }
                }
            }
            Self::Compare {
                operation,
                left,
                right,
            } => {
                let left = left.evaluate_integral(x, vars)?;
                let right = right.evaluate_integral(x, vars)?;
                let result = match operation {
                    CompareOperation::Less => left < right,
                    CompareOperation::LessEq => left <= right,
                    CompareOperation::Greater => left > right,
                    CompareOperation::GreaterEq => left >= right,
                    CompareOperation::Equal => left == right,
                    CompareOperation::NotEqual => left != right,
                };
                Ok(i128::from(result))
            }
            Self::Conditional {
                value,
                condition,
                alternative,
            } => {
                if condition.evaluate_integral(x, vars)? == 0 {
                    alternative.evaluate_integral(x, vars)
                } else {
                    value.evaluate_integral(x, vars)
                }
            }
            Self::Call { name, arguments } => {
                let values = arguments
                    .iter()
                    .map(|argument| argument.evaluate_integral(x, vars))
                    .collect::<Result<Vec<_>, _>>()?;
                match (name.as_str(), values.as_slice()) {
                    ("min", [_, ..]) => values.iter().min().copied().ok_or(Error::Domain),
                    ("max", [_, ..]) => values.iter().max().copied().ok_or(Error::Domain),
                    ("abs", [value]) => value.checked_abs().ok_or(Error::Overflow),
                    ("round" | "floor" | "ceil", [value]) => Ok(*value),
                    ("clamp", [value, min, max]) if min <= max => Ok((*value).clamp(*min, *max)),
                    ("pow", [base, exponent]) if *exponent >= 0 => {
                        let exponent = u32::try_from(*exponent).map_err(|_| Error::TooComplex)?;
                        if exponent > MAX_EXPONENT {
                            return Err(Error::TooComplex);
                        }
                        base.checked_pow(exponent).ok_or(Error::Overflow)
                    }
                    ("pow", [_, _]) | ("sqrt" | "sin" | "cos" | "tan", [_]) => Err(Error::Domain),
                    _ => Err(Error::InvalidArguments(name.clone())),
                }
            }
        }
    }

    fn evaluate_rational(
        &self,
        x: &BigRational,
        vars: &HashMap<String, NumericValue>,
    ) -> Result<BigRational, Error> {
        let result = match self {
            Self::ExactNumber(value) => BigRational::from_integer(BigInt::from(*value)),
            Self::Decimal(raw) => parse_decimal(raw)?,
            Self::Number(value) => BigRational::from_float(*value).ok_or(Error::Domain)?,
            Self::Name(name) if name == "x" => x.clone(),
            Self::Name(name) if name == "pi" || name == "e" => return Err(Error::Domain),
            Self::Name(name) => {
                let value = vars
                    .get(name)
                    .ok_or_else(|| Error::UnknownName(name.clone()))?;
                match value {
                    NumericValue::Integer(value) => BigRational::from_integer(BigInt::from(*value)),
                    NumericValue::Unsigned(value) => {
                        BigRational::from_integer(BigInt::from(*value))
                    }
                    NumericValue::Float(value) => {
                        BigRational::from_float(*value).ok_or(Error::Domain)?
                    }
                }
            }
            Self::Unary { negative, value } => {
                let value = value.evaluate_rational(x, vars)?;
                if *negative { -value } else { value }
            }
            Self::Binary {
                operation,
                left,
                right,
            } => {
                let left = left.evaluate_rational(x, vars)?;
                let right = right.evaluate_rational(x, vars)?;
                match operation {
                    BinaryOperation::Add => left + right,
                    BinaryOperation::Subtract => left - right,
                    BinaryOperation::Multiply => left * right,
                    BinaryOperation::Divide if right.is_zero() => {
                        return Err(Error::DivisionByZero);
                    }
                    BinaryOperation::Divide => left / right,
                    BinaryOperation::Remainder if right.is_zero() => {
                        return Err(Error::DivisionByZero);
                    }
                    BinaryOperation::Remainder => {
                        let quotient = (&left / &right).to_integer();
                        left - right * BigRational::from_integer(quotient)
                    }
                    BinaryOperation::Power => power(left, &right)?,
                }
            }
            Self::Compare {
                operation,
                left,
                right,
            } => {
                let left = left.evaluate_rational(x, vars)?;
                let right = right.evaluate_rational(x, vars)?;
                let result = match operation {
                    CompareOperation::Less => left < right,
                    CompareOperation::LessEq => left <= right,
                    CompareOperation::Greater => left > right,
                    CompareOperation::GreaterEq => left >= right,
                    CompareOperation::Equal => left == right,
                    CompareOperation::NotEqual => left != right,
                };
                BigRational::from_integer(BigInt::from(u8::from(result)))
            }
            Self::Conditional {
                value,
                condition,
                alternative,
            } => {
                if condition.evaluate_rational(x, vars)?.is_zero() {
                    alternative.evaluate_rational(x, vars)?
                } else {
                    value.evaluate_rational(x, vars)?
                }
            }
            Self::Call { name, arguments } => {
                let values = arguments
                    .iter()
                    .map(|value| value.evaluate_rational(x, vars))
                    .collect::<Result<Vec<_>, _>>()?;
                match (name.as_str(), values.as_slice()) {
                    ("min", [_, ..]) => values.iter().min().cloned().ok_or(Error::Domain)?,
                    ("max", [_, ..]) => values.iter().max().cloned().ok_or(Error::Domain)?,
                    ("abs", [value]) => value.abs(),
                    ("round", [value]) => BigRational::from_integer(round_integer(value)),
                    ("floor", [value]) => BigRational::from_integer(floor_integer(value)),
                    ("ceil", [value]) => BigRational::from_integer(ceil_integer(value)),
                    ("clamp", [value, min, max]) if min <= max => value.clamp(min, max).clone(),
                    ("pow", [base, exponent]) => power(base.clone(), exponent)?,
                    ("sqrt" | "sin" | "cos" | "tan", [_]) => return Err(Error::Domain),
                    _ => return Err(Error::InvalidArguments(name.clone())),
                }
            }
        };
        bounded(result)
    }
}

pub(super) fn evaluate_integer(
    source: &str,
    x_int: BigInt,
    vars: &HashMap<String, NumericValue>,
) -> Result<BigInt, Error> {
    if !source.contains('/')
        && let Some(x) = x_int.to_i128()
    {
        match evaluate_exact_basic(source, x) {
            Ok(value) => return Ok(BigInt::from(value)),
            Err(Error::TooComplex) => return Err(Error::TooComplex),
            Err(_) => {}
        }
    }
    let expression = parse::<true>(source)?;
    if let Some(x) = x_int.to_i128()
        && let Ok(value) = expression.evaluate_integral(x, vars)
    {
        return Ok(BigInt::from(value));
    }
    Ok(round_integer(&expression.evaluate_rational(
        &BigRational::from_integer(x_int),
        vars,
    )?))
}

pub fn evaluate_numeric(
    source: &str,
    x: NumericValue,
    vars: &HashMap<String, NumericValue>,
) -> Result<NumericValue, Error> {
    let x_int = match x {
        NumericValue::Integer(value) => BigInt::from(value),
        NumericValue::Unsigned(value) => BigInt::from(value),
        NumericValue::Float(_) => return Err(Error::Domain),
    };
    let exact = evaluate_integer(source, x_int, vars);
    let result = match exact {
        Ok(value) => value,
        Err(Error::Domain) => {
            let value = evaluate_typed_safe(source, x, vars)?;
            if !value.is_finite() || value.abs() > 9_007_199_254_740_992.0 {
                return Err(Error::Overflow);
            }
            BigInt::from(value.round() as i128)
        }
        Err(error) => return Err(error),
    };
    match x {
        NumericValue::Integer(_) => result
            .to_i64()
            .map(NumericValue::Integer)
            .ok_or(Error::Overflow),
        NumericValue::Unsigned(_) => result
            .to_u64()
            .map(NumericValue::Unsigned)
            .ok_or(Error::Overflow),
        NumericValue::Float(_) => Err(Error::Domain),
    }
}
