use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(feature = "native")]
use parking_lot::Mutex;
use wgpu::{
    Adapter, AdapterInfo, Backends, Device, DeviceDescriptor, DeviceType, Features, Instance,
    InstanceDescriptor, Limits, MemoryBudgetThresholds, MemoryHints, Queue, TextureFormat,
    TextureFormatFeatureFlags,
};

use super::memory::{self, DeviceMemory};
use super::texture::STORAGE_SAMPLED;
use super::timer::TimerSlots;
use crate::{PipelineError, PipelineResult};

pub(super) const RESOURCE_CREATION_BUDGET_PERCENT: u8 = 90;

pub struct GpuContext {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    pub adapter_info: AdapterInfo,
    pub linear_format: TextureFormat,
    pub memory: Option<DeviceMemory>,
    pub timestamps: bool,
    pub(crate) timer_slots: TimerSlots,
    device_lost: Arc<AtomicBool>,
    #[cfg(feature = "native")]
    uncaptured: Arc<Mutex<Option<String>>>,
}

impl GpuContext {
    #[cfg(feature = "native")]
    pub fn new() -> PipelineResult<Arc<Self>> {
        Self::with_timestamps(false)
    }

    #[cfg(feature = "native")]
    pub fn with_timestamps(timestamps: bool) -> PipelineResult<Arc<Self>> {
        pollster::block_on(Self::new_async(timestamps))
    }

    pub async fn new_async(timestamps: bool) -> PipelineResult<Arc<Self>> {
        let mut instance_desc = InstanceDescriptor::new_without_display_handle();
        instance_desc.backends = Backends::PRIMARY;
        instance_desc.flags = instance_desc.flags.with_env();
        instance_desc.memory_budget_thresholds = MemoryBudgetThresholds {
            for_resource_creation: Some(RESOURCE_CREATION_BUDGET_PERCENT),
            for_device_loss: None,
        };
        let instance = Instance::new(instance_desc);
        let adapters = instance.enumerate_adapters(Backends::PRIMARY).await;
        let infos: Vec<AdapterInfo> = adapters.iter().map(|a| a.get_info()).collect();
        let types: Vec<DeviceType> = infos.iter().map(|i| i.device_type).collect();
        let index = pick_adapter_index(&types)
            .ok_or_else(|| PipelineError::Unsupported("gpu adapter: none available".into()))?;
        let adapter = adapters
            .into_iter()
            .nth(index)
            .expect("index comes from the same list");

        let adapter_info = infos
            .into_iter()
            .nth(index)
            .expect("index comes from the same list");
        let linear_format = pick_linear_format(&adapter);

        let timestamps = timestamps && adapter.features().contains(Features::TIMESTAMP_QUERY);
        let required_features = if timestamps {
            Features::TIMESTAMP_QUERY
        } else {
            Features::empty()
        };

        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                label: Some("immich-edit gpu"),
                required_features,
                required_limits: required_limits(&adapter.limits()),
                experimental_features: Default::default(),
                memory_hints: MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| PipelineError::Unsupported(format!("gpu device: {e}")))?;

        let device_lost = Arc::new(AtomicBool::new(false));
        let flag = device_lost.clone();
        device.set_device_lost_callback(move |reason, msg| {
            tracing::error!(?reason, msg = %msg, "gpu device lost");
            flag.store(true, Ordering::SeqCst);
        });
        #[cfg(feature = "native")]
        let uncaptured = record_uncaptured_errors(&device);
        let memory = memory::probe(&device);

        Ok(Arc::new(Self {
            instance,
            adapter,
            device,
            queue,
            adapter_info,
            linear_format,
            memory,
            timestamps,
            timer_slots: TimerSlots::default(),
            device_lost,
            #[cfg(feature = "native")]
            uncaptured,
        }))
    }

    pub fn is_lost(&self) -> bool {
        self.device_lost.load(Ordering::SeqCst)
    }

    #[cfg(feature = "native")]
    pub(crate) fn take_uncaptured_error(&self) -> Option<String> {
        self.uncaptured.lock().take()
    }

    pub fn adapter_label(&self) -> String {
        adapter_label(&self.adapter_info)
    }

    pub fn is_software(&self) -> bool {
        self.adapter_info.device_type == DeviceType::Cpu
    }
}

pub fn adapter_label(info: &AdapterInfo) -> String {
    format!("{} ({:?}, {:?})", info.name, info.device_type, info.backend)
}

#[cfg(feature = "native")]
fn record_uncaptured_errors(device: &Device) -> Arc<Mutex<Option<String>>> {
    let slot = Arc::new(Mutex::new(None));
    let sink = slot.clone();
    device.on_uncaptured_error(Arc::new(move |error| {
        tracing::error!(%error, "uncaptured gpu error");
        *sink.lock() = Some(error.to_string());
    }));
    slot
}

fn required_limits(adapter: &Limits) -> Limits {
    Limits {
        max_texture_dimension_2d: adapter.max_texture_dimension_2d,
        max_buffer_size: adapter.max_buffer_size,
        max_storage_buffer_binding_size: adapter.max_storage_buffer_binding_size,
        ..Limits::default()
    }
}

fn pick_adapter_index(types: &[DeviceType]) -> Option<usize> {
    types
        .iter()
        .enumerate()
        .min_by_key(|(_, t)| adapter_rank(**t))
        .map(|(i, _)| i)
}

fn adapter_rank(device_type: DeviceType) -> u8 {
    match device_type {
        DeviceType::DiscreteGpu => 0,
        DeviceType::IntegratedGpu => 1,
        DeviceType::VirtualGpu => 2,
        DeviceType::Other => 3,
        DeviceType::Cpu => 4,
    }
}

fn pick_linear_format(adapter: &Adapter) -> TextureFormat {
    let prefer = TextureFormat::Rgba16Float;
    let feats = adapter.get_texture_format_features(prefer);
    let needs_flags = TextureFormatFeatureFlags::FILTERABLE;
    if feats.allowed_usages.contains(STORAGE_SAMPLED) && feats.flags.contains(needs_flags) {
        return prefer;
    }
    TextureFormat::Rgba32Float
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discrete_wins_over_integrated_and_software() {
        let types = [
            DeviceType::Cpu,
            DeviceType::IntegratedGpu,
            DeviceType::DiscreteGpu,
        ];
        assert_eq!(pick_adapter_index(&types), Some(2));
    }

    #[test]
    fn software_is_the_last_resort_but_still_chosen() {
        assert_eq!(pick_adapter_index(&[DeviceType::Cpu]), Some(0));
        assert_eq!(
            pick_adapter_index(&[DeviceType::Cpu, DeviceType::Other]),
            Some(1)
        );
    }

    #[test]
    fn no_adapters_picks_nothing() {
        assert_eq!(pick_adapter_index(&[]), None);
    }

    #[test]
    fn required_limits_are_the_adapter_maxima() {
        let adapter = Limits {
            max_texture_dimension_2d: 32768,
            max_buffer_size: 1 << 40,
            max_storage_buffer_binding_size: 1 << 32,
            ..Limits::default()
        };
        let limits = required_limits(&adapter);
        if limits != adapter {
            panic!("required limits {limits:?} differ from the adapter maxima {adapter:?}");
        }
    }

    #[test]
    fn the_first_adapter_of_the_best_rank_wins() {
        let types = [
            DeviceType::Other,
            DeviceType::IntegratedGpu,
            DeviceType::IntegratedGpu,
        ];
        assert_eq!(pick_adapter_index(&types), Some(1));
    }
}
