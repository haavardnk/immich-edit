use std::path::Path;
use std::sync::LazyLock;

use ort::environment::Environment;
use ort::memory::{AllocationDevice, AllocatorType, MemoryInfo, MemoryType};
use ort::session::Session;
use ort::session::builder::SessionBuilder;
use ort::value::{DynValue, Outlet};

mod ort_log;
#[cfg(test)]
mod test_logs;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("onnxruntime: {0}")]
    Ort(String),
    #[error("invalid input: {0}")]
    Input(String),
    #[error("unusable model: {0}")]
    Model(String),
    #[error("webgpu unavailable: {0}")]
    GpuUnavailable(String),
}

pub fn ort_err<R>(e: ort::Error<R>) -> ModelError {
    ModelError::Ort(e.to_string())
}

pub(crate) fn extract_f32(value: &DynValue) -> Result<(Vec<i64>, Vec<f32>), ModelError> {
    if let Ok((dims, v)) = value.try_extract_tensor::<f32>() {
        return Ok((dims.to_vec(), v.to_vec()));
    }
    let (dims, v) = value.try_extract_tensor::<half::f16>().map_err(ort_err)?;
    Ok((dims.to_vec(), v.iter().map(|h| h.to_f32()).collect()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RuntimeMode {
    #[default]
    Auto,
    Gpu,
    Cpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    WebGpu,
    Cpu,
}

impl Backend {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WebGpu => "webgpu",
            Self::Cpu => "cpu",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionConfig {
    pub intra_threads: usize,
    pub memory_pattern: bool,
    pub arena: bool,
    pub force_cpu_nodes: Vec<String>,
}

pub struct ModelRuntime {
    pub session: Session,
    pub backend: Backend,
}

impl ModelRuntime {
    pub fn open(
        path: &Path,
        mode: RuntimeMode,
        config: &SessionConfig,
    ) -> Result<Self, ModelError> {
        if mode != RuntimeMode::Cpu {
            match build_webgpu(path, config) {
                Ok(session) => {
                    return Ok(Self {
                        session,
                        backend: Backend::WebGpu,
                    });
                }
                Err(e) => {
                    if mode == RuntimeMode::Gpu {
                        return Err(e);
                    }
                    tracing::warn!("webgpu execution provider unavailable, using cpu: {e}");
                }
            }
        }
        let session = base_builder(config)?
            .commit_from_file(path)
            .map_err(ort_err)?;
        Ok(Self {
            session,
            backend: Backend::Cpu,
        })
    }

    pub fn first_input(&self) -> Result<&Outlet, ModelError> {
        self.session
            .inputs()
            .first()
            .ok_or_else(|| ModelError::Model("declares no inputs".into()))
    }

    pub fn first_output(&self) -> Result<&Outlet, ModelError> {
        self.session
            .outputs()
            .first()
            .ok_or_else(|| ModelError::Model("declares no outputs".into()))
    }
}

static ENVIRONMENT: LazyLock<Result<Environment, String>> = LazyLock::new(|| {
    let environment = ort_log::routed(ort::init().with_telemetry(false))
        .build()
        .map_err(|e| e.to_string())?;
    environment.set_log_level(ort_log::threshold());
    Ok(environment)
});

fn base_builder(config: &SessionConfig) -> Result<SessionBuilder, ModelError> {
    let environment = ENVIRONMENT
        .as_ref()
        .map_err(|e| ModelError::Ort(e.clone()))?;
    let mut builder = Session::builder(environment)
        .map_err(ort_err)?
        .with_memory_pattern(config.memory_pattern)
        .map_err(ort_err)?;
    if config.intra_threads > 0 {
        builder = builder
            .with_intra_threads(config.intra_threads)
            .map_err(ort_err)?;
    }
    if !config.arena {
        let info = MemoryInfo::new(
            AllocationDevice::CPU,
            0,
            AllocatorType::Device,
            MemoryType::Default,
        )
        .map_err(ort_err)?;
        builder = builder.with_allocator(info).map_err(ort_err)?;
    }
    Ok(builder)
}

#[cfg(not(all(target_arch = "aarch64", target_os = "linux")))]
fn build_webgpu(path: &Path, config: &SessionConfig) -> Result<Session, ModelError> {
    use ort::ep::WebGPU;

    let mut ep = WebGPU::default();
    if !config.force_cpu_nodes.is_empty() {
        ep = ep.with_force_cpu_node_names(config.force_cpu_nodes.join("\n"));
    }
    base_builder(config)?
        .with_execution_providers([ep.build().error_on_failure()])
        .map_err(|e| ModelError::GpuUnavailable(e.to_string()))?
        .commit_from_file(path)
        .map_err(webgpu_commit_error)
}

fn webgpu_commit_error<R>(err: ort::Error<R>) -> ModelError {
    if model_file_problem(err.code()) {
        return ort_err(err);
    }
    ModelError::GpuUnavailable(err.to_string())
}

fn model_file_problem(code: ort::error::ErrorCode) -> bool {
    use ort::error::ErrorCode;

    matches!(
        code,
        ErrorCode::NoSuchFile
            | ErrorCode::NoModel
            | ErrorCode::InvalidProtobuf
            | ErrorCode::InvalidGraph
            | ErrorCode::ModelLoaded
            | ErrorCode::ModelLoadCanceled
    )
}

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
fn build_webgpu(_path: &Path, _config: &SessionConfig) -> Result<Session, ModelError> {
    Err(ModelError::GpuUnavailable(
        "onnxruntime ships no webgpu build for aarch64 linux".into(),
    ))
}

#[cfg(test)]
mod tests {
    use ort::value::TensorRef;

    use super::*;

    fn varint(mut v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        while v >= 0x80 {
            out.push((v as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
        out
    }

    fn int_field(field: u64, v: u64) -> Vec<u8> {
        [varint(field << 3), varint(v)].concat()
    }

    fn bytes_field(field: u64, bytes: &[u8]) -> Vec<u8> {
        [
            varint((field << 3) | 2),
            varint(bytes.len() as u64),
            bytes.to_vec(),
        ]
        .concat()
    }

    fn float_tensor(dims: &[u64], values: &[f32]) -> Vec<u8> {
        let shape: Vec<u8> = dims.iter().flat_map(|d| int_field(1, *d)).collect();
        let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        [shape, int_field(2, 1), bytes_field(4, &data)].concat()
    }

    fn tensor_value_info(name: &[u8], dims: &[u64]) -> Vec<u8> {
        let shape: Vec<u8> = dims
            .iter()
            .flat_map(|d| bytes_field(1, &int_field(1, *d)))
            .collect();
        let tensor_type = [int_field(1, 1), bytes_field(2, &shape)].concat();
        [
            bytes_field(1, name),
            bytes_field(2, &bytes_field(1, &tensor_type)),
        ]
        .concat()
    }

    fn model(graph: &[u8]) -> Vec<u8> {
        [
            int_field(1, 7),
            bytes_field(7, graph),
            bytes_field(8, &int_field(2, 13)),
        ]
        .concat()
    }

    fn constant_only_model() -> Vec<u8> {
        let attribute = [
            bytes_field(1, b"value"),
            bytes_field(5, &float_tensor(&[1], &[0.0])),
            int_field(20, 4),
        ]
        .concat();
        let node = [
            bytes_field(2, b"y"),
            bytes_field(4, b"Constant"),
            bytes_field(5, &attribute),
        ]
        .concat();
        let graph = [
            bytes_field(1, &node),
            bytes_field(2, b"g"),
            bytes_field(12, &tensor_value_info(b"y", &[1])),
        ]
        .concat();
        model(&graph)
    }

    fn conv_model(channels: u64, kernels: u64, edge: u64, weights: &[f32]) -> Vec<u8> {
        let node = [
            bytes_field(1, b"x"),
            bytes_field(1, b"w"),
            bytes_field(2, b"y"),
            bytes_field(4, b"Conv"),
        ]
        .concat();
        let initializer = [
            float_tensor(&[kernels, channels, 3, 3], weights),
            bytes_field(8, b"w"),
        ]
        .concat();
        let graph = [
            bytes_field(1, &node),
            bytes_field(2, b"g"),
            bytes_field(5, &initializer),
            bytes_field(11, &tensor_value_info(b"x", &[1, channels, edge, edge])),
            bytes_field(
                12,
                &tensor_value_info(b"y", &[1, kernels, edge - 2, edge - 2]),
            ),
        ]
        .concat();
        model(&graph)
    }

    fn direct_conv(input: &[f32], weights: &[f32], channels: usize, edge: usize) -> Vec<f32> {
        let out = edge - 2;
        Vec::from_fn(weights.len() / (channels * 9) * out * out, |i| {
            let kernel = i / (out * out);
            let y = i / out % out;
            let x = i % out;
            (0..channels * 9)
                .map(|j| {
                    let channel = j / 9;
                    let ky = j / 3 % 3;
                    let kx = j % 3;
                    input[(channel * edge + y + ky) * edge + x + kx]
                        * weights[kernel * channels * 9 + j]
                })
                .sum()
        })
    }

    #[test]
    fn opening_a_session_logs_nothing_at_info() {
        let path = std::env::temp_dir().join(format!("ml-quiet-{}.onnx", std::process::id()));
        std::fs::write(&path, constant_only_model()).unwrap();
        let (logs, guard) = test_logs::capture(tracing::Level::INFO);
        let runtime = ModelRuntime::open(&path, RuntimeMode::Cpu, &SessionConfig::default());
        drop(guard);
        std::fs::remove_file(&path).unwrap();
        runtime.unwrap();

        let text = logs.text();
        assert!(!text.contains(" INFO "), "{text}");
    }

    #[test]
    fn only_execution_provider_failures_count_as_a_missing_gpu() {
        use ort::error::ErrorCode;

        for code in [
            ErrorCode::NoSuchFile,
            ErrorCode::InvalidProtobuf,
            ErrorCode::InvalidGraph,
            ErrorCode::NoModel,
        ] {
            assert!(model_file_problem(code), "{code:?}");
        }
        for code in [
            ErrorCode::GenericFailure,
            ErrorCode::ExecutionProviderFailure,
            ErrorCode::RuntimeException,
            ErrorCode::DeviceReset,
        ] {
            assert!(!model_file_problem(code), "{code:?}");
        }
    }

    #[test]
    fn a_model_without_inputs_is_an_error_not_a_panic() {
        let path = std::env::temp_dir().join(format!("ml-no-inputs-{}.onnx", std::process::id()));
        std::fs::write(&path, constant_only_model()).unwrap();
        let runtime = ModelRuntime::open(&path, RuntimeMode::Cpu, &SessionConfig::default());
        std::fs::remove_file(&path).unwrap();
        let runtime = runtime.unwrap();

        assert!(matches!(runtime.first_input(), Err(ModelError::Model(_))));
        assert_eq!(runtime.first_output().unwrap().name(), "y");
    }

    #[test]
    fn convolution_matches_direct_summation() {
        let channels = 4;
        let kernels = 8;
        let edge = 16;
        let input = Vec::from_fn(channels * edge * edge, |i| (i % 7) as f32 - 3.0);
        let weights = Vec::from_fn(kernels * channels * 9, |i| (i % 5) as f32 - 2.0);
        let path = std::env::temp_dir().join(format!("ml-conv-{}.onnx", std::process::id()));
        let bytes = conv_model(channels as u64, kernels as u64, edge as u64, &weights);
        std::fs::write(&path, bytes).unwrap();
        let runtime = ModelRuntime::open(&path, RuntimeMode::Cpu, &SessionConfig::default());
        std::fs::remove_file(&path).unwrap();
        let mut runtime = runtime.unwrap();

        let shape = vec![1usize, channels, edge, edge];
        let tensor = TensorRef::from_array_view((shape, input.as_slice())).unwrap();
        let outputs = runtime.session.run(ort::inputs!["x" => tensor]).unwrap();
        let (dims, values) = extract_f32(&outputs["y"]).unwrap();

        assert_eq!(dims, [1, kernels as i64, edge as i64 - 2, edge as i64 - 2]);
        assert_eq!(values, direct_conv(&input, &weights, channels, edge));
    }
}
