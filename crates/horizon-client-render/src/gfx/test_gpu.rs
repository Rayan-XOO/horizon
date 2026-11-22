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
    // Debug builds default to `InstanceFlags::DEBUG`, which turns on `VK_EXT_debug_utils`. Its
    // `vkSetDebugUtilsObjectNameEXT` is not re-entrant across the test threads' many devices: on
    // Mesa's loader two tests naming a command buffer at once jump through a null dispatch pointer
    // and the test binary segfaults. Keep validation, which checks behavior, and drop the naming.
    let mut flags = wgpu::InstanceFlags::from_build_config();
    flags.remove(wgpu::InstanceFlags::DEBUG);
    descriptor.flags = flags;
    wgpu::Instance::new(descriptor.with_env())
}