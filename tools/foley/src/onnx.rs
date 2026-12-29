//! Small, CPU-only binding to the stable ONNX Runtime C API. No native
//! dependencies are loaded until a local model is actually requested.
use anyhow::{bail, ensure, Context, Result};
use libloading::Library;
use std::{
    env,
    ffi::{c_char, c_void, CStr, CString},
    fs,
    path::Path,
    ptr::null_mut,
    rc::Rc,
};

type Handle = *mut c_void;
type Status = Handle;
type Release = unsafe extern "system" fn(Handle);
type Name = *const c_char;

// Prefix of OrtApi from include/onnxruntime/core/session/onnxruntime_c_api.h.
// The C ABI is append-only. Reserved slots are unused function pointers, not
// data. Bind by field so the signatures have a single, auditable definition.
#[repr(C)]
struct Api {
    _0: [usize; 2],
    error: unsafe extern "system" fn(Status) -> Name,
    create_env: unsafe extern "system" fn(i32, Name, *mut Handle) -> Status,
    _4: [usize; 4],
    session_from_array:
        unsafe extern "system" fn(Handle, *const c_void, usize, Handle, *mut Handle) -> Status,
    run: unsafe extern "system" fn(
        Handle,
        Handle,
        *const Name,
        *const Handle,
        usize,
        *const Name,
        usize,
        *mut Handle,
    ) -> Status,
    options: unsafe extern "system" fn(*mut Handle) -> Status,
    _11: [usize; 13],
    threads: unsafe extern "system" fn(Handle, i32) -> Status,
    _25: [usize; 23],
    tensor: unsafe extern "system" fn(Handle, *const i64, usize, i32, *mut Handle) -> Status,
    _49: [usize; 2],
    data: unsafe extern "system" fn(Handle, *mut Handle) -> Status,
    _52: [usize; 8],
    element_type: unsafe extern "system" fn(Handle, *mut i32) -> Status,
    _61: [usize; 3],
    count: unsafe extern "system" fn(Handle, *mut usize) -> Status,
    info: unsafe extern "system" fn(Handle, *mut Handle) -> Status,
    _66: [usize; 12],
    allocator: unsafe extern "system" fn(*mut Handle) -> Status,
    _79: [usize; 13],
    free_env: Release,
    free_status: Release,
    _94: usize,
    free_session: Release,
    free_value: Release,
    _97: [usize; 2],
    free_info: Release,
    free_options: Release,
}
#[repr(C)]
struct Base {
    get_api: unsafe extern "system" fn(u32) -> *const Api,
}
struct LibraryApi {
    api: *const Api,
    _library: Library,
}
impl LibraryApi {
    fn table(&self) -> &Api {
        // SAFETY: non-null table returned by GetApi, owned by the loaded library.
        unsafe { &*self.api }
    }
    fn check(&self, status: Status) -> Result<()> {
        if !status.is_null() {
            let a = self.table();
            // SAFETY: error text lives until the status is released.
            let msg = unsafe {
                let s = CStr::from_ptr((a.error)(status))
                    .to_string_lossy()
                    .into_owned();
                (a.free_status)(status);
                s
            };
            bail!("ONNX Runtime: {msg}")
        }
        Ok(())
    }
}
struct Owned {
    raw: Handle,
    release: Release,
    lib: Rc<LibraryApi>,
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: exactly one matching release per returned handle. The library
        // remains loaded through the last release, including error paths.
        unsafe { (self.release)(self.raw) }
    }
}
impl LibraryApi {
    fn make(
        self: &Rc<Self>,
        release: Release,
        create: impl FnOnce(*mut Handle) -> Status,
    ) -> Result<Owned> {
        let mut raw = null_mut();
        self.check(create(&mut raw))?;
        ensure!(!raw.is_null(), "empty ONNX handle");
        Ok(Owned {
            raw,
            release,
            lib: self.clone(),
        })
    }
}

pub struct Runtime {
    env: Owned,
    allocator: Handle,
}
pub struct Session {
    obj: Owned,
    _env: Rc<Runtime>,
}
pub struct Tensor(Owned);

