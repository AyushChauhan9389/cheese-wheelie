//! What the game needs from a graphics card. Checked before the window opens, so an unsuitable computer gets a message instead of a crash.
use wgpu::*;

pub async fn check() -> Result<(), String> {
    let gpu = Instance::new(InstanceDescriptor::new_without_display_handle().with_env());
    let Ok(a) = gpu.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() }).await else { return Err("No graphics card with DirectX 12 or Vulkan was found.".into()) };
    let i = a.get_info(); let msaa = |f| a.get_texture_format_features(f).flags.sample_count_supported(crate::SAMPLES);
    judge(&i.name, i.device_type, &a.limits(), msaa(crate::gpu::HDR) && msaa(crate::DEPTH))
}
fn judge(name: &str, kind: DeviceType, has: &Limits, smooth_edges: bool) -> Result<(), String> {
    if kind == DeviceType::Cpu { return Err("Windows is drawing without a graphics card. Its driver may be missing.".into()) }
    if !Limits::default().check_limits(has) || !smooth_edges { return Err(format!("This graphics card is missing features the game needs: {name}.")) }
    Ok(())
}

#[cfg(test)] mod tests { use super::*;
    #[test] fn only_real_and_capable_cards_pass() {
        let full = Limits::default(); assert!(judge("Good", DeviceType::DiscreteGpu, &full, true).is_ok()); assert!(judge("Good", DeviceType::IntegratedGpu, &full, true).is_ok());
        assert!(judge("Software", DeviceType::Cpu, &full, true).is_err()); assert!(judge("Old", DeviceType::DiscreteGpu, &Limits::downlevel_webgl2_defaults(), true).unwrap_err().contains("Old")); assert!(judge("Old", DeviceType::DiscreteGpu, &full, false).is_err());
    }
}
