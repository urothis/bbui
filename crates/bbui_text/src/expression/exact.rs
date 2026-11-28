//! One evaluation model for integer controls: exact rational arithmetic with
//! explicit, checked approximation for transcendental operations.
use super::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;

const MAX_BITS: usize = 4096;
const MAX_EXPONENT: u32 = 1024;
const MAX_EXACT_FLOAT: u64 = 9_007_199_254_740_992;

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

fn round_ties_away(value: &BigRational) -> BigInt {
    let quotient = value.numer() / value.denom();
    let remainder = value.numer() % value.denom();
    if remainder.abs() * 2 >= *value.denom() {
        quotient + value.numer().signum()
    } else {
        quotient
    }
}

// BUI's integer control setter uses floor(value + 0.5), including negative ties.
fn round_control_value(value: &BigRational) -> BigInt {
    let quotient = value.numer() / value.denom();
    let remainder = value.numer() % value.denom();
    let twice = remainder.abs() * 2;
    if twice > *value.denom() || (twice == *value.denom() && !value.numer().is_negative()) {
        quotient + value.numer().signum()
    } else {
        quotient
    }
}

fn round_control_float(value: f64) -> f64 {
    let lower = value.floor();
    if value - lower >= 0.5 {
        lower + 1.0
    } else {
        lower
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

#[derive(Clone)]
enum Scalar {
    Exact(BigRational),
    Approx(f64),
}

impl Scalar {
    fn exact(value: BigRational) -> Result<Self, Error> {
        bounded(value).map(Self::Exact)
    }

    fn approx(value: f64) -> Result<Self, Error> {
        if value.is_nan() {
            Err(Error::Domain)
        } else if !value.is_finite() {
            Err(Error::Overflow)
        } else if value.abs() > MAX_EXACT_FLOAT as f64 {
            Err(Error::Domain)
        } else {
            Ok(Self::Approx(value))
        }
    }

    fn as_float(&self) -> Result<f64, Error> {
        match self {
            Self::Approx(value) => Ok(*value),
            Self::Exact(value) => {
                let limit = BigRational::from_integer(BigInt::from(MAX_EXACT_FLOAT));
                if value.abs() > limit {
                    return Err(Error::Domain);
                }
                let float = value.to_f64().ok_or(Error::Domain)?;
                if BigRational::from_float(float).as_ref() == Some(value) {
                    Ok(float)
                } else {
                    Err(Error::Domain)
                }
            }
        }
    }

    fn is_zero(&self) -> bool {
        match self {
            Self::Exact(value) => value.is_zero(),
            Self::Approx(value) => *value == 0.0,
        }
    }

    fn compare(&self, other: &Self) -> Result<Ordering, Error> {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Ok(left.cmp(right)),
            _ => self
                .as_float()?
                .partial_cmp(&other.as_float()?)
                .ok_or(Error::Domain),
        }
    }

    fn binary(operation: BinaryOperation, left: Self, right: Self) -> Result<Self, Error> {
        if let (Self::Exact(left), Self::Exact(right)) = (&left, &right) {
            let exact = match operation {
                BinaryOperation::Add => Some(left + right),
                BinaryOperation::Subtract => Some(left - right),
                BinaryOperation::Multiply => Some(left * right),
                BinaryOperation::Divide if right.is_zero() => return Err(Error::DivisionByZero),
                BinaryOperation::Divide => Some(left / right),
                BinaryOperation::Remainder if right.is_zero() => return Err(Error::DivisionByZero),
                BinaryOperation::Remainder => {
                    let quotient = (left / right).to_integer();
                    Some(left - right * BigRational::from_integer(quotient))
                }
                BinaryOperation::Power if right.is_integer() => Some(power(left.clone(), right)?),
                BinaryOperation::Power => None,
            };
            if let Some(value) = exact {
                return Self::exact(value);
            }
        }
        let left = left.as_float()?;
        let right = right.as_float()?;
        let value = match operation {
            BinaryOperation::Add => left + right,
            BinaryOperation::Subtract => left - right,
            BinaryOperation::Multiply => left * right,
            BinaryOperation::Divide if right == 0.0 => return Err(Error::DivisionByZero),
            BinaryOperation::Divide => left / right,
            BinaryOperation::Remainder if right == 0.0 => return Err(Error::DivisionByZero),
            BinaryOperation::Remainder => left % right,
            BinaryOperation::Power => left.powf(right),
        };
        Self::approx(value)
    }
}

impl Expression {
    fn evaluate_numeric(
        &self,
        x: &BigRational,
        vars: &HashMap<String, NumericValue>,
    ) -> Result<Scalar, Error> {
        match self {
            Self::ExactNumber(value) => {
                Scalar::exact(BigRational::from_integer(BigInt::from(*value)))
            }
            Self::Decimal(raw) => Scalar::exact(parse_decimal(raw)?),
            Self::Number(value) => Scalar::approx(*value),
            Self::Name(name) if name == "x" => Scalar::exact(x.clone()),
            Self::Name(name) if name == "pi" => Scalar::approx(std::f64::consts::PI),
            Self::Name(name) if name == "e" => Scalar::approx(std::f64::consts::E),
            Self::Name(name) => {
                let value = vars
                    .get(name)
                    .ok_or_else(|| Error::UnknownName(name.clone()))?;
                match value {
                    NumericValue::Integer(value) => {
                        Scalar::exact(BigRational::from_integer(BigInt::from(*value)))
                    }
                    NumericValue::Unsigned(value) => {
                        Scalar::exact(BigRational::from_integer(BigInt::from(*value)))
                    }
                    NumericValue::Float(value) => Scalar::approx(*value),
                }
            }
            Self::Unary { negative, value } => {
                let value = value.evaluate_numeric(x, vars)?;
                if *negative {
                    match value {
                        Scalar::Exact(value) => Scalar::exact(-value),
                        Scalar::Approx(value) => Scalar::approx(-value),
                    }
                } else {
                    Ok(value)
                }
            }
            Self::Binary {
                operation,
                left,
                right,
            } => Scalar::binary(
                *operation,
                left.evaluate_numeric(x, vars)?,
                right.evaluate_numeric(x, vars)?,
            ),
            Self::Compare {
                operation,
                left,
                right,
            } => {
                let order = left
                    .evaluate_numeric(x, vars)?
                    .compare(&right.evaluate_numeric(x, vars)?)?;
                let result = match operation {
                    CompareOperation::Less => order.is_lt(),
                    CompareOperation::LessEq => order.is_le(),
                    CompareOperation::Greater => order.is_gt(),
                    CompareOperation::GreaterEq => order.is_ge(),
                    CompareOperation::Equal => order.is_eq(),
                    CompareOperation::NotEqual => order.is_ne(),
                };
                Scalar::exact(BigRational::from_integer(BigInt::from(u8::from(result))))
            }
            Self::Conditional {
                value,
                condition,
                alternative,
            } => {
                if condition.evaluate_numeric(x, vars)?.is_zero() {
                    alternative.evaluate_numeric(x, vars)
                } else {
                    value.evaluate_numeric(x, vars)
                }
            }
            Self::Call { name, arguments } => {
                let values = arguments
                    .iter()
                    .map(|value| value.evaluate_numeric(x, vars))
                    .collect::<Result<Vec<_>, _>>()?;
                eval_call(name, values)
            }
        }
    }
}

fn eval_call(name: &str, values: Vec<Scalar>) -> Result<Scalar, Error> {
    match (name, values.as_slice()) {
        ("min" | "max", [_, ..]) => {
            let mut selected = values[0].clone();
            for candidate in &values[1..] {
                let order = candidate.compare(&selected)?;
                if (name == "min" && order.is_lt()) || (name == "max" && order.is_gt()) {
                    selected = candidate.clone();
                }
            }
            Ok(selected)
        }
        ("abs", [Scalar::Exact(value)]) => Scalar::exact(value.abs()),
        ("abs", [value]) => Scalar::approx(value.as_float()?.abs()),
        ("round", [Scalar::Exact(value)]) => {
            Scalar::exact(BigRational::from_integer(round_ties_away(value)))
        }
        ("round", [value]) => Scalar::approx(value.as_float()?.round()),
        ("floor", [Scalar::Exact(value)]) => {
            Scalar::exact(BigRational::from_integer(floor_integer(value)))
        }
        ("ceil", [Scalar::Exact(value)]) => {
            Scalar::exact(BigRational::from_integer(ceil_integer(value)))
        }
        ("floor", [value]) => Scalar::approx(value.as_float()?.floor()),
        ("ceil", [value]) => Scalar::approx(value.as_float()?.ceil()),
        ("clamp", [value, min, max]) => {
            if min.compare(max)?.is_gt() {
                return Err(Error::InvalidArguments(name.into()));
            }
            if value.compare(min)?.is_lt() {
                Ok(min.clone())
            } else if value.compare(max)?.is_gt() {
                Ok(max.clone())
            } else {
                Ok(value.clone())
            }
        }
        ("pow", [base, exponent]) => {
            Scalar::binary(BinaryOperation::Power, base.clone(), exponent.clone())
        }
        ("sqrt", [value]) => Scalar::approx(value.as_float()?.sqrt()),
        ("sin", [value]) => Scalar::approx(value.as_float()?.sin()),
        ("cos", [value]) => Scalar::approx(value.as_float()?.cos()),
        ("tan", [value]) => Scalar::approx(value.as_float()?.tan()),
        _ => Err(Error::InvalidArguments(name.into())),
    }
}

pub(super) fn evaluate_integer(
    source: &str,
    x_int: BigInt,
    vars: &HashMap<String, NumericValue>,
) -> Result<BigInt, Error> {
    let expression = parse::<true>(source)?;
    match expression.evaluate_numeric(&BigRational::from_integer(x_int), vars)? {
        Scalar::Exact(value) => Ok(round_control_value(&value)),
        Scalar::Approx(value) => Ok(BigInt::from(round_control_float(value) as i128)),
    }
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
    let result = evaluate_integer(source, x_int, vars)?;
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
