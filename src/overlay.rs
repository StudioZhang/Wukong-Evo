//! 聚光灯叠加层的 GPU 合成渲染：D3D11 全屏三角形 + DXGI 合成交换链 + DirectComposition。
//!
//! 取代早期的 GDI 分层窗口方案：在 4K@160Hz 下，`UpdateLayeredWindowIndirect` 的全屏
//! 分层表面每次提交都会触发整表合成，实测只有约 62 fps；改由 GPU 直接渲染到交换链后
//! 稳定跑满刷新率。调光遮罩、聚光灯与收缩动画按原逐像素公式在着色器中复现。

use std::ffi::c_void;
use windows::core::{Interface, PCSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};

const SPOTLIGHT_ALPHA: f32 = 128.0 / 255.0;

#[repr(C)]
struct Params {
    c0: [f32; 4], // cx, cy, radius, dim_a
    c1: [f32; 4], // root, spot_a, feather, pad
}

const VS_SRC: &str = r#"
struct VSOut { float4 pos : SV_Position; };
VSOut vs(uint id : SV_VertexID) {
    VSOut o;
    // 覆盖整个视口的单个三角形；绕序按屏幕空间顺时针（正面）。
    float2 p = float2((id == 2) ? 3.0 : -1.0, (id == 1) ? 3.0 : -1.0);
    o.pos = float4(p, 0.0, 1.0);
    return o;
}
"#;

const PS_SRC: &str = r#"
cbuffer Params : register(b0) {
    float4 p0; // cx, cy, radius, dim_a
    float4 p1; // root, spot_a, feather, pad
};
// 输出预乘 Alpha：与外层根不透明度相乘后直接交给 DWM 合成。
float4 main(float4 pos : SV_Position) : SV_Target {
    float2 px = pos.xy - 0.5;
    float dx = px.x - p0.x;
    float dy = px.y - p0.y;
    float d2 = dx * dx + dy * dy;
    float r = p0.z;
    float dim_a = p0.w;
    float root = p1.x;
    float sp_a = p1.y;
    float feather = p1.z;
    float rgb = 0.0;
    float A = dim_a;
    if (d2 <= r * r) {
        float inner = max(r - feather, 0.0);
        float d = sqrt(d2);
        float t = saturate((d - inner) / max(feather, 1e-4));
        if (t <= 0.0) {
            rgb = sp_a;
            A = sp_a;
        } else {
            float d_a = dim_a * t;
            float keep = 1.0 - d_a;
            rgb = sp_a * keep;
            A = d_a + sp_a * keep;
        }
    }
    float a = A * root;
    float c = rgb * root;
    return float4(c, c, c, a);
}
"#;

fn compile(src: &str, entry: &[u8], target: &[u8]) -> Option<Vec<u8>> {
    let mut blob = None;
    let mut errs = None;
    unsafe {
        let r = D3DCompile(
            src.as_ptr() as *const c_void,
            src.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            0,
            0,
            &mut blob,
            Some(&mut errs),
        );
        if let Err(e) = r {
            let msg = errs
                .as_ref()
                .map(|b| {
                    let data = b.GetBufferPointer() as *const u8;
                    let len = b.GetBufferSize();
                    String::from_utf8_lossy(std::slice::from_raw_parts(data, len)).to_string()
                })
                .unwrap_or_default();
            eprintln!("WukongEvo: 聚光灯着色器编译失败: {e:?}: {msg}");
            return None;
        }
    }
    let blob = blob?;
    unsafe {
        let data = blob.GetBufferPointer() as *const u8;
        let len = blob.GetBufferSize();
        Some(std::slice::from_raw_parts(data, len).to_vec())
    }
}

pub struct Overlay {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    _dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
    origin_x: i32,
    origin_y: i32,
    w: u32,
    h: u32,
}

impl Overlay {
    /// 在 `hwnd` 上建立覆盖 (x, y, w, h) 区域的合成交换链；窗口位置与尺寸也一并设置好。
    pub fn new(hwnd: isize, x: i32, y: i32, w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let mut dev = None;
            let mut ctx = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )
            .ok()?;
            let dev: ID3D11Device = dev?;
            let ctx: ID3D11DeviceContext = ctx?;

            let dxgi_dev: IDXGIDevice = dev.cast().ok()?;
            let adapter = dxgi_dev.GetAdapter().ok()?;
            let factory: IDXGIFactory2 = adapter.GetParent().ok()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w as u32,
                Height: h as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap: IDXGISwapChain1 = factory
                .CreateSwapChainForComposition(&dxgi_dev, &desc, None)
                .ok()?;

            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_dev).ok()?;
            let hwnd = HWND(hwnd as *mut c_void);
            let target = dcomp.CreateTargetForHwnd(hwnd, true).ok()?;
            let visual = dcomp.CreateVisual().ok()?;
            visual.SetContent(&swap).ok()?;
            target.SetRoot(&visual).ok()?;
            dcomp.Commit().ok()?;

            let vs_bytes = compile(VS_SRC, b"vs\0", b"vs_5_0\0")?;
            let ps_bytes = compile(PS_SRC, b"main\0", b"ps_5_0\0")?;
            let mut vs_out = None;
            dev.CreateVertexShader(&vs_bytes, None, Some(&mut vs_out)).ok()?;
            let vs: ID3D11VertexShader = vs_out?;
            let mut ps_out = None;
            dev.CreatePixelShader(&ps_bytes, None, Some(&mut ps_out)).ok()?;
            let ps: ID3D11PixelShader = ps_out?;

            let cb_desc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of::<Params>() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            let mut cb_out = None;
            dev.CreateBuffer(&cb_desc, None, Some(&mut cb_out)).ok()?;
            let cb: ID3D11Buffer = cb_out?;

            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );

            Some(Self {
                dev,
                ctx,
                swap,
                _dcomp: dcomp,
                _target: target,
                _visual: visual,
                vs,
                ps,
                cb,
                origin_x: x,
                origin_y: y,
                w: w as u32,
                h: h as u32,
            })
        }
    }

    /// 绘制并提交一帧（阻塞到垂直同步），坐标均为屏幕物理像素。
    pub fn draw(&mut self, spot_x: i32, spot_y: i32, radius: f32, dim_a: f32, root: f32) {
        unsafe {
            let feather = if radius >= 300.0 { 2.0 } else { 1.0 };
            let params = Params {
                c0: [
                    (spot_x - self.origin_x) as f32,
                    (spot_y - self.origin_y) as f32,
                    radius,
                    dim_a,
                ],
                c1: [root.clamp(0.0, 1.0), SPOTLIGHT_ALPHA, feather, 0.0],
            };
            self.ctx
                .UpdateSubresource(&self.cb, 0, None, &params as *const _ as *const c_void, 0, 0);
            self.ctx.VSSetShader(&self.vs, None);
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));

            let bb: ID3D11Texture2D = match self.swap.GetBuffer(0) {
                Ok(b) => b,
                Err(_) => return,
            };
            let mut rtv_out = None;
            if self.dev.CreateRenderTargetView(&bb, None, Some(&mut rtv_out)).is_err() {
                return;
            }
            let rtv: ID3D11RenderTargetView = match rtv_out {
                Some(r) => r,
                None => return,
            };
            self.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.w as f32,
                Height: self.h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.ctx.RSSetViewports(Some(&[vp]));
            self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.ctx.Draw(3, 0);
            drop(rtv);
            drop(bb);
            let _ = self.swap.Present(1, DXGI_PRESENT(0));
        }
    }
}