impl Runtime {
    pub fn load() -> Result<Rc<Self>> {
        let name = libloading::library_filename("onnxruntime");
        let path = env::var_os("ORT_DYLIB_PATH")
            .map(Into::into)
            .unwrap_or(env::current_exe()?.with_file_name(&name));
        let path=path.canonicalize().with_context(||format!("Set ORT_DYLIB_PATH to the ONNX Runtime CPU library or put {} next to this executable",name.to_string_lossy()))?;
        // SAFETY: load only an explicitly configured or adjacent runtime, never
        // a library found by looking in a recipe or a downloaded model directory.
        unsafe {
            let library = Library::new(&path)?;
            let entry =
                library.get::<unsafe extern "system" fn() -> *const Base>(b"OrtGetApiBase\0")?;
            let base = entry().as_ref().context("missing OrtApiBase")?;
            let api = (base.get_api)(18);
            ensure!(!api.is_null(), "ONNX Runtime 1.18 or newer required");
            let lib = Rc::new(LibraryApi {
                api,
                _library: library,
            });
            let a = lib.table();
            let env = lib.make(a.free_env, |p| {
                (a.create_env)(2, c"susuki-foley".as_ptr(), p)
            })?;
            let mut allocator = null_mut();
            lib.check((a.allocator)(&mut allocator))?;
            Ok(Rc::new(Self { env, allocator }))
        }
    }
    pub fn session(self: &Rc<Self>, path: &Path) -> Result<Session> {
        let bytes = fs::read(path).with_context(|| path.display().to_string())?;
        let lib = &self.env.lib;
        let a = lib.table();
        // SAFETY: the session constructor consumes the graph synchronously.
        unsafe {
            let opts = lib.make(a.free_options, |p| (a.options)(p))?;
            lib.check((a.threads)(opts.raw, 4))?;
            let obj = lib.make(a.free_session, |p| {
                (a.session_from_array)(
                    self.env.raw,
                    bytes.as_ptr().cast(),
                    bytes.len(),
                    opts.raw,
                    p,
                )
            })?;
            Ok(Session {
                obj,
                _env: self.clone(),
            })
        }
    }
    fn input(&self, kind: i32, shape: &[i64], bytes: &[u8]) -> Result<Tensor> {
        let count = shape
            .iter()
            .try_fold(1usize, |x, &v| x.checked_mul(usize::try_from(v).ok()?))
            .context("invalid tensor size")?;
        ensure!(
            count > 0 && count.checked_mul(if kind == 1 { 4 } else { 8 }) == Some(bytes.len()),
            "tensor shape mismatch"
        );
        let lib = &self.env.lib;
        let a = lib.table();
        // SAFETY: CreateTensor allocates the checked byte count; copy from a
        // typed input into runtime-owned CPU storage, with no retained borrows.
        unsafe {
            let obj = lib.make(a.free_value, |p| {
                (a.tensor)(self.allocator, shape.as_ptr(), shape.len(), kind, p)
            })?;
            let mut dst = null_mut();
            lib.check((a.data)(obj.raw, &mut dst))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast(), bytes.len());
            Ok(Tensor(obj))
        }
    }
    pub fn floats(&self, shape: &[i64], values: &[f32]) -> Result<Tensor> {
        self.input(1, shape, bytemuck::cast_slice(values))
    }
    pub fn ids(&self, shape: &[i64], values: &[i64]) -> Result<Tensor> {
        self.input(7, shape, bytemuck::cast_slice(values))
    }
}

impl Session {
    pub fn run<const N: usize>(
        &self,
        inputs: &[(&str, &Tensor)],
        outputs: [&str; N],
    ) -> Result<[Tensor; N]> {
        let lib = &self.obj.lib;
        let a = lib.table();
        let names = inputs
            .iter()
            .map(|p| p.0)
            .chain(outputs)
            .map(CString::new)
            .collect::<Result<Vec<_>, _>>()?;
        let ptrs: Vec<_> = names.iter().map(|s| s.as_ptr()).collect();
        let values: Vec<_> = inputs.iter().map(|p| p.1 .0.raw).collect();
        ensure!(
            inputs.iter().all(|p| Rc::ptr_eq(lib, &p.1 .0.lib)),
            "different ONNX runtimes"
        );
        let mut result = [null_mut(); N];
        // SAFETY: names, tensors and output slots are live for the complete
        // synchronous call. The API fills caller-owned slots with owned values.
        let status = unsafe {
            (a.run)(
                self.obj.raw,
                null_mut(),
                ptrs.as_ptr(),
                values.as_ptr(),
                values.len(),
                ptrs[inputs.len()..].as_ptr(),
                N,
                result.as_mut_ptr(),
            )
        };
        if !status.is_null() || result.iter().any(|v| v.is_null()) {
            for value in result {
                if !value.is_null() {
                    unsafe { (a.free_value)(value) }
                }
            }
            lib.check(status)?;
            bail!("missing model output");
        }
        Ok(result.map(|raw| {
            Tensor(Owned {
                raw,
                release: a.free_value,
                lib: lib.clone(),
            })
        }))
    }
}
impl Tensor {
    pub fn audio(&self) -> Result<Vec<f64>> {
        let lib = &self.0.lib;
        let a = lib.table();
        // SAFETY: type and count are checked before reading CPU storage. Copy
        // while the tensor and its session's runtime are still alive.
        unsafe {
            let info = lib.make(a.free_info, |p| (a.info)(self.0.raw, p))?;
            let (mut n, mut kind, mut data) = (0, 0, null_mut());
            lib.check((a.element_type)(info.raw, &mut kind))?;
            lib.check((a.count)(info.raw, &mut n))?;
            ensure!(
                kind == 1 && (1..=60 * 44100).contains(&n),
                "expected a short float32 audio tensor"
            );
            lib.check((a.data)(self.0.raw, &mut data))?;
            let x = std::slice::from_raw_parts(data.cast::<f32>(), n);
            ensure!(x.iter().all(|v| v.is_finite()), "non-finite model output");
            Ok(x.iter().map(|&v| f64::from(v)).collect())
        }
    }
}
