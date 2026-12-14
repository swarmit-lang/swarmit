use super::Type;
use crate::ast::Effect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Print,
    Println,
    ClockNowMs,
    RandNext,
    Len,
    CastInt,
    CastFloat,
    CastString,
    Abs,
    Min,
    Max,
}

pub struct BuiltinSig {
    pub params: &'static [Type],
    pub return_type: Type,
    pub required_effect: Option<Effect>,
}

impl Builtin {
    pub fn lookup_local(name: &str) -> Option<Self> {
        match name {
            "print" => Some(Self::Print),
            "println" => Some(Self::Println),
            "len" => Some(Self::Len),
            "int" => Some(Self::CastInt),
            "float" => Some(Self::CastFloat),
            "string" => Some(Self::CastString),
            "abs" => Some(Self::Abs),
            "min" => Some(Self::Min),
            "max" => Some(Self::Max),
            _ => None,
        }
    }

    pub fn lookup_qualified(ns: &str, member: &str) -> Option<Self> {
        match (ns, member) {
            ("clock", "now_ms") => Some(Self::ClockNowMs),
            ("rand", "next") => Some(Self::RandNext),
            _ => None,
        }
    }

    pub fn all_qualified_names() -> &'static [&'static str] {
        &["clock.now_ms", "rand.next"]
    }

    pub fn all_local_names() -> &'static [&'static str] {
        &[
            "print", "println", "len", "int", "float", "string", "abs", "min", "max",
        ]
    }

    /// Returns the fixed signature for monomorphic built-ins, or `None` for polymorphic `string(...)`.
    pub fn fixed_signature(self) -> Option<BuiltinSig> {
        const EMPTY: &[Type] = &[];
        const ONE_STR: &[Type] = &[Type::Str];
        const ONE_I64: &[Type] = &[Type::I64];
        const ONE_F64: &[Type] = &[Type::F64];
        const TWO_I64: &[Type] = &[Type::I64, Type::I64];

        match self {
            Self::Print | Self::Println => Some(BuiltinSig {
                params: ONE_STR,
                return_type: Type::Unit,
                required_effect: Some(Effect::Io),
            }),
            Self::ClockNowMs => Some(BuiltinSig {
                params: EMPTY,
                return_type: Type::I64,
                required_effect: Some(Effect::Clock),
            }),
            Self::RandNext => Some(BuiltinSig {
                params: EMPTY,
                return_type: Type::I64,
                required_effect: Some(Effect::Rand),
            }),
            Self::Len => Some(BuiltinSig {
                params: ONE_STR,
                return_type: Type::I64,
                required_effect: None,
            }),
            Self::CastInt => Some(BuiltinSig {
                params: ONE_F64,
                return_type: Type::I64,
                required_effect: None,
            }),
            Self::CastFloat => Some(BuiltinSig {
                params: ONE_I64,
                return_type: Type::F64,
                required_effect: None,
            }),
            Self::Abs => Some(BuiltinSig {
                params: ONE_I64,
                return_type: Type::I64,
                required_effect: None,
            }),
            Self::Min | Self::Max => Some(BuiltinSig {
                params: TWO_I64,
                return_type: Type::I64,
                required_effect: None,
            }),
            Self::CastString => None,
        }
    }
}
