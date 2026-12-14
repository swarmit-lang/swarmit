use crate::ast::{ContractKind, Effect};
use crate::checker::CheckedProgram;
use crate::span::SourceFile;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ModuleInterface {
    pub module: String,
    pub data_types: Vec<DataInterface>,
    pub functions: Vec<FnInterface>,
    pub test_count: usize,
}

#[derive(Debug, Serialize)]
pub struct DataInterface {
    pub name: String,
    pub exported: bool,
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Serialize)]
pub struct FnInterface {
    pub name: String,
    pub exported: bool,
    pub params: Vec<(String, String)>,
    pub return_type: String,
    pub uses: Vec<Effect>,
    pub requires: Vec<String>,
    pub ensures: Vec<String>,
}

pub fn extract_interface(checked: &CheckedProgram, source: &SourceFile) -> ModuleInterface {
    let data_types = checked
        .structs
        .iter()
        .map(|s| DataInterface {
            name: s.name.clone(),
            exported: s.exported,
            fields: s
                .fields
                .iter()
                .map(|(n, t)| (n.clone(), checked.type_name(t)))
                .collect(),
        })
        .collect();

    let functions = checked
        .program
        .functions
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let sig = &checked.functions[i];
            let mut requires = Vec::new();
            let mut ensures = Vec::new();
            for c in &f.contracts {
                let text = source.slice(c.expr.span).trim().to_string();
                match c.kind {
                    ContractKind::Requires => requires.push(text),
                    ContractKind::Ensures => ensures.push(text),
                }
            }
            FnInterface {
                name: sig.name.clone(),
                exported: sig.exported,
                params: sig
                    .params
                    .iter()
                    .map(|(n, t)| (n.clone(), checked.type_name(t)))
                    .collect(),
                return_type: checked.type_name(&sig.return_type),
                uses: sig.effects.iter().copied().collect(),
                requires,
                ensures,
            }
        })
        .collect();

    ModuleInterface {
        module: checked.program.module_name.clone(),
        data_types,
        functions,
        test_count: checked.program.tests.len(),
    }
}

pub fn render_interface_text(iface: &ModuleInterface) -> String {
    let mut out = format!("module {}\n", iface.module);
    for d in &iface.data_types {
        let vis = if d.exported { "pub " } else { "" };
        let fields: Vec<String> = d.fields.iter().map(|(n, t)| format!("{n}: {t}")).collect();
        out.push_str(&format!(
            "{vis}data {} {{ {} }}\n",
            d.name,
            fields.join(", ")
        ));
    }
    for f in &iface.functions {
        let vis = if f.exported { "pub " } else { "" };
        let params: Vec<String> = f.params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
        let ret = if f.return_type == "void" {
            String::new()
        } else {
            format!(" -> {}", f.return_type)
        };
        let cap = if f.uses.is_empty() {
            String::new()
        } else {
            let cs: Vec<&str> = f.uses.iter().map(|e| e.as_str()).collect();
            format!(" uses [{}]", cs.join(", "))
        };
        out.push_str(&format!(
            "{vis}def {}({}){ret}{cap}\n",
            f.name,
            params.join(", ")
        ));
        for r in &f.requires {
            out.push_str(&format!("  requires {r}\n"));
        }
        for e in &f.ensures {
            out.push_str(&format!("  ensures {e}\n"));
        }
    }
    if iface.test_count > 0 {
        out.push_str(&format!("// {} inline test(s)\n", iface.test_count));
    }
    out
}
