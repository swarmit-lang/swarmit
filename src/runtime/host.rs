use super::value::read_swarmit_str;
use super::{RunConfig, RuntimeError};
use crate::abi;
use crate::ast::Effect;
use crate::codegen::CompiledModule;
use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};
use wasmi::{Caller, Config, Engine, Error as WasmiError, Instance, Linker, Module, Store};

pub(super) struct HostState {
    allowed_effects: BTreeSet<Effect>,
    capture_only: bool,
    stdout: String,
    last_trap_id: Option<i32>,
    denied_effect: Option<Effect>,
    rng_state: u64,
}

impl HostState {
    fn new(allowed_effects: BTreeSet<Effect>, capture_only: bool) -> Self {
        Self {
            allowed_effects,
            capture_only,
            stdout: String::new(),
            last_trap_id: None,
            denied_effect: None,
            rng_state: initial_seed(),
        }
    }

    pub(super) fn stdout(&self) -> &str {
        &self.stdout
    }

    pub(super) fn take_stdout(&mut self) -> String {
        std::mem::take(&mut self.stdout)
    }

    fn next_rand_i64(&mut self) -> i64 {
        // xorshift64*
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D) as i64
    }
}

pub(super) struct Sandbox {
    engine: Engine,
    module: Module,
    linker: Linker<HostState>,
}

impl Sandbox {
    pub(super) fn new(compiled: &CompiledModule) -> Result<Self, RuntimeError> {
        let mut cfg = Config::default();
        cfg.consume_fuel(true);
        let engine = Engine::new(&cfg);

        let module = Module::new(&engine, &compiled.wasm)
            .map_err(|e| RuntimeError::new("wasm_load_error", e.to_string()))?;
        let linker = build_linker(&engine, &compiled.used_effects)
            .map_err(|e| RuntimeError::new("linker_error", e))?;

        Ok(Self {
            engine,
            module,
            linker,
        })
    }

    pub(super) fn instantiate(
        &self,
        compiled: &CompiledModule,
        config: &RunConfig,
        capture_only: bool,
    ) -> Result<(Store<HostState>, Instance), RuntimeError> {
        let mut store = Store::new(
            &self.engine,
            HostState::new(config.allowed_effects.clone(), capture_only),
        );
        store
            .set_fuel(config.fuel)
            .map_err(|e| RuntimeError::new("fuel_error", e.to_string()))?;

        let instance = self
            .linker
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|e| classify_error(e, &store, compiled))?;

        Ok((store, instance))
    }
}

fn require_effect(caller: &mut Caller<'_, HostState>, effect: Effect) -> Result<(), WasmiError> {
    if caller.data().allowed_effects.contains(&effect) {
        Ok(())
    } else {
        caller.data_mut().denied_effect = Some(effect);
        Err(WasmiError::new(format!("capability denied: {effect}")))
    }
}

fn read_caller_str(caller: &mut Caller<'_, HostState>, ptr: i32) -> Result<String, WasmiError> {
    let mem = caller
        .get_export(abi::EXPORT_MEMORY)
        .and_then(|e| e.into_memory())
        .ok_or_else(|| WasmiError::new("missing exported memory"))?;
    read_swarmit_str(&mem, &*caller, ptr).map_err(WasmiError::new)
}

fn build_linker(
    engine: &Engine,
    used_effects: &BTreeSet<Effect>,
) -> Result<Linker<HostState>, String> {
    let mut linker = <Linker<HostState>>::new(engine);

    linker
        .func_wrap(
            abi::RUNTIME_MODULE,
            abi::FN_TRAP,
            |mut caller: Caller<'_, HostState>, id: i32| -> Result<(), WasmiError> {
                caller.data_mut().last_trap_id = Some(id);
                Err(WasmiError::new(format!("swarmit trap #{id}")))
            },
        )
        .map_err(|e| e.to_string())?;

    if used_effects.contains(&Effect::Io) {
        linker
            .func_wrap(
                abi::RUNTIME_MODULE,
                abi::FN_IO_PRINT,
                |mut caller: Caller<'_, HostState>, ptr: i32| -> Result<(), WasmiError> {
                    require_effect(&mut caller, Effect::Io)?;
                    let text = read_caller_str(&mut caller, ptr)?;
                    if !caller.data().capture_only {
                        print!("{text}");
                    }
                    caller.data_mut().stdout.push_str(&text);
                    Ok(())
                },
            )
            .map_err(|e| e.to_string())?;

        linker
            .func_wrap(
                abi::RUNTIME_MODULE,
                abi::FN_IO_PRINTLN,
                |mut caller: Caller<'_, HostState>, ptr: i32| -> Result<(), WasmiError> {
                    require_effect(&mut caller, Effect::Io)?;
                    let text = read_caller_str(&mut caller, ptr)?;
                    if !caller.data().capture_only {
                        println!("{text}");
                    }
                    let state = caller.data_mut();
                    state.stdout.push_str(&text);
                    state.stdout.push('\n');
                    Ok(())
                },
            )
            .map_err(|e| e.to_string())?;
    }

    if used_effects.contains(&Effect::Clock) {
        linker
            .func_wrap(
                abi::RUNTIME_MODULE,
                abi::FN_CLOCK_NOW_MS,
                |mut caller: Caller<'_, HostState>| -> Result<i64, WasmiError> {
                    require_effect(&mut caller, Effect::Clock)?;
                    let ms = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0);
                    Ok(ms)
                },
            )
            .map_err(|e| e.to_string())?;
    }

    if used_effects.contains(&Effect::Rand) {
        linker
            .func_wrap(
                abi::RUNTIME_MODULE,
                abi::FN_RAND_I64,
                |mut caller: Caller<'_, HostState>| -> Result<i64, WasmiError> {
                    require_effect(&mut caller, Effect::Rand)?;
                    Ok(caller.data_mut().next_rand_i64())
                },
            )
            .map_err(|e| e.to_string())?;
    }

    Ok(linker)
}

pub(super) fn classify_error(
    err: WasmiError,
    store: &Store<HostState>,
    compiled: &CompiledModule,
) -> RuntimeError {
    let stdout = store.data().stdout.clone();
    if let Some(eff) = store.data().denied_effect {
        return RuntimeError::new(
            "capability_denied",
            format!("sandbox denied effect '{eff}' (grant with '--allow {eff}')"),
        )
        .with_stdout(stdout);
    }
    if let Some(trap_id) = store.data().last_trap_id
        && let Some(info) = compiled.traps.get(trap_id as usize).cloned()
    {
        let kind = info.kind.error_kind();
        let loc = info
            .location
            .as_ref()
            .map(|l| format!(" at {}:{}:{}", l.file, l.line, l.col))
            .unwrap_or_default();
        return RuntimeError::new(
            kind,
            format!("{kind} in '{}': {}{loc}", info.owner, info.detail),
        )
        .with_trap(info)
        .with_stdout(stdout);
    }
    let msg = err.to_string();
    if msg.to_lowercase().contains("fuel") {
        return RuntimeError::new(
            "out_of_fuel",
            "execution exceeded fuel limit (possible infinite loop)",
        )
        .with_stdout(stdout);
    }
    RuntimeError::new("wasm_trap", msg).with_stdout(stdout)
}

fn initial_seed() -> u64 {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    if t == 0 { 0x9E37_79B9_7F4A_7C15 } else { t }
}
