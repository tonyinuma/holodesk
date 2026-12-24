//! All WinRT and D3D11 objects live on a single MTA worker.
use super::{Frame, Target};
use windows::{
    core::{factory, Interface, Result},
    Foundation::TimeSpan,
    Graphics::{
        Capture::{
            Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem,
            GraphicsCaptureSession,
        },
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        SizeInt32,
    },
    Win32::{
        Foundation::{E_FAIL, HMODULE},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::*,
            Dxgi::{
                Common::DXGI_FORMAT_B8G8R8A8_UNORM, CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice,
                IDXGIFactory1,
            },
        },
        System::WinRT::{
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
            RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
        },
    },
};

const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;

fn supported(size: SizeInt32) -> bool {
    (1..=8192).contains(&size.Width)
        && (1..=8192).contains(&size.Height)
        && size.Width * size.Height <= 4096 * 2160
}

// Balance RoInitialize on this same thread, after all capture objects drop.
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: only created after a successful RoInitialize.
        unsafe { RoUninitialize() }
    }
}

pub(super) struct Device {
    raw: ID3D11Device,
    context: ID3D11DeviceContext,
    runtime: IDirect3DDevice,
    _apartment: Apartment,
}

impl Device {
    pub fn new(gpu: (u32, u32)) -> Result<Self> {
        // SAFETY: called once on a dedicated worker. COM interfaces from Windows
        // are reference-counted and all D3D output slots are valid Option values.
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
            let apartment = Apartment;
            if !GraphicsCaptureSession::IsSupported()? {
                return Err(E_FAIL.into());
            }
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut index = 0;
            let adapter: IDXGIAdapter = loop {
                let a = factory.EnumAdapters1(index)?;
                let info = a.GetDesc1()?;
                if (info.VendorId, info.DeviceId) == gpu {
                    break a.cast()?;
                }
                index += 1;
            };
            let (mut raw, mut context) = (None, None);
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut raw),
                None,
                Some(&mut context),
            )?;
            let raw = raw.ok_or(E_FAIL)?;
            let dxgi: IDXGIDevice = raw.cast()?;
            let runtime = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
            Ok(Self {
                raw,
                context: context.ok_or(E_FAIL)?,
                runtime,
                _apartment: apartment,
            })
        }
    }
}

pub(super) struct Stream {
    target: Target,
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    size: SizeInt32,
    staging: Option<ID3D11Texture2D>,
}

impl Stream {
    pub fn open(device: &Device, target: Target) -> Result<Self> {
        if !target.allowed() {
            return Err(E_FAIL.into());
        }
        let factory = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        // SAFETY: checked top-level HWND. The OS enforces protection on creation.
        let item: GraphicsCaptureItem = unsafe { factory.CreateForWindow(target.hwnd())? };
        let size = item.Size()?;
        if !supported(size) || !target.usable() {
            return Err(E_FAIL.into());
        }
        let pool =
            Direct3D11CaptureFramePool::CreateFreeThreaded(&device.runtime, FORMAT, 2, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        let stream = Self {
            target,
            session,
            pool,
            size,
            staging: None,
        };
        let _ = stream.session.SetIsCursorCaptureEnabled(false);
        let _ = stream
            .session
            .SetMinUpdateInterval(TimeSpan { Duration: 333_334 });
        // Keep the Windows capture indicator. Never ask for borderless access.
        stream.session.StartCapture()?;
        Ok(stream)
    }

    pub fn poll(&mut self, device: &Device, output: &mut Frame) -> Result<()> {
        if !self.target.usable() {
            return Err(E_FAIL.into());
        }
        output.changed = false;
        let mut latest = match self.pool.TryGetNextFrame() {
            Ok(frame) => frame,
            // A successful COM call returning a null interface means no new frame.
            Err(e) if e.code().is_ok() => return Ok(()),
            Err(e) => return Err(e),
        };
        if let Ok(newer) = self.pool.TryGetNextFrame() {
            latest.Close()?;
            latest = newer;
        }
        let size = latest.ContentSize()?;
        if !supported(size) {
            return Err(E_FAIL.into());
        }
        if size != self.size {
            latest.Close()?;
            drop(latest);
            self.staging = None;
            output.clear();
            self.pool.Recreate(&device.runtime, FORMAT, 2, size)?;
            self.size = size;
            return Ok(());
        }
        let result = self.read(device, &latest, output);
        latest.Close()?;
        result
    }

    fn read(
        &mut self,
        device: &Device,
        frame: &Direct3D11CaptureFrame,
        output: &mut Frame,
    ) -> Result<()> {
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        // SAFETY: WGC returns a DXGI texture from the supplied D3D11 device.
        // Copy only matching surfaces. Never read beyond the logical row or
        // retain the mapped pointer once Unmap returns.
        unsafe {
            let src: ID3D11Texture2D = access.GetInterface()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            src.GetDesc(&mut desc);
            if desc.Width != self.size.Width as u32
                || desc.Height != self.size.Height as u32
                || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
                || desc.SampleDesc.Count != 1
                || desc.MipLevels != 1
                || desc.ArraySize != 1
            {
                return Err(E_FAIL.into());
            }
            if self.staging.is_none() {
                desc.Usage = D3D11_USAGE_STAGING;
                desc.BindFlags = 0;
                desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                desc.MiscFlags = 0;
                device
                    .raw
                    .CreateTexture2D(&desc, None, Some(&mut self.staging))?;
            }
            let dst = self.staging.as_ref().ok_or(E_FAIL)?;
            let stride = desc.Width as usize * 4;
            output.pixels.resize(stride * desc.Height as usize, 0);
            device.context.CopyResource(dst, &src);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            device
                .context
                .Map(dst, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let pitch = mapped.RowPitch as usize;
            let valid = !mapped.pData.is_null() && pitch >= stride;
            if valid {
                for (i, row) in output.pixels.chunks_exact_mut(stride).enumerate() {
                    let start = mapped.pData.cast::<u8>().add(i * pitch);
                    std::ptr::copy_nonoverlapping(start, row.as_mut_ptr(), stride);
                }
            }
            device.context.Unmap(dst, 0);
            if !valid {
                return Err(E_FAIL.into());
            }
            output.width = desc.Width;
            output.height = desc.Height;
            output.changed = true;
        }
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_are_bounded_before_allocating() {
        for (w, h, ok) in [
            (0, 100, false),
            (-1, 1080, false),
            (1920, 1080, true),
            (3840, 2160, true),
            (8192, 8192, false),
            (i32::MAX, 1, false),
        ] {
            assert_eq!(
                supported(SizeInt32 {
                    Width: w,
                    Height: h
                }),
                ok
            );
        }
    }
}
