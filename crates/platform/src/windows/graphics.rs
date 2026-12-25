//! The little that we want from a graphics card: a part of a texture, in ordinary memory.

use locutura_core::{PIXEL, Picture, PixelArea};
use windows::{
    Graphics::DirectX::Direct3D11::IDirect3DDevice,
    Win32::{
        Foundation::{CloseHandle, HANDLE, HMODULE},
        Graphics::{
            Direct3D::{
                D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP,
            },
            Direct3D11::{
                D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, D3D11_MAP_READ,
                D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
                D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
            },
            Dxgi::{
                Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
                CreateDXGIFactory1, IDXGIAdapter, IDXGIAdapter1, IDXGIDevice2, IDXGIFactory1,
            },
            Gdi::HMONITOR,
        },
        System::{
            Threading::{CreateEventW, WaitForSingleObject},
            WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
        },
    },
    core::{Error, Interface, Result},
};

/// How long to sleep at most until a copy is finished, in milliseconds. Copies take less than one; only a
/// card that has been lost never finishes, and then the call after the sleep says so.
const LONGEST_COPY: u32 = 1000;

/// Our access to a graphics card.
pub struct Graphics {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    queue: IDXGIDevice2,
    copied: Signal,
    tray: Option<Tray>,
}

/// A texture that the card writes to and the processor reads from. Kept, because making one takes longer
/// than using it.
struct Tray {
    texture: ID3D11Texture2D,
    width: u32,
    height: u32,
}

/// Something that a thread can sleep on until the card is done.
struct Signal(HANDLE);

// SAFETY: a device of Direct3D 11 may be used by all threads, and `open` has asked for the same for its
// context.
unsafe impl Send for Graphics {}

impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and nobody uses it after this. Closing cannot fail for a valid one.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Graphics {
    /// Opens the card that a screen is connected to.
    ///
    /// Computers with two cards let the dedicated one sleep while nobody needs it. The card with the screen
    /// is awake in any case, and it has the picture of the window in its own memory, because the desktop is
    /// put together there. So this is the only choice that neither wakes a card nor sends pictures from one
    /// to the other, whichever card the game draws with. Without a card there is a slow one made of
    /// software, on virtual machines for instance.
    pub fn for_screen(screen: HMONITOR) -> Result<Self> {
        if let Some(adapter) = adapter_of(screen)
            && let Ok(graphics) = Self::open(Some(&adapter), D3D_DRIVER_TYPE_UNKNOWN)
        {
            return Ok(graphics);
        }
        Self::open(None, D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Self::open(None, D3D_DRIVER_TYPE_WARP))
    }

    fn open(adapter: Option<&IDXGIAdapter1>, kind: D3D_DRIVER_TYPE) -> Result<Self> {
        let (mut device, mut context) = (None, None);
        // Drivers like to start threads that prepare the next picture of a game. We copy a few kilobytes.
        let flags =
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
        // SAFETY: all pointers are to local variables, and the adapter, if there is one, outlives the call.
        unsafe {
            D3D11CreateDevice(
                adapter.map(Interface::cast::<IDXGIAdapter>).transpose()?.as_ref(),
                kind,
                HMODULE::default(),
                flags,
                None,
                D3D11_SDK_VERSION,
                Some(&raw mut device),
                None,
                Some(&raw mut context),
            )
        }?;
        let (device, context) = (device.ok_or_else(Error::empty)?, context.ok_or_else(Error::empty)?);
        // Windows uses the device on threads of its own to hand us frames.
        // SAFETY: a call without pointers; what it returns is how things were before.
        let _ = unsafe { context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
        // SAFETY: makes an event without a name that resets itself; there are no pointers.
        let copied = Signal(unsafe { CreateEventW(None, false, false, None) }?);
        Ok(Self { queue: device.cast()?, device, context, copied, tray: None })
    }

    /// Whether the card is gone: its driver was updated or has crashed, or the card was unplugged.
    pub fn is_lost(&self) -> bool {
        // SAFETY: a question without pointers.
        unsafe { self.device.GetDeviceRemovedReason() }.is_err()
    }

    /// The device as the part of Windows wants it that takes pictures of windows.
    pub fn for_capture(&self) -> Result<IDirect3DDevice> {
        // SAFETY: the queue belongs to a valid device.
        unsafe { CreateDirect3D11DeviceFromDXGIDevice(&self.queue) }?.cast()
    }

    /// Whether a part lies inside a texture.
    pub fn has_part(texture: &ID3D11Texture2D, part: PixelArea) -> bool {
        let mut about = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: the pointer is to a local variable.
        unsafe { texture.GetDesc(&raw mut about) };
        part.left + part.width <= about.Width && part.top + part.height <= about.Height
    }

    /// Copies a part of a texture into a picture. The part has to lie inside the texture.
    ///
    /// The thread sleeps while the card copies.
    pub fn copy(&mut self, from: &ID3D11Texture2D, part: PixelArea, into: &mut Picture) -> Result<()> {
        let tray = self.tray_for(part.width, part.height)?;
        let bounds = D3D11_BOX {
            left: part.left,
            top: part.top,
            front: 0,
            right: part.left + part.width,
            bottom: part.top + part.height,
            back: 1,
        };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: both textures belong to this device and have the same format, the caller has seen to it that
        // the part lies in the first one, and `tray_for` that it fits into the second. The signal is ours.
        unsafe {
            self.context.CopySubresourceRegion(&tray, 0, 0, 0, 0, from, 0, Some(&raw const bounds));
            self.queue.EnqueueSetEvent(self.copied.0)?;
            WaitForSingleObject(self.copied.0, LONGEST_COPY);
            self.context.Map(&tray, 0, D3D11_MAP_READ, 0, Some(&raw mut mapped))?;
        }
        let (row, stride) = (part.width as usize * PIXEL, mapped.RowPitch as usize);
        // SAFETY: while the texture is mapped, it can be read at `pData`: `height` rows, each `RowPitch` after
        // the one before, and the last one at least as long as our part is wide.
        let pixels = unsafe {
            std::slice::from_raw_parts(mapped.pData.cast::<u8>(), stride * (part.height as usize - 1) + row)
        };
        let rows = into.reset(part.width, part.height).chunks_exact_mut(row);
        for (to, from) in rows.zip(pixels.chunks(stride)) {
            to.copy_from_slice(&from[..row]);
        }
        // SAFETY: it was mapped above, and `pixels` is not used any more.
        unsafe { self.context.Unmap(&tray, 0) };
        Ok(())
    }

    /// A tray that is large enough. It only ever grows.
    fn tray_for(&mut self, width: u32, height: u32) -> Result<ID3D11Texture2D> {
        if let Some(tray) = &self.tray
            && tray.width >= width
            && tray.height >= height
        {
            return Ok(tray.texture.clone());
        }
        let (width, height) =
            self.tray.as_ref().map_or((width, height), |old| (old.width.max(width), old.height.max(height)));
        let wanted = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture = None;
        // SAFETY: both pointers are to local variables.
        unsafe { self.device.CreateTexture2D(&raw const wanted, None, Some(&raw mut texture)) }?;
        let texture: ID3D11Texture2D = texture.ok_or_else(Error::empty)?;
        self.tray = Some(Tray { texture: texture.clone(), width, height });
        Ok(texture)
    }
}

/// The card that a screen is connected to.
fn adapter_of(screen: HMONITOR) -> Option<IDXGIAdapter1> {
    // SAFETY: asks without pointers; so do the calls below. Each list ends with an error.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    // SAFETY: as above.
    let adapters = (0..).map_while(|number| unsafe { factory.EnumAdapters1(number) }.ok());
    adapters.into_iter().find(|adapter| {
        // SAFETY: as above.
        let mut outputs = (0..).map_while(|number| unsafe { adapter.EnumOutputs(number) }.ok());
        // SAFETY: as above.
        outputs.any(|output| unsafe { output.GetDesc() }.is_ok_and(|about| about.Monitor == screen))
    })
}
