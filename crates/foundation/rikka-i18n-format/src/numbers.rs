use fixed_decimal::{Decimal, SignedRoundingMode, UnsignedRoundingMode};

const MAX_FRACTION_DIGITS: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fraction {
    minimum: u8,
    maximum: u8,
}

impl Fraction {
    pub const WHOLE: Self = Self {
        minimum: 0,
        maximum: 0,
    };

    pub const STANDARD: Self = Self {
        minimum: 0,
        maximum: 3,
    };

    pub(crate) const BYTES: Self = Self {
        minimum: 0,
        maximum: 1,
    };

    pub const fn new(minimum: u8, maximum: u8) -> Option<Self> {
        if minimum <= maximum && maximum <= MAX_FRACTION_DIGITS {
            Some(Self { minimum, maximum })
        } else {
            None
        }
    }

    pub const fn up_to(maximum: u8) -> Option<Self> {
        Self::new(0, maximum)
    }

    pub const fn minimum(self) -> u8 {
        self.minimum
    }

    pub const fn maximum(self) -> u8 {
        self.maximum
    }
}

pub(crate) enum Number {
    Finite(Decimal),
    Infinite { negative: bool },
    Undefined,
}

impl Number {
    pub(crate) fn new(value: f64, fraction: Fraction, shift: i16) -> Self {
        if value.is_nan() {
            return Self::Undefined;
        }
        if value.is_infinite() {
            return Self::Infinite {
                negative: value < 0.0,
            };
        }
        let mut decimal: Decimal = value
            .to_string()
            .parse()
            .expect("a finite f64 always prints as a plain decimal");
        decimal.multiply_pow10(shift);
        decimal.round_with_mode(
            -i16::from(fraction.maximum),
            SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand),
        );
        decimal.trim_start();
        decimal.trim_end();
        decimal.pad_end(-i16::from(fraction.minimum));
        Self::Finite(decimal)
    }

    pub(crate) fn write(self, out: &mut String, finite: impl FnOnce(&Decimal, &mut String)) {
        match self {
            Self::Finite(decimal) => finite(&decimal, out),
            Self::Infinite { negative: false } => out.push('∞'),
            Self::Infinite { negative: true } => out.push_str("-∞"),
            Self::Undefined => out.push_str("NaN"),
        }
    }
}
