mod func;
mod intrinsics;

use crate::abi;
use crate::ast::Effect;
use crate::checker::{CheckedProgram, Type};
use crate::span::{Location, SourceFile, Span};
use func::FnCompiler;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use wasm_encoder::{
    CodeSection, ConstExpr, DataSection, EntityType, ExportKind, ExportSection, FunctionSection,
    GlobalSection, GlobalType, ImportSection, MemArg, MemArgTarget, MemorySection, MemoryType,
    Module, TypeSection, ValType,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrapKind {
    Requires,
    Ensures,
    Assert,
    OutOfMemory,
}

impl TrapKind {
    pub fn error_kind(&self) -> &'static str {
        match self {
            Self::Requires => "precondition_failed",
            Self::Ensures => "postcondition_failed",
            Self::Assert => "assertion_failed",
            Self::OutOfMemory => "out_of_memory",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TrapInfo {
    pub id: i32,
    pub kind: TrapKind,
    pub owner: String,
    pub detail: String,
    pub location: Option<Location>,
}

#[derive(Debug, Clone)]
pub struct TestExport {
    pub name: String,
    pub wasm_export: String,
    pub effects: BTreeSet<Effect>,
}

#[derive(Debug, Clone)]
pub struct CompiledModule {
    pub wasm: Vec<u8>,
    pub traps: Vec<TrapInfo>,
    pub tests: Vec<TestExport>,
    pub used_effects: BTreeSet<Effect>,
}

pub fn compile(checked: &CheckedProgram, source: &SourceFile) -> Result<CompiledModule, String> {
    let mut cg = Codegen::new(checked, source);
    cg.emit_module()
}

pub(super) fn wasm_val_type(ty: &Type) -> Option<ValType> {
    match ty {
        Type::I64 => Some(ValType::I64),
        Type::F64 => Some(ValType::F64),
        Type::Bool | Type::Str | Type::Struct(_) => Some(ValType::I32),
        Type::Unit | Type::Error => None,
    }
}

pub(super) fn mem_arg(offset: u64, align: u32) -> MemArg {
    MemArg {
        offset,
        align,
        target: MemArgTarget::Memory(0),
        ordering: None,
    }
}

#[derive(Default)]
pub(super) struct RuntimeImports {
    pub trap: u32,
    pub io_print: Option<u32>,
    pub io_println: Option<u32>,
    pub clock_now_ms: Option<u32>,
    pub rand_i64: Option<u32>,
}

#[derive(Default)]
pub(super) struct IntrinsicFns {
    pub alloc: u32,
    pub str_eq: u32,
    pub str_concat: u32,
    pub str_from_i64: u32,
}

pub(super) struct Codegen<'a> {
    pub(super) checked: &'a CheckedProgram,
    pub(super) source: &'a SourceFile,

    // Static string pool -> linear memory offset
    string_pool: HashMap<String, i32>,
    data_bytes: Vec<u8>,

    // Trap table
    traps: Vec<TrapInfo>,

    // Deduplicated WASM type section
    type_sigs: Vec<(Vec<ValType>, Vec<ValType>)>,
    type_map: HashMap<(Vec<ValType>, Vec<ValType>), u32>,

    pub(super) imports: RuntimeImports,
    pub(super) intrinsics: IntrinsicFns,
    pub(super) user_fn_indices: Vec<u32>,
    test_fn_indices: Vec<u32>,

    pub(super) true_str_ptr: i32,
    pub(super) false_str_ptr: i32,
}

impl<'a> Codegen<'a> {
    fn new(checked: &'a CheckedProgram, source: &'a SourceFile) -> Self {
        let mut cg = Self {
            checked,
            source,
            string_pool: HashMap::new(),
            data_bytes: Vec::new(),
            traps: Vec::new(),
            type_sigs: Vec::new(),
            type_map: HashMap::new(),
            imports: RuntimeImports::default(),
            intrinsics: IntrinsicFns::default(),
            user_fn_indices: Vec::new(),
            test_fn_indices: Vec::new(),
            true_str_ptr: 0,
            false_str_ptr: 0,
        };

        // Trap 0 is always OutOfMemory (matches abi::OOM_TRAP_ID)
        cg.traps.push(TrapInfo {
            id: abi::OOM_TRAP_ID,
            kind: TrapKind::OutOfMemory,
            owner: "runtime".into(),
            detail: "WebAssembly linear memory limit exceeded".into(),
            location: None,
        });

        // Pre-intern "true" and "false" for string(bool)
        cg.true_str_ptr = cg.intern_string("true");
        cg.false_str_ptr = cg.intern_string("false");
        cg
    }

    pub(super) fn intern_string(&mut self, s: &str) -> i32 {
        if let Some(&ptr) = self.string_pool.get(s) {
            return ptr;
        }
        while !self.data_bytes.len().is_multiple_of(abi::STR_ALIGNMENT) {
            self.data_bytes.push(0);
        }
        let ptr = (abi::DATA_BASE as usize + self.data_bytes.len()) as i32;
        let len = s.len() as u32;
        self.data_bytes.extend_from_slice(&len.to_le_bytes());
        self.data_bytes.extend_from_slice(s.as_bytes());
        self.string_pool.insert(s.to_string(), ptr);
        ptr
    }

    pub(super) fn add_trap(
        &mut self,
        kind: TrapKind,
        owner: &str,
        detail: String,
        span: Span,
    ) -> i32 {
        let id = self.traps.len() as i32;
        self.traps.push(TrapInfo {
            id,
            kind,
            owner: owner.to_string(),
            detail,
            location: Some(self.source.locate(span)),
        });
        id
    }

    fn intern_type(&mut self, params: Vec<ValType>, results: Vec<ValType>) -> u32 {
        let key = (params.clone(), results.clone());
        if let Some(&idx) = self.type_map.get(&key) {
            return idx;
        }
        let idx = self.type_sigs.len() as u32;
        self.type_sigs.push((params, results));
        self.type_map.insert(key, idx);
        idx
    }

    fn emit_module(&mut self) -> Result<CompiledModule, String> {
        let mut next_fn_idx: u32 = 0;

        // 1. Register host imports (only for effects declared in this module)
        let imports = self.build_import_section(&mut next_fn_idx);

        // 2. Register internal helpers, user functions, and inline tests
        let func_section = self.build_function_section(&mut next_fn_idx);

        // 3. Emit code bodies (also populates static string pool and trap table)
        let (code_section, test_exports) = self.build_code_section();

        // 4. Build remaining sections
        let mut types = TypeSection::new();
        for (params, results) in &self.type_sigs {
            types
                .ty()
                .function(params.iter().copied(), results.iter().copied());
        }

        let mut memories = MemorySection::new();
        memories.memory(MemoryType {
            minimum: abi::INITIAL_MEMORY_PAGES,
            maximum: Some(abi::MAX_MEMORY_PAGES),
            memory64: false,
            shared: false,
            page_size_log2: None,
        });

        let heap_start = abi::align_up(
            abi::DATA_BASE as usize + self.data_bytes.len(),
            abi::HEAP_ALIGNMENT,
        ) as i32;
        let mut globals = GlobalSection::new();
        globals.global(
            GlobalType {
                val_type: ValType::I32,
                mutable: true,
                shared: false,
            },
            &ConstExpr::i32_const(heap_start),
        );

        let exports = self.build_export_section(&test_exports);

        let mut data = DataSection::new();
        if !self.data_bytes.is_empty() {
            data.active(
                0,
                &ConstExpr::i32_const(abi::DATA_BASE as i32),
                self.data_bytes.iter().copied(),
            );
        }

        // 5. Assemble module in canonical WASM section order
        let mut module = Module::new();
        module.section(&types);
        module.section(&imports);
        module.section(&func_section);
        module.section(&memories);
        module.section(&globals);
        module.section(&exports);
        module.section(&code_section);
        module.section(&data);

        let wasm = module.finish();

        if let Err(err) = wasmparser::validate(&wasm) {
            return Err(format!(
                "internal compiler error: invalid WASM generated: {err}"
            ));
        }

        Ok(CompiledModule {
            wasm,
            traps: self.traps.clone(),
            tests: test_exports,
            used_effects: self.checked.used_effects.clone(),
        })
    }

    fn build_import_section(&mut self, next_fn_idx: &mut u32) -> ImportSection {
        let mut imports = ImportSection::new();

        let trap_ty = self.intern_type(vec![ValType::I32], vec![]);
        imports.import(
            abi::RUNTIME_MODULE,
            abi::FN_TRAP,
            EntityType::Function(trap_ty),
        );
        self.imports.trap = *next_fn_idx;
        *next_fn_idx += 1;

        if self.checked.used_effects.contains(&Effect::Io) {
            let ty = self.intern_type(vec![ValType::I32], vec![]);
            imports.import(
                abi::RUNTIME_MODULE,
                abi::FN_IO_PRINT,
                EntityType::Function(ty),
            );
            self.imports.io_print = Some(*next_fn_idx);
            *next_fn_idx += 1;

            imports.import(
                abi::RUNTIME_MODULE,
                abi::FN_IO_PRINTLN,
                EntityType::Function(ty),
            );
            self.imports.io_println = Some(*next_fn_idx);
            *next_fn_idx += 1;
        }
        if self.checked.used_effects.contains(&Effect::Clock) {
            let ty = self.intern_type(vec![], vec![ValType::I64]);
            imports.import(
                abi::RUNTIME_MODULE,
                abi::FN_CLOCK_NOW_MS,
                EntityType::Function(ty),
            );
            self.imports.clock_now_ms = Some(*next_fn_idx);
            *next_fn_idx += 1;
        }
        if self.checked.used_effects.contains(&Effect::Rand) {
            let ty = self.intern_type(vec![], vec![ValType::I64]);
            imports.import(
                abi::RUNTIME_MODULE,
                abi::FN_RAND_I64,
                EntityType::Function(ty),
            );
            self.imports.rand_i64 = Some(*next_fn_idx);
            *next_fn_idx += 1;
        }

        imports
    }

    fn build_function_section(&mut self, next_fn_idx: &mut u32) -> FunctionSection {
        let mut func_section = FunctionSection::new();

        let alloc_ty = self.intern_type(vec![ValType::I32], vec![ValType::I32]);
        func_section.function(alloc_ty);
        self.intrinsics.alloc = *next_fn_idx;
        *next_fn_idx += 1;

        let str_eq_ty = self.intern_type(vec![ValType::I32, ValType::I32], vec![ValType::I32]);
        func_section.function(str_eq_ty);
        self.intrinsics.str_eq = *next_fn_idx;
        *next_fn_idx += 1;

        let str_concat_ty = self.intern_type(vec![ValType::I32, ValType::I32], vec![ValType::I32]);
        func_section.function(str_concat_ty);
        self.intrinsics.str_concat = *next_fn_idx;
        *next_fn_idx += 1;

        let str_from_i64_ty = self.intern_type(vec![ValType::I64], vec![ValType::I32]);
        func_section.function(str_from_i64_ty);
        self.intrinsics.str_from_i64 = *next_fn_idx;
        *next_fn_idx += 1;

        for sig in &self.checked.functions {
            let params: Vec<ValType> = sig
                .params
                .iter()
                .filter_map(|(_, t)| wasm_val_type(t))
                .collect();
            let results: Vec<ValType> = wasm_val_type(&sig.return_type).into_iter().collect();
            let ty_idx = self.intern_type(params, results);
            func_section.function(ty_idx);
            self.user_fn_indices.push(*next_fn_idx);
            *next_fn_idx += 1;
        }

        let test_ty = self.intern_type(vec![], vec![]);
        for _ in &self.checked.program.tests {
            func_section.function(test_ty);
            self.test_fn_indices.push(*next_fn_idx);
            *next_fn_idx += 1;
        }

        func_section
    }

    fn build_code_section(&mut self) -> (CodeSection, Vec<TestExport>) {
        let mut code_section = CodeSection::new();
        code_section.function(&intrinsics::emit_alloc_fn(self.imports.trap));
        code_section.function(&intrinsics::emit_str_eq_fn());
        code_section.function(&intrinsics::emit_str_concat_fn(self.intrinsics.alloc));
        code_section.function(&intrinsics::emit_str_from_i64_fn(self.intrinsics.alloc));

        for (i, f) in self.checked.program.functions.iter().enumerate() {
            let func = FnCompiler::compile_user_fn(self, i, f);
            code_section.function(&func);
        }

        let mut test_exports = Vec::new();
        for (i, t) in self.checked.program.tests.iter().enumerate() {
            let func = FnCompiler::compile_test_fn(self, t);
            code_section.function(&func);
            test_exports.push(TestExport {
                name: t.name.clone(),
                wasm_export: abi::test_export_name(i),
                effects: t.effects.iter().map(|(e, _)| *e).collect(),
            });
        }

        (code_section, test_exports)
    }

    fn build_export_section(&self, test_exports: &[TestExport]) -> ExportSection {
        let mut exports = ExportSection::new();
        exports.export(abi::EXPORT_MEMORY, ExportKind::Memory, 0);
        for (i, sig) in self.checked.functions.iter().enumerate() {
            if sig.exported || sig.name == "main" {
                exports.export(&sig.name, ExportKind::Func, self.user_fn_indices[i]);
            }
        }
        for (i, te) in test_exports.iter().enumerate() {
            exports.export(&te.wasm_export, ExportKind::Func, self.test_fn_indices[i]);
        }
        exports
    }
}
