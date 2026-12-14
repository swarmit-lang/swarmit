use super::RuntimeError;
use crate::abi;
use crate::checker::{CheckedProgram, FnSig, Type};
use wasmi::{AsContext, Memory, Val};

pub(super) fn parse_cli_args(
    sig: &FnSig,
    raw_args: &[String],
    checked: &CheckedProgram,
) -> Result<Vec<Val>, RuntimeError> {
    if raw_args.len() != sig.params.len() {
        return Err(RuntimeError::new(
            "invalid_args",
            format!(
                "function '{}' expects {} argument(s), got {}",
                sig.name,
                sig.params.len(),
                raw_args.len()
            ),
        ));
    }

    let mut wasm_args = Vec::with_capacity(sig.params.len());
    for ((pname, pty), raw) in sig.params.iter().zip(raw_args.iter()) {
        let val = match pty {
            Type::I64 => raw.parse::<i64>().map(Val::I64).map_err(|_| {
                RuntimeError::new(
                    "invalid_args",
                    format!("argument '{pname}' expects int, got '{raw}'"),
                )
            })?,
            Type::F64 => raw
                .parse::<f64>()
                .map(|v| Val::F64(v.into()))
                .map_err(|_| {
                    RuntimeError::new(
                        "invalid_args",
                        format!("argument '{pname}' expects float, got '{raw}'"),
                    )
                })?,
            Type::Bool => match raw.as_str() {
                "true" => Val::I32(1),
                "false" => Val::I32(0),
                _ => {
                    return Err(RuntimeError::new(
                        "invalid_args",
                        format!("argument '{pname}' expects bool ('true' or 'false'), got '{raw}'"),
                    ));
                }
            },
            other => {
                return Err(RuntimeError::new(
                    "invalid_args",
                    format!(
                        "CLI arguments for type '{}' (parameter '{pname}') are not supported yet",
                        checked.type_name(other)
                    ),
                ));
            }
        };
        wasm_args.push(val);
    }
    Ok(wasm_args)
}

pub(super) fn default_result_slots(return_type: &Type) -> Vec<Val> {
    match return_type {
        Type::Unit | Type::Error => vec![],
        Type::I64 => vec![Val::I64(0)],
        Type::F64 => vec![Val::F64(0.0f64.into())],
        Type::Bool | Type::Str | Type::Struct(_) => vec![Val::I32(0)],
    }
}

pub(super) fn read_swarmit_str(
    memory: &Memory,
    store: &impl AsContext,
    ptr: i32,
) -> Result<String, String> {
    if ptr < 0 {
        return Err(format!("invalid string pointer {ptr}"));
    }
    let offset = ptr as usize;
    let mut len_buf = [0u8; abi::STR_LEN_SIZE];
    memory
        .read(store, offset, &mut len_buf)
        .map_err(|e| format!("memory read error: {e}"))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    let mut bytes = vec![0u8; len];
    memory
        .read(store, offset + abi::STR_LEN_SIZE, &mut bytes)
        .map_err(|e| format!("memory read error: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("invalid UTF-8 in string: {e}"))
}

pub(super) fn format_swarmit_value(
    ty: &Type,
    val: &Val,
    memory: &Memory,
    store: &impl AsContext,
    checked: &CheckedProgram,
) -> Result<String, String> {
    match (ty, val) {
        (Type::I64, Val::I64(v)) => Ok(v.to_string()),
        (Type::F64, Val::F64(v)) => Ok(f64::from(*v).to_string()),
        (Type::Bool, Val::I32(v)) => Ok(if *v != 0 { "true" } else { "false" }.to_string()),
        (Type::Str, Val::I32(ptr)) => {
            let s = read_swarmit_str(memory, store, *ptr)?;
            Ok(format!("{s:?}"))
        }
        (Type::Struct(sidx), Val::I32(ptr)) => {
            let sinfo = &checked.structs[*sidx];
            let base = *ptr as usize;
            let mut parts = Vec::with_capacity(sinfo.fields.len());
            for (i, (fname, fty)) in sinfo.fields.iter().enumerate() {
                let offset = base + abi::struct_field_offset(i);
                let fval = match fty {
                    Type::I64 => {
                        let mut b = [0u8; 8];
                        memory
                            .read(store, offset, &mut b)
                            .map_err(|e| e.to_string())?;
                        Val::I64(i64::from_le_bytes(b))
                    }
                    Type::F64 => {
                        let mut b = [0u8; 8];
                        memory
                            .read(store, offset, &mut b)
                            .map_err(|e| e.to_string())?;
                        Val::F64(f64::from_le_bytes(b).into())
                    }
                    Type::Bool | Type::Str | Type::Struct(_) => {
                        let mut b = [0u8; 4];
                        memory
                            .read(store, offset, &mut b)
                            .map_err(|e| e.to_string())?;
                        Val::I32(i32::from_le_bytes(b))
                    }
                    _ => continue,
                };
                let formatted = format_swarmit_value(fty, &fval, memory, store, checked)?;
                parts.push(format!("{fname}: {formatted}"));
            }
            Ok(format!("{} {{ {} }}", sinfo.name, parts.join(", ")))
        }
        _ => Ok(format!("{val:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::SourceFile;

    #[test]
    fn parses_valid_and_invalid_cli_args() {
        let sf = SourceFile::new(
            "args.swt",
            "module m\npub def f(a: int, b: float, c: bool) -> int { return a }\n",
        );
        let checked = crate::check_source(&sf).unwrap();
        let sig = &checked.functions[0];

        let ok =
            parse_cli_args(sig, &["42".into(), "1.5".into(), "true".into()], &checked).unwrap();
        assert_eq!(ok.len(), 3);

        let bad_bool =
            parse_cli_args(sig, &["42".into(), "1.5".into(), "yes".into()], &checked).unwrap_err();
        assert_eq!(bad_bool.kind, "invalid_args");

        let bad_arity = parse_cli_args(sig, &["42".into()], &checked).unwrap_err();
        assert_eq!(bad_arity.kind, "invalid_args");
    }
}
