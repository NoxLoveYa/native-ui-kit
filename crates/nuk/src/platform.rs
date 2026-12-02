//! Backend and renderer selection for Windows 11: winit + femtovg-wgpu (default) or Skia, on Direct3D 12.
//!
//! Call [`Platform::init`] once, before the first window. With D3D required, Slint 1.19 makes a DirectComposition
//! swapchain, the only DX12 swapchain kind with an alpha mode, which Mica needs. A Vulkan Win32 surface usually
//! offers only opaque alpha, so Mica would show black.

use std::sync::atomic::{AtomicBool, Ordering};

static TRANSPARENT_OK: AtomicBool = AtomicBool::new(true);

/// A renderer the kit can select.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    /// FemtoVG on wgpu (cargo feature `renderer-femtovg-wgpu`, the default).
    FemtovgWgpu,
    /// Skia (cargo feature `renderer-skia`).
    Skia,
}

impl Renderer {
    fn slint_name(self) -> &'static str {
        match self {
            Renderer::FemtovgWgpu => "femtovg-wgpu",
            Renderer::Skia => "skia",
        }
    }
}

type Customize = Box<dyn FnOnce(slint::BackendSelector) -> slint::BackendSelector>;

/// Builder for the Slint platform setup.
pub struct Platform {
    renderer: Renderer,
    d3d: bool,
    customize: Option<Customize>,
}

impl Default for Platform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform {
    /// Renderer: the `NUK_RENDERER` environment variable (`femtovg-wgpu` or `skia`), else femtovg-wgpu when it
    /// is compiled in, else Skia. D3D required.
    pub fn new() -> Self {
        let from_env = match std::env::var("NUK_RENDERER").ok().as_deref() {
            Some("skia") => Some(Renderer::Skia),
            Some("femtovg-wgpu") => Some(Renderer::FemtovgWgpu),
            _ => None,
        };
        let compiled_default =
            if cfg!(feature = "renderer-femtovg-wgpu") || !cfg!(feature = "renderer-skia") { Renderer::FemtovgWgpu } else { Renderer::Skia };
        Platform { renderer: from_env.unwrap_or(compiled_default), d3d: true, customize: None }
    }

    /// Choose the renderer (wins over `NUK_RENDERER`).
    pub fn renderer(mut self, r: Renderer) -> Self {
        self.renderer = r;
        self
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

    /// Select winit + the renderer (+ D3D) as Slint's platform.
    pub fn init(self) -> Result<(), slint::PlatformError> {
        if !cfg!(any(feature = "renderer-femtovg-wgpu", feature = "renderer-skia")) {
            return Err(slint::PlatformError::Other(
                "nuk was built without a renderer: enable the `renderer-femtovg-wgpu` or `renderer-skia` feature".into(),
            ));
        }
        let Platform { renderer, d3d, customize } = self;
        let selector = |d3d: bool| {
            let s = slint::BackendSelector::new().backend_name("winit".into()).renderer_name(renderer.slint_name().into());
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
