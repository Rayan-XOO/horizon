//! The GPU tests' `wgpu::Instance`.

/// A new instance for one GPU test. On Windows it opens Vulkan and DirectX 12,
/// not OpenGL: WGL instances made and dropped from many test threads at once
/// deadlocked NVIDIA's driver, and the render tests hung most runs (#5238).
/// The game runs there on Vulkan or DirectX 12 unless neither works.
/// `WGPU_BACKEND` and the other `WGPU_*` variables still apply, as in the game.
pub(crate) fn instance() -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    if cfg!(windows) {
        descriptor.backends = wgpu::Backends::PRIMARY;
    }
    with_descriptor(descriptor)
}

/// An instance built from a test's own descriptor, with the naming flag cleared. Every test instance
/// must come through here: debug builds set `InstanceFlags::DEBUG`, enabling `VK_EXT_debug_utils`, and
/// its `vkSetDebugUtilsObjectNameEXT` is not re-entrant across the tests' many devices: on Mesa's
/// loader two tests naming a command buffer at once jump through a null dispatch pointer and the
/// test binary segfaults. Validation, which checks behavior, is kept; only the naming goes.
pub(crate) fn with_descriptor(mut descriptor: wgpu::InstanceDescriptor) -> wgpu::Instance {
    descriptor
        .flags
        .remove(wgpu::InstanceFlags::DEBUG);
    // Creating an instance enumerates the loader's extensions, and two test threads enumerating at
    // once segfault in `libvulkan.so.1` (a null driver callback). One lock over creation is enough;
    // the tests still run concurrently once they have their instances.
    static CREATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = CREATE.lock().unwrap_or_else(|e| e.into_inner());
    wgpu::Instance::new(descriptor.with_env())
}