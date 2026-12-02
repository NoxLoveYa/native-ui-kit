//! Backend and renderer selection for Windows 11: winit + femtovg-wgpu on Direct3D 12 (the only renderer the kit supports).
//!
//! Call [`Platform::init`] once, before the first window. With D3D required, Slint 1.19 makes a DirectComposition
//! swapchain, the only DX12 swapchain kind with an alpha mode, which Mica needs. A Vulkan Win32 surface usually
//! offers only opaque alpha, so Mica would show black.

use std::sync::atomic::{AtomicBool, Ordering};

static TRANSPARENT_OK: AtomicBool = AtomicBool::new(true);

type Customize = Box<dyn FnOnce(slint::BackendSelector) -> slint::BackendSelector>;

/// Builder for the Slint platform setup.
pub struct Platform {
    d3d: bool,
    customize: Option<Customize>,
}

impl Default for Platform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform {
    /// femtovg-wgpu, D3D required.
    pub fn new() -> Self {
        Platform { d3d: true, customize: None }
    }

    /// Require a Direct3D 12 graphics API (default on). Turn it off only to test other APIs.
    pub fn require_d3d(mut self, on: bool) -> Self {
        self.d3d = on;
        self
    }

    /// Escape hatch for `nuk-video` / `nuk-glass` (`require_wgpu_30`) and hooks. Runs last. Because it can
    /// run only once, a customized platform does not retry without D3D.
    pub fn customize(mut self, f: impl FnOnce(slint::BackendSelector) -> slint::BackendSelector + 'static) -> Self {
        self.customize = Some(Box::new(f));
        self
    }

    /// `false` after [`init`](Self::init) had to give up D3D: a transparent window background then shows black,
    /// so chrome should use no system backdrop and an opaque `bg`.
    pub fn transparent_ok() -> bool {
        TRANSPARENT_OK.load(Ordering::Relaxed)
    }

    /// Select winit + femtovg-wgpu (+ D3D) as Slint's platform.
    pub fn init(self) -> Result<(), slint::PlatformError> {
        if !cfg!(feature = "renderer-femtovg-wgpu") {
            return Err(slint::PlatformError::Other(
                "nuk was built without a renderer: enable the `renderer-femtovg-wgpu` feature".into(),
            ));
        }
        let Platform { d3d, customize } = self;
        let selector = |d3d: bool| {
            let s = slint::BackendSelector::new().backend_name("winit".into()).renderer_name("femtovg-wgpu".into());
            if d3d { s.require_d3d() } else { s }
        };
        TRANSPARENT_OK.store(true, Ordering::Relaxed);
        match customize {
            Some(f) => f(selector(d3d)).select(),
            None => {
                let r = selector(d3d).select();
                if r.is_err() && d3d {
                    // No DX12 adapter: retry without the API requirement and remember that alpha is not safe.
                    TRANSPARENT_OK.store(false, Ordering::Relaxed);
                    return selector(false).select();
                }
                r
            }
        }
    }
}
